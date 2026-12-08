import { createEffect, createMemo, createSignal, For, onCleanup, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import type { CompareTarget } from "@contracts/agent/CompareTarget";
import type { OwnedGroupKey } from "@contracts/agent/OwnedGroupKey";
import { DiffReader } from "./DiffReader";
import type { DiffKeys } from "./DiffReader";
import type { Shared } from "./diffDraw";
import type { Places } from "./lines";
import type { Spot } from "@contracts/agent/Spot";
import { NoteBatch, type DiffTarget } from "./NoteBatch";
import { isItem } from "./notes";
import type { Item, ItemNote, LineNote, Notes } from "./notes";
import { copy } from "./copy";
import { queueFocus } from "../keys/focus";
import { Icon } from "../ink/Icon";
import { IconButton } from "../ui/IconButton";
import { ItemNotes } from "./ItemNoteForm";
import type { Composing } from "./ItemNoteForm";
import type { ItemTarget } from "./itemNotes";
import type { AgentFolds } from "./folds";

/** U7691a: the form open on an item. The element with focus when it opened takes focus back when it closes, `fallback` when that element left. */
const createComposer = (fallback: () => void) => {
  const [form, setForm] = createSignal<Composing>();
  let opener: Element | null = null;

  const compose = (next: Composing | undefined, from: Element | null = document.activeElement) => {
    if (next) opener = from;
    setForm(next);

    if (!next) queueFocus(() => { if (opener instanceof HTMLElement && opener.isConnected) opener.focus(); else fallback(); });
  };

  return { form, compose };
};

/** The reader's keys, and U7691a's: N on a list row opens the form of that item. */
export type ScrollKeys = DiffKeys & { noteItem: (item: Pick<Item, "kind" | "name">) => void; /** U8011a, CVF1d: Space and Shift-Space scroll the item by one pane; true says Space found the last line already in view, and nothing moved. */ page: (direction: 1 | -1) => boolean };

/** U8031a: how far below and above the scroll a file is read and drawn, the read-ahead of `@pierre/diffs`' Virtualizer. */
const READ_AHEAD = 4000;

/** The sections the scroll reports as they near its view, read ahead by READ_AHEAD; undefined where the platform has no IntersectionObserver. */
const watching = (root: HTMLElement | undefined, sections: Map<string, HTMLElement>, report: (path: string) => void) => {
  if (typeof IntersectionObserver === "undefined" || !root) return undefined;

  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) if (entry.isIntersecting && entry.target instanceof HTMLElement && entry.target.dataset.path !== undefined) report(entry.target.dataset.path);
  }, { root, rootMargin: `${READ_AHEAD}px 0px` });

  for (const element of sections.values()) observer.observe(element);

  return observer;
};

type Line = { side: "old" | "new"; line: number };

/** CVF1b: a file's path relative to the item's path (`src/door.rs` under `crates/agents`), else the path itself. */
const relativeTo = (path: string, base: string | undefined) => base !== undefined && path.startsWith(`${base}/`) ? path.slice(base.length + 1) : path;

/** CVF1b, CVF1c: a file's name line: the fold chevron, the path, `+a −r` and a slot for the dot, empty until a folded file changed. A click folds the file down to this line or unfolds it. */
const FileLine = (props: { file: ChangedFile; text: string; counts: ChangedFile["counts"]; folded: boolean; changed: boolean; toggle: () => void }) => <button type="button" class="file-line" aria-label={copy.fileLine(props.file.path)} aria-expanded={props.folded ? "false" : "true"} onClick={() => props.toggle()}>
  <span class="file-line-chevron"><Icon name={props.folded ? "right" : "down"} /></span>
  <span class="diff-path">{props.text}</span>
  <Show when={props.counts}>{counts => <span class="diff-counts">{copy.addedLines(counts().added)} {copy.removedLines(counts().removed)}</span>}</Show>
  <span class="file-line-dot"><Show when={props.changed}><span class="file-line-mark" role="img" aria-label={copy.changedSinceFolded} /></Show></span>
</button>;

/** The diff's first row: the item's name (the file's path for a file no module holds), its +/− and the note icon; in an item of one file the path is that file's name line (CVF1b). The view's corner (the remote chip and Close) ends it, in its own flow. */
const ModuleHead = (props: { files: readonly ChangedFile[]; item: ItemTarget | undefined; folds: AgentFolds; corner: JSX.Element; compose: (next: Composing, from: Element | null) => void }) => {
  const added = () => props.files.reduce((sum, file) => sum + (file.counts?.added ?? 0), 0);
  const removed = () => props.files.reduce((sum, file) => sum + (file.counts?.removed ?? 0), 0);

  return <header class="module-head">
    <Show when={props.files.length === 1 ? props.files[0] : undefined} fallback={<div class="module-identity">
      <p class="diff-path">{props.item?.title ?? props.files[0]?.path}</p>
      <Show when={props.files.some(file => file.counts)}><p class="diff-counts">{copy.addedLines(added())} {copy.removedLines(removed())}</p></Show>
    </div>}>{file => <div class="module-identity"><FileLine file={file()} text={props.item?.title ?? file().path} counts={props.files.some(each => each.counts) ? { added: added(), removed: removed() } : null} folded={props.folds.folded(file().path)} changed={props.folds.changed(file())} toggle={() => props.folds.toggle(file())} /></div>}</Show>
    <Show when={props.item}>{item => <IconButton aria-label={copy.noteOn.module} onClick={event => props.compose({ item: item() }, event.currentTarget)}><Icon name="note-plus" /></IconButton>}</Show>
    {props.corner}
  </header>;
};

/** CVF1e: the line being read keeps its place. The browser's scroll anchoring is off in this scroll (the diff's own library lays its files out in it) and WebKit has none, so the App holds the first section in view where it stood: a section above it that grows, shrinks, folds or unfolds moves the scroll by the same amount. A scroll event the user's own wheel, key or scrollbar makes takes the new place; the scroll the hold itself makes does not. */
const createHold = (scroller: () => HTMLElement | undefined, sections: ReadonlyMap<string, HTMLElement>) => {
  let anchor: { element: HTMLElement; top: number } | undefined;
  let own = false;

  const take = () => {
    const root = scroller();

    if (!root) return;
    const edge = root.getBoundingClientRect().top;
    const element = [...sections.values()].find(each => each.getBoundingClientRect().bottom > edge);

    anchor = element && { element, top: element.getBoundingClientRect().top - edge };
  };

  const hold = () => {
    const root = scroller();

    if (!root || !anchor?.element.isConnected) return take();
    const delta = anchor.element.getBoundingClientRect().top - root.getBoundingClientRect().top - anchor.top;

    if (Math.abs(delta) < 1) return;
    own = true;
    root.scrollTop += delta;
    // The scroll event of this write lands before the next frame's callbacks; one that never comes (a clamped write) must not swallow the user's next.
    requestAnimationFrame(() => { own = false; });
  };

  const scrolled = () => {
    if (!own) take();
  };

  return { take, hold, scrolled };
};

/** U7678c: one module's files as one scroll, each read only once the scroll reports it in view or next after one that is, and a note batch shared by all of them. */
export const ModuleScroll = (props: { corner: JSX.Element; id: string; name: string; files: readonly ChangedFile[]; start: string | undefined; scroll: { get: () => number | undefined; set: (top: number) => void }; places: Places; keys: (keys: ScrollKeys) => void; /** U7691a: the item this scroll is, when it takes a note; U7691c: whether a Sent note on an item has gone Outdated. */ item?: ItemTarget | undefined; itemOutdated: (note: ItemNote) => boolean; target: DiffTarget | undefined; arrived: () => void; onReady: () => void; to: CompareTarget; group?: OwnedGroupKey | undefined; folds: AgentFolds; notes: Notes; recover: () => void; open: (path: string, at?: Line) => void; /** U7704a: the spots of the comparison, each drawn by the file that holds its lines. */ spots?: readonly Spot[] | undefined }) => {
  let scroller: HTMLDivElement | undefined;
  const sections = new Map<string, HTMLElement>();
  const readers = new Map<string, DiffKeys>();
  const [wanted, setWanted] = createSignal<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = createSignal<LineNote>();
  const { form, compose } = createComposer(() => here()?.focus());

  const paths = createMemo(() => props.files.map(file => file.path));
  const fileOf = (path: string) => props.files.find(file => file.path === path);

  // A place sized from the file's counts holds its section until it is read.
  const lines = (path: string) => {
    const counts = fileOf(path)?.counts;

    return Math.min(40, 4 + (counts ? counts.added + counts.removed : 8));
  };

  let current = "";
  let pending: { path: string; direction: 1 | -1 } | undefined;

  const want = (...list: (string | undefined)[]) => setWanted(before => {
    const next = new Set(before);

    for (const path of list) if (path !== undefined) next.add(path);

    return next.size === before.size ? before : next;
  });

  const reported = (path: string) => want(path, paths()[paths().indexOf(path) + 1]);

  // The library reports sections as they near the view; a reported file and the one after it are read. The scroll is the root, so it exists once the sections have mounted.
  let observer: IntersectionObserver | undefined;

  const watch = () => {
    observer = watching(scroller, sections, reported);
  };

  onCleanup(() => observer?.disconnect());

  const offset = (path: string) => {
    const section = sections.get(path);

    return scroller && section ? section.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop : 0;
  };

  const startPath = () => props.start ?? paths()[0];

  const shared: Shared = { scroller: undefined };
  const hold = createHold(() => scroller, sections);
  let resizing: ResizeObserver | undefined;

  onCleanup(() => resizing?.disconnect());

  onCleanup(() => shared.virtualizer?.cleanUp());

  onSettled(() => {
    watch();

    if (typeof ResizeObserver !== "undefined") {
      resizing = new ResizeObserver(hold.hold);

      for (const element of sections.values()) resizing.observe(element);
    }

    current = startPath() ?? "";

    // The file the scroll opens on is in view by definition; the library's report brings the rest.
    want(current);

    if (scroller) {
      const first = props.start;

      scroller.scrollTop = first ? offset(first) : props.scroll.get() ?? 0;
      hold.take();
      const remember = () => { props.scroll.set(scroller?.scrollTop ?? 0); hold.scrolled(); };

      // listener-owner: removed in the cleanup below with the scroll.
      scroller.addEventListener("scroll", remember);

      return () => scroller?.removeEventListener("scroll", remember);
    }

    return undefined;
  });

  // U7678c: a file row of the open module moves the scroll to that file.
  createEffect(() => props.start, start => {
    if (!start || !scroller) return;
    current = start;
    want(start);
    scroller.scrollTop = offset(start);
    hold.take();
  });

  // U7678d: `]` and `[` leave a file for the next one with a change, reading it when unread.
  const cross = (from: number, direction: 1 | -1) => {
    for (let at = from + direction; at >= 0 && at < paths().length; at += direction) {
      const path = paths()[at] ?? "";

      if (props.folds.folded(path)) continue;
      want(path);
      const result = readers.get(path)?.enter(direction) ?? "wait";

      if (result === "wait") { pending = { path, direction };

 return; }

      if (result === "moved") { current = path;

 return; }
    }
  };

  const resume = () => {
    if (!pending) return;
    const { path, direction } = pending;
    const result = readers.get(path)?.enter(direction) ?? "wait";

    if (result === "wait") return;
    pending = undefined;

    if (result === "moved") current = path; else cross(paths().indexOf(path), direction);
  };

  const here = () => readers.get(current);

  // CVF1b: a folded file draws no diff, so its reader is gone and `]` and `[` pass it.
  createEffect(() => paths().filter(path => props.folds.folded(path)), folded => { for (const path of folded) readers.delete(path); });

  createEffect(() => props.keys, keys => keys({
    focus: () => here()?.focus(),
    step: direction => {
      pending = undefined;

      if (!here()?.step(direction)) cross(paths().indexOf(current), direction);

      return true;
    },
    enter: () => "none",
    page: direction => {
      if (!scroller) return true;
      const room = scroller.scrollHeight - scroller.clientHeight;

      if (direction === 1 && scroller.scrollTop >= room - 1) return true;
      scroller.scrollTop = Math.min(Math.max(room, 0), Math.max(0, scroller.scrollTop + direction * scroller.clientHeight));
      hold.take();

      return false;
    },
    reload: () => { for (const reader of readers.values()) reader.reload(); },
    reveal: () => here()?.reveal(),
    note: () => here()?.note(),
    edit: () => here()?.edit(),
    remove: () => here()?.remove(),
    at: () => here()?.at() ?? { path: current, side: "new", line: 1 },
    read: () => here()?.read(),
    outdated: note => readers.get(note.comparison.newPath)?.outdated(note) ?? false,
    noteItem: item => compose({ item }),
  }));

  return <div class="module-pane">
    <ModuleHead corner={props.corner} files={props.files} item={props.item} folds={props.folds} compose={compose} />
    <Show when={props.item}>{item => <ItemNotes id={props.id} notes={props.notes} target={item()} form={form()} setForm={compose} outdated={props.itemOutdated} />}</Show>
    <div class="module-scroll" tabindex="-1" aria-label={props.name} ref={element => { scroller = element; shared.scroller = element; }}>
    <For each={paths()}>{path => {
      const spots = createMemo(() => (props.spots ?? []).filter(spot => spot.path === path), { equals: (a, b) => a.length === b.length && a.every((each, at) => each === b[at]) });

      const folded = () => props.folds.folded(path);

      return <section class="module-file" data-path={path} data-folded={folded() ? "true" : undefined} style={folded() ? undefined : { "min-block-size": `calc(var(--space-5) * ${lines(path)})` }} ref={element => { sections.set(path, element); observer?.observe(element); resizing?.observe(element); onCleanup(() => { observer?.unobserve(element); resizing?.unobserve(element); sections.delete(path); readers.delete(path); }); }}>
        <Show when={props.files.length > 1 ? fileOf(path) : undefined}>{file => <FileLine file={file()} text={relativeTo(path, props.item?.name)} counts={file().counts} folded={folded()} changed={props.folds.changed(file())} toggle={() => props.folds.toggle(file())} />}</Show>
        <Show when={!folded()}>
          <DiffReader waiting={!wanted().has(path)} shared={shared} batch={false} id={props.id} name={props.name} path={path} blob={fileOf(path)?.blob} spots={spots()} openAt={props.open} places={props.places} to={props.to} group={props.group} notes={props.notes} editing={editing()?.comparison.newPath === path ? editing() : undefined} onEdited={() => setEditing(undefined)} onFocus={() => { current = path; }} target={props.target?.path === path ? props.target : undefined} arrived={props.arrived} onDrawn={() => { props.onReady(); resume(); }} keys={api => { readers.set(path, api); resume(); }} recover={props.recover} />
        </Show>
      </section>;
    }}</For>
    </div>
    <NoteBatch fallback={() => here()?.focus()} recover={props.recover} id={props.id} name={props.name} notes={props.notes} comparison={undefined} readOf={path => readers.get(path)?.read()} edit={note => { if (isItem(note)) compose({ item: note.item, editing: note }); else setEditing(note); }} />
  </div>;
};
