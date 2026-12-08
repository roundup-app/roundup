import { createChunked, firstRows, rowCount } from "./mountChunks";
import { firstScreenDrawn, mountDeferred, unmountDeferred } from "../state/viewHold";
import { Icon } from "../ink/Icon";
import { IconButton } from "../ui/IconButton";
import { lazyOnIdle } from "../app/idleChunks";
import { createEffect, createMemo, createSignal, createStore, flush, For, Loading, onSettled, Show, untrack } from "solid-js";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import type { Events } from "../app/events";
import type { AppSeam } from "../app/seam";
import { BlockedFailure } from "../ink/MountedLine";
import { StateMark } from "../ink/StateMark";
import { captureFocus, focusTarget, returnFocus } from "../keys/focus";
import { activationSource, registerKeys, type ActivationSource } from "../keys/registry";
import { useConnectedProject } from "../state/connectedProject";
import type { JSX } from "@solidjs/web";
import { SegmentGroup } from "../ui/SegmentGroup";
import { copy } from "./copy";
import { createRemoteMain } from "./remote";
import { RemoteChip } from "./RemoteChip";
import { loadReader } from "./chunks";
import { isItem, notesFor, type Note } from "./notes";
import type { DiffTarget } from "./NoteBatch";
import { groupTarget, itemNotes, outdatedItem } from "./itemNotes";
import type { ScrollKeys } from "./ModuleScroll";
import { createOpenAt } from "./editor";
import { createLate } from "./late";
import { ChangeMap } from "./ChangeMap";
import { ChangedTree, moduleKey, noiseKey, noteOnRow } from "./ChangedTree";
import { createFind, FindField } from "./Find";
import { createFolds } from "./folds";
import { groupLens, lensAfter, LENSES, OVERVIEW, type Lens } from "./lens";
import { createLanding } from "./landing";
import { noiseOf, type Grouped } from "./modules";
import { Overview } from "./Overview";
import { createCallPaths } from "./callPaths";
import { reachKey, type Reach } from "./owned";
import { SymbolStates } from "./ChangedSymbols";
import { unfoldedRows } from "./unfold";
import { createRepeatScan, placeCounts, type Span } from "./repeats";
import { createSpots, sourceCounts } from "./spots";
import { RepeatStates } from "./RepeatStates";
import type { OwnedGroupKey } from "@contracts/agent/OwnedGroupKey";
import type { DiffKeys } from "./DiffReader";
import { createJump } from "./NoteBatch";
import "./styles.css";

const ModuleScroll = lazyOnIdle("changes.reader", () => loadReader().then(module => module.ModuleScroll));

/** U7675c, U7679c: the row after `gone` in `before` that `list` still holds, else the nearest one before it; a module's is a module or the Overview, never a noise file. */
const neighbourOf = (before: readonly string[], list: readonly string[], gone: string) => {
  const pool = gone.startsWith("n:") ? before : before.filter(each => !each.startsWith("n:"));
  const at = pool.indexOf(gone);

  return pool.slice(at + 1).find(each => list.includes(each)) ?? pool.slice(0, at).reverse().find(each => list.includes(each));
};

/** U7675c, U7679c: the open item that leaves the listing: its name until the reader acts, and `leave` told its neighbour in tree order. */
const createLeaving = (watch: () => { list: string[]; key: string }, open: () => string | undefined, leave: (neighbour: string | undefined) => void) => {
  const [left, setLeft] = createSignal<string>();
  let before: string[] = [];
  let source = "";

  createEffect(watch, ({ list, key }) => {
    const chosen = untrack(open);
    const was = chosen !== undefined && before.includes(chosen) ? chosen : undefined;
    const gone = key === source && was !== undefined && !list.includes(was) ? was : undefined;

    if (gone !== undefined) {
      // The Overview leaves only with the last file: the view's empty state shows, and the view takes focus.
      if (gone !== OVERVIEW) setLeft(gone);
      leave(neighbourOf(before, list, gone));
    } else if (key !== source) setLeft(undefined);

    source = key;
    before = list;
  });

  return [left, setLeft] as const;
};

type KeyActions = { overview: () => void; jump: () => void; read: (direction: 1 | -1) => void; step: (direction: 1 | -1) => void; lens: (step: 1 | -1) => void; find: () => void; enter: () => void; noteRow: () => void; diff: () => DiffKeys | undefined; toggleHelp: () => void; open: (path: string, at: { side: "old" | "new"; line: number }) => void };

const registerChangesKeys = (section: () => HTMLElement | undefined, actions: KeyActions) => registerKeys({ kind: "region", element: section }, [
  { chords: ["j"], when: event => !typing(event), run: event => { event.preventDefault(); actions.step(1); } },
  { chords: ["k"], when: event => !typing(event), run: event => { event.preventDefault(); actions.step(-1); } },
  { chords: ["l"], when: event => !typing(event), run: event => { event.preventDefault(); actions.lens(1); } },
  { chords: ["Shift+l"], when: event => !typing(event), run: event => { event.preventDefault(); actions.lens(-1); } },
  { chords: ["/"], when: event => !typing(event), run: event => { event.preventDefault(); actions.find(); } },
  { chords: ["]"], when: event => !typing(event), run: event => { event.preventDefault(); actions.diff()?.step(1); } },
  { chords: ["["], when: event => !typing(event), run: event => { event.preventDefault(); actions.diff()?.step(-1); } },
  { chords: ["Space"], when: event => readsOn(event), run: event => { event.preventDefault(); actions.read(1); } },
  { chords: ["Shift+Space"], when: event => readsOn(event), run: event => { event.preventDefault(); actions.read(-1); } },
  { chords: ["x"], when: event => !typing(event), run: event => { event.preventDefault(); actions.diff()?.reveal(); } },
  { chords: ["n"], when: event => inDiff(event), run: event => { event.preventDefault(); actions.diff()?.note(); } },
  { chords: ["n"], when: event => inTree(event), run: event => { event.preventDefault(); actions.noteRow(); } },
  { chords: ["e"], when: event => inDiff(event), run: event => { event.preventDefault(); actions.diff()?.edit(); } },
  { chords: ["Delete", "Backspace"], when: event => inDiff(event), run: event => { event.preventDefault(); actions.diff()?.remove(); } },
  { chords: ["Enter"], when: event => onContent(event), run: event => {
    event.preventDefault();

    const at = actions.diff()?.at();

    if (at) actions.open(at.path, at);
  } },
  { chords: ["g"], when: event => !typing(event), run: event => { event.preventDefault(); actions.jump(); } },
  { chords: ["h"], when: event => !typing(event), run: event => { event.preventDefault(); actions.overview(); } },
  { chords: ["?", "Shift+?"], when: event => !typing(event), run: event => { event.preventDefault(); actions.toggleHelp(); } },
  { chords: ["Tab"], when: event => event.target instanceof Element && event.target.closest(".changes-tree") !== null, run: event => { event.preventDefault(); actions.enter(); } },
]);

/** A repository's name in the Project: its folder relative to the Project's root, else its own folder name; never an absolute path. */
const nameOf = (repo: string, root: string) => repo.startsWith(`${root}/`) ? repo.slice(root.length + 1) : repo.split("/").filter(Boolean).at(-1) ?? repo;

/** U7676b: N, E and Delete act on the focused diff, never while a field or the editor holds the key. */
const inDiff = (event: KeyboardEvent) => !typing(event) && event.target instanceof Element && event.target.closest(".diff-reader") !== null;

/** U7691a: N on a list row notes its module. */
const inTree = (event: KeyboardEvent) => !typing(event) && event.target instanceof Element && event.target.closest(".changes-tree") !== null;

/** U7678c: Enter acts on the diff's own text, never on a field, button or link inside the reader. */
const onContent = (event: KeyboardEvent) => !typing(event) && event.target instanceof Element && event.target.closest(".diff-content") !== null && event.target.closest("button, a") === null;

/** U8011a: Space reads on from the list, the diff or the view itself, never from a field, the editor or a control that takes Space for itself. */
const readsOn = (event: KeyboardEvent) => !typing(event) && event.target instanceof Element && event.target.closest("button, a, input, select, textarea, [role=radio], [role=switch]") === null && (event.target.closest(".changes-tree, .module-pane") !== null || event.target.matches(".changes-view"));

const typing = (event: KeyboardEvent) => event.target instanceof Element && event.target.closest("input, textarea, [contenteditable]:not([contenteditable=false])") !== null;

type Memory = ReturnType<ReturnType<typeof useConnectedProject>["changePlaces"]["of"]>;

/** U7675f, U7678c, U7679a: each file's place, and each module's scroll, kept in the connection's memory; `at` names a place's key, by lens for a module's and plain for a noise file's. */
const placesOf = (memory: Memory, at: (key: string) => string) => ({
  places: {
    get: (file: string) => memory.places.get(at(file)),
    set: (file: string, place: NonNullable<ReturnType<typeof memory.places.get>>) => { memory.places.set(at(file), place); },
  },
  scroll: (key: string) => ({
    get: () => memory.places.get(at(key))?.scroll,
    set: (top: number) => { memory.places.set(at(key), { revision: "", scroll: top, selection: { side: "new", start: 1, end: 1 } }); },
  }),
});

/** A pane's `lens` is the one its item was opened in, and none for a noise file, the same diff in every lens. The Overview is a pane and holds no scroll. */
/** U8009c: each tab with the items its lens lists, the Overview and the noise rows not counted; the segments stay the same objects and their label follows the count, so a count changing never remounts a tab. */
const lensSegmentsOf = (props: { countOf: (lens: Lens) => number }) => LENSES.map(value => {
  const count = createMemo(() => props.countOf(value));

  return { value, get label() { return copy.tabCount(copy.lenses[value], count()); }, content: <>{copy.lenses[value]}<span class="changes-tab-count">{count()}</span></> };
});

const LensTabs = (props: { countOf: (lens: Lens) => number; lens: Lens; onSwitch: (lens: Lens) => void; }) => {
  const segments = lensSegmentsOf(props);

  return <>
    <div class="changes-bar">
      <SegmentGroup label={copy.lens} segments={segments} value={props.lens} onValueChange={props.onSwitch} />
    </div>
  </>;
};

/** U7679a: a place's key in the memory: by lens for a file and a module's scroll, plain for a noise file, the same in every lens. */
const placeAt = (each: Lens) => (key: string) => key.startsWith("n:") || noiseOf(key) !== undefined ? key : `${each}|${key}`;

type Pane = { key: string; lens: Lens | undefined; source: string };

const lensOf = (pane: Pane): Lens => pane.lens ?? "modules";

/** U7674e: the module that was open stays until the next one's first screen has painted. A module of another comparison is another scroll, though it keeps its name. */
const createPanes = (opened: () => string | undefined, lens: () => Lens, source: () => string, allowed: () => boolean) => {
  const view = createMemo(() => {
    const key = opened();

    return key === undefined ? undefined : { key, lens: key.startsWith("n:") ? undefined : lens(), source: source() };
  }, { equals: (a, b) => a?.key === b?.key && a?.lens === b?.lens && a?.source === b?.source });

  const [panes, setPanes] = createSignal<Pane[]>([]);

  createEffect(() => allowed() ? view() : undefined, next => { if (next) setPanes(list => list.includes(next) ? list : [...list, next]); });

  return { panes, ready: (pane: Pane) => setPanes(list => list.includes(pane) && list.at(-1) !== list[0] ? list.slice(list.indexOf(pane)) : list) };
};

/** Escape closes the keys list first, then the find, else the view unless a note field holds it. */
const escapeKey = (event: KeyboardEvent, help: boolean, setHelp: (on: boolean) => void, finding: boolean, closeFind: () => void, close: (source: ActivationSource) => void) => {
  if (event.key !== "Escape" || event.defaultPrevented || typing(event)) return;

  if (help) setHelp(false); else if (finding) closeFind(); else close("key");
};

/** U7853a: the Agent's owned groups, the open one, and the open one's identity: stable while a refresh brings the same repository and branch. */
const createOwnedGroup = (id: () => string) => {
  const { owned } = useConnectedProject();

  const groups = () => {
    const read = owned.read(id());

    return read?.failure === null ? read.groups : [];
  };

  const [active, setActive] = createSignal(0);
  const group = () => groups()[active()] ?? groups()[0];

  const groupKey = createMemo(() => { const open = group();

    return open && { repo: open.repo, branch: open.branch }; }, { equals: (a, b) => a?.repo === b?.repo && a?.branch === b?.branch });

  return { groups, active, setActive, group, groupKey };
};

type Analyses = { app: AppSeam; events: Events; id: string; files: () => readonly ChangedFile[]; ready: () => boolean; lens: () => Lens; group: () => OwnedGroupKey | undefined };

/** U7683b, U7685c, U7685d: what the Daemon reads out of the listing once it is ready: the call paths, the repeat scan and the tool spots. Each item's repeats come from the lens's own listing, never as a find narrows it. */
const createAnalyses = (input: Analyses) => {
  const at = createMemo((): Reach | null => {
    const group = input.group();

    return group ? { group } : null;
  }, { equals: (a, b) => reachKey(a) === reachKey(b) });

  const calls = createCallPaths({ app: input.app, events: input.events, id: input.id, at, ready: input.ready });
  const lensed = createLensed(input.files);
  const repeats = createRepeatScan({ app: input.app, events: input.events, id: input.id, on: at, ready: input.ready });
  const spots = createSpots({ app: input.app, events: input.events, id: input.id, on: () => input.group() !== undefined, ready: input.ready, group: input.group });
  const spotted = createMemo(() => [...repeats.spots(), ...spots.list()]);
  const repeatTotals = createMemo(() => placeCounts(lensed()(input.lens()), repeats.spots()));
  const spotTotals = createMemo(() => sourceCounts(lensed()(input.lens()), spots.list()));

  return { calls, lensed, repeats, repeatTotals, spots, spotted, spotTotals, again: () => { calls.reset(); repeats.again(); spots.again(); } };
};

/** U7675a: the comparison's own answer: the Agent's owned changes. */
const createComparison = (id: () => string, groupFiles: () => readonly ChangedFile[] | undefined) => {
  const { owned } = useConnectedProject();

  const files = (): readonly ChangedFile[] => groupFiles() ?? [];
  const pending = () => owned.read(id()) === undefined;
  const failure = () => owned.read(id())?.failure ?? null;
  const late = createLate(pending);

  // The Daemon names a Worktree whose folder is gone with `worktree_missing` (code NOT_FOUND); any other failure keeps its own cause.
  const missing = () => (failure() ?? "").startsWith("worktree_missing");
  const [checked, setChecked] = createSignal(false);
  let asked = false;

  createEffect(() => owned.read(id()), () => {
    if (asked) setChecked(true);
    asked = false;
  });

  const reload = () => owned.refresh(id());

  const retry = () => {
    asked = true;
    void reload();
  };

  return { files, pending, failure, late, missing, checked, retry, reload };
};

/** U7679a, U7679b: each lens's rows, made once for the listing. */
const createLensed = (files: () => readonly ChangedFile[]) => createMemo(() => {
  const all = files();
  const made = new Map<Lens, Grouped>();

  return (each: Lens): Grouped => {
    const hit = made.get(each) ?? groupLens(all, each);

    made.set(each, hit);

    return hit;
  };
});

/** U7675e, U7679e: the keys the view answers to. */
const KeysHelp = () => <section class="changes-keys" aria-label={copy.keys}>
  <ul>
    <For each={copy.keysList}>{what => <li>{what}</li>}</For>
  </ul>
</section>;

/** U8011c: a click on a row's dot opens its item at the first flagged line (a line note, repeat or tool spot) in scroll order, else at its top. */
const createDots = (input: { files: (key: string) => readonly string[]; spans: () => readonly Span[]; notes: () => readonly Note[]; open: (key: string, file?: string) => void; focusRow: (key: string) => void }) => {
  const [aim, setAim] = createSignal<DiffTarget>();

  const open = (key: string) => {
    const paths = input.files(key);
    const lines = input.spans().map(span => ({ path: span.path, side: "new" as const, line: span.start }));
    const noted = input.notes().flatMap(note => isItem(note) ? [] : [{ path: note.comparison.newPath, side: note.side, line: note.start }]);
    const target = [...noted, ...lines].filter(place => paths.includes(place.path)).sort((a, b) => paths.indexOf(a.path) - paths.indexOf(b.path) || a.line - b.line)[0];

    input.open(key, target?.path);
    setAim(target);
    flush();

    if (!target) input.focusRow(key);
  };

  return { aim, open, arrived: () => setAim(undefined) };
};

const stepFrom = (order: string[], current: string | undefined, direction: 1 | -1) => {
  const at = order.indexOf(current ?? "");

  return at !== -1 ? order[(at + direction + order.length) % order.length] : order[direction === 1 ? 0 : order.length - 1];
};

const focusEntry = (section: HTMLElement | undefined) => section?.querySelector<HTMLElement>(".changes-overview [data-entry]")?.focus();

/** CVF1d: the item Space opens at an item's end: the next of the list, else the first item of the next lens that lists one. */
const itemAfter = (key: string, lens: Lens, listed: Grouped, lensed: (lens: Lens) => Grouped): { lens: Lens; key: string } | undefined => {
  const order = listed.modules.map(module => moduleKey(module.name));
  const at = order.indexOf(key);

  if (at === -1) return undefined;
  const next = order[at + 1];

  if (next !== undefined) return { lens, key: next };
  const later = LENSES.slice(LENSES.indexOf(lens) + 1).find(each => lensed(each).modules.length > 0);
  const first = later && lensed(later).modules[0];

  return later && first ? { lens: later, key: moduleKey(first.name) } : undefined;
};

/** U8075: true a task after the view mounts, so the fold's slide does not wait behind one long mount. */
const afterMount = () => {
  const [drawn, setDrawn] = createSignal(false);

  onSettled(() => {
    const id = setTimeout(() => setDrawn(true));

    return () => clearTimeout(id);
  });

  return drawn;
};

// U8041a: the head names the base the Daemon listed the group from (`OwnedGroup.base`).
const baseName = (base: string | undefined) => base === "since the Agent started" ? copy.baseStarted : base === "the local main" ? copy.baseLocal : copy.remoteMain;


/** U7186c, U7672c: the centre's diff of what one Agent owns, from the remote's main to the switch's value. */
/** The corner's cells: the remote chip, the state mark and Close. */
const CornerCells = (props: { remote: ReturnType<typeof createRemoteMain>; note: string | null; close: (source: ActivationSource) => void }) => <>
  <Show when={props.remote.chip()}>{chip => <Show when={chip().kind === "moved" || chip().kind === "fetching" || chip().kind === "failed"}><RemoteChip chip={chip()} fetch={props.remote.fetch} retry={props.remote.retry} /></Show>}</Show>
  <StateMark text={props.note} />
  <IconButton aria-label={copy.closeChanges} onClick={event => props.close(activationSource(event))}><Icon name="x" /></IconButton>
</>;

/** CVF1b: the first pane's head draws the corner in its own row (`InRow`), so each cell keeps its width and none covers a control of the row; until a head holds it (no pane yet, or a pane still loading) the view draws it at its top-right (`InView`), where no row of its own stands. */
const createCorner = (cells: () => JSX.Element) => {
  const [heads, setHeads] = createStore<Record<string, true>>({});

  const InRow = (cell: { pane: string }) => {
    onSettled(() => {
      const pane = cell.pane;

      setHeads(draft => { draft[pane] = true; });

      return () => setHeads(draft => { delete draft[pane]; });
    });

    return <div class="changes-corner" data-placed="row">{cells()}</div>;
  };

  const InView = () => <Show when={Object.keys(heads).length === 0}><div class="changes-corner" data-placed="view">{cells()}</div></Show>;

  return { InRow, InView };
};

const Surface = (props: { id: string; name: string }) => {
  const { app, events, hasView, hideView, showView, project, drafts, changePlaces } = useConnectedProject();
  const notes = notesFor(app, project.path, drafts);

  const { groups, active, setActive, group, groupKey } = createOwnedGroup(() => props.id);

  // U7675d, U7675f: the open file and each file's place outlive the view for the connection's session.
  const memory = changePlaces.of(untrack(() => props.id));
  const [picked, setPicked] = createSignal<string | undefined>(memory.open);
  const [start, setStart] = createSignal<string>();
  const [lens, setLens] = createSignal<Lens>(memory.lens);

  const { files, pending, failure, late, missing, checked, retry, reload } = createComparison(() => props.id, () => group()?.files);

  // U8545b: no check starts before the first diff has painted.
  const [painted, setPainted] = createSignal(false);

  const { calls, lensed, repeats, repeatTotals, spots, spotted, spotTotals, again } = createAnalyses({ app, events, id: untrack(() => props.id), files, ready: () => painted() && !pending() && failure() === null && files().length > 0, lens, group: groupKey });

  const listing = () => lensed()(lens());
  const folds = createFolds(untrack(() => props.id), files);

  // U7678a, U8010b: the rows that open something, in list order: each module, then each noise file; none with no file listed.
  const rowsOf = (each: Grouped) => files().length === 0 ? [] : [...each.modules.map(module => moduleKey(module.name)), ...each.noise.flatMap(noise => noise.files.map(file => noiseKey(file.path)))];

  const rows = () => rowsOf(listing());

  const opened = createLanding({ signature: () => `${active()}|${groupKey()?.repo}|${groupKey()?.branch}|${lens()}|${rows().join("\0")}`, rows, modules: () => listing().modules, picked, setPicked });

  const [cut, setCut] = createSignal(!("startViewTransition" in document));

  const { panes, ready: paneReady } = createPanes(opened, lens, () => `${active()}`, cut);

  const ready = (pane: Pane) => { paneReady(pane); setPainted(true); };

  const itemOf = (key: string, each: Lens) => lensed()(each).modules.find(module => moduleKey(module.name) === key);

  /** U7691a: the item a module's scroll takes notes on; a noise file takes none. */
  const itemFor = (pane: Pane) => {
    const module = itemOf(pane.key, lensOf(pane));

    return module && groupTarget(module);
  };

  const openFiles = (key: string, each: Lens): readonly ChangedFile[] => key.startsWith("m:") ? itemOf(key, each)?.files ?? [] : files().filter(file => noiseKey(file.path) === key);

  createEffect(opened, file => { memory.open = file; });

  createEffect(lens, each => { memory.lens = each; });

  // U7693c: only the Fetch click lists again and reads the open file again, once, after the list answers.
  let diffKeys: ScrollKeys | undefined;

  const remote = createRemoteMain(app, untrack(() => props.id), () => !pending(), () => {
    void reload().then(() => {
      again();
      diffKeys?.reload();
    });
  });

  const from = () => baseName(group()?.base);

  const empty = () => !pending() && failure() === null && files().length === 0;

  // U7675c: the open file that leaves says so, and focus moves to its neighbour in tree order, else to the view.
  let section: HTMLElement | undefined;
  let focusTree = (_path: string) => {};

  let treeFocus = (): string | undefined => undefined;

  const [left, setLeft] = createLeaving(() => ({ list: rows(), key: `${active()}|${lens()}` }), picked, neighbour => {
    setPicked(neighbour);
    setStart(undefined);
    // The tree's focus choice below reads the open module: settle the write first.
    flush();

    if (neighbour) focusTree(neighbour); else section?.focus();
  });

  const choosePath = (key: string, file?: string) => {
    if (key !== untrack(opened)) setLeft(undefined);
    setPicked(key);
    setStart(file);
  };

  const find = createFind({ files, listing, opened, view: () => section, focusTree: key => focusTree(key), treeFocus: () => treeFocus(), choose: choosePath });


  // U2539d: a file that still exists opens in the editor at its line, from the checkout the comparison ends on; a failed open shows as one card.
  const openAt = createOpenAt(app, () => group()?.checkout, files);

  const dots = createDots({ files: key => openFiles(key, lens()).map(file => file.path), spans: () => [...repeats.spots(), ...spots.list()], notes: () => notes.all(props.id), open: choosePath, focusRow: key => focusTree(key) });

  // U7675e, U8010c: J and K step the items from anywhere, wrapping, ] and [ step changes, Tab crosses from the list to the diff or the Overview's entries, ? lists them.
  const [help, setHelp] = createSignal(false);

  const step = (direction: 1 | -1) => {
    const next = stepFrom(find.grouped().modules.map(module => moduleKey(module.name)), opened(), direction);

    if (next !== undefined) { choosePath(next); focusTree(next); }
  };

  // CVF1d: Space scrolls the open item a pane, and at its end opens the next item; Shift-Space only scrolls back, and nothing marks.
  const readOn = (direction: 1 | -1) => {
    const key = opened();

    if (key === undefined || key === OVERVIEW || !diffKeys?.page(direction) || direction !== 1) return;
    const next = itemAfter(key, lens(), find.grouped(), lensed());

    if (next === undefined) return;

    if (next.lens !== lens()) setLens(next.lens);
    choosePath(next.key);
    flush();
    focusTree(next.key);
  };

  // U7679a, U8010a: a lens keeps the open item it lists and else lands on its own.
  const switchLens = (next: Lens) => {
    if (next === lens()) return;

    const inList = document.activeElement?.closest(".changes-tree") != null;
    const chosen = picked();

    if (chosen !== undefined && chosen !== OVERVIEW && !rowsOf(lensed()(next)).includes(chosen)) setPicked(undefined);
    setStart(undefined);
    setLens(next);
    flush();

    if (inList) focusTree(opened() ?? OVERVIEW);
  };

  // U7679c: Tab from the list goes to the Overview's first entry, else to the diff.
  const enter = () => { if (opened() === OVERVIEW) focusEntry(section); else diffKeys?.focus(); };

  // U7690c, U7679b: a note's file opens in its module's scroll, at that file, in the open lens when it lists the file, else in Modules; a noise file opens alone.
  const openPath = (path: string) => {
    const inModule = (each: Lens) => lensed()(each).modules.find(module => module.files.some(file => file.path === path));
    const here = inModule(lens());
    const module = here ?? inModule("modules");
    const key = noiseOf(path) === undefined && module ? moduleKey(module.name) : noiseKey(path);

    if (noiseOf(path) === undefined && !here && module) switchLens("modules");

    if (rowsOf(lensed()(lens())).includes(key)) choosePath(key, path);
  };

  const jump = createJump({ id: untrack(() => props.id), notes, files, keys: () => diffKeys, itemOutdated: note => outdatedItem(note, files()), section: () => section, open: openPath });

  const arrived = () => { jump.arrived(); dots.arrived(); };

  registerChangesKeys(() => section, { overview: () => showOverview(), jump: jump.open, read: readOn, step, lens: change => switchLens(lensAfter(lens(), change)), find: find.open, enter, noteRow: () => noteOnRow(treeFocus(), listing().modules, opened(), diffKeys), diff: () => diffKeys, toggleHelp: () => setHelp(on => !on), open: openAt });

  // U7675f: closing returns focus to the Rail icon.
  const iconId = untrack(() => props.id);

  const close = (source: ActivationSource = "pointer") => {
    hideView("changes", source, { after: () => returnFocus(focusTarget(`changes.icon.${iconId}`) ?? null) });
  };

  // U7679c: the Overview is a pane; the key `h` opens it and puts focus on its first entry.
  const showOverview = () => { choosePath(OVERVIEW); flush(); focusEntry(section); };

  const onKeyDown = (event: KeyboardEvent) => escapeKey(event, help(), setHelp, find.finding(), find.close, close);

  // Opening moves focus into the view, so Escape reaches its handler before any file does; the tree takes it when it draws.
  const initialFocus = captureFocus();

  onSettled(() => { initialFocus(() => section?.focus()); });

  const treeDrawn = afterMount();
  const chunked = createChunked(() => rowCount(find.grouped()));

  // CF1a: the cut waits for the tree's first rows; the diff mounts after it, past the frame that shows it.
  createEffect(() => treeDrawn() && (files().length > 0 || failure() !== null), drawn => {
    if (!drawn) return;

    firstScreenDrawn();
    requestAnimationFrame(() => requestAnimationFrame(() => setCut(true)));
  });

  createEffect(empty, isEmpty => { if (isEmpty) firstScreenDrawn(); });

  // U8889b: the corner's one state, most pressing first.
  const cornerNote = () => failure() !== null && missing() && checked() ? copy.stillMissing : pending() && late() ? copy.comparing : empty() ? copy.noChangesAgainst(from()) : gone(left());
  const gone = (path: string | undefined) => path ? copy.fileGone(path.slice(2), from()) : null;

  const corner = createCorner(() => <CornerCells remote={remote} note={cornerNote()} close={close} />);

  return <section class="changes-view" hidden={!hasView("changes")} aria-label={copy.changes} tabindex="-1" onKeyDown={onKeyDown} ref={element => { section = element; }}>
    <corner.InView />
    <Show when={failure() !== null}>
      <BlockedFailure message={missing() ? copy.folderGone(props.name) : `${copy.compareFailed(from(), copy.changes)}: ${failure()}`} recover={{ run: retry }} />
    </Show>
    <Show when={help()}><KeysHelp /></Show>
    {jump.list()}
    <div class="changes-body">
      <div class="changes-side">
        <Show when={groups().length > 1}>
          <ul class="changes-groups" aria-label={copy.changeGroups}>
            <For each={groups()}>{(each, index) => <li><button type="button" data-button="quiet" aria-pressed={group() === each ? "true" : "false"} onClick={() => { setActive(index()); setPicked(undefined); }}>{copy.groupLabel(nameOf(each.repo, project.path), each.branch)}</button></li>}</For>
          </ul>
        </Show>
        <Show when={files().length > 0}>
          <LensTabs countOf={each => lensed()(each).modules.length} lens={lens()} onSwitch={switchLens} />
          <RepeatStates scan={repeats} />
          <FindField find={find} />
          <ChangeMap items={find.grouped().modules} open={opened()} onOpen={key => { choosePath(key); flush(); focusTree(key); }}><Show when={treeDrawn()}><ChangedTree grouped={firstRows(find.grouped(), chunked(), opened())} lens={lens()} finding={find.letters() !== ""} itemNotes={itemNotes(notes.all(props.id))} repeats={repeatTotals()} sources={spotTotals()} selected={opened()} unfolded={item => unfoldedRows(lens(), item, calls.done())} states={item => lens() === "logic" ? <SymbolStates item={item} calls={calls} /> : undefined} onAim={aim => jump.aimAt(aim.target)} controls={controls => { focusTree = controls.focus; treeFocus = controls.focused; }} onChoose={choosePath} onEdit={openAt} onDot={dots.open} /></Show></ChangeMap>
          <Show when={find.letters() !== "" && find.grouped().modules.length === 0 && find.grouped().noise.length === 0}><p class="changes-nomatch">{copy.noFileMatches(find.letters(), copy.lenses[lens()])}</p></Show>
        </Show>
      </div>
      <For each={panes()}>{pane => {
        const { places, scroll } = placesOf(memory, placeAt(lensOf(pane)));

        return <div class="module-slot" data-pending={panes().length > 1 && panes().at(-1) === pane ? "true" : "false"}>
          <Show when={pane.key === OVERVIEW} fallback={<Loading><ModuleScroll corner={pane === panes()[0] ? <corner.InRow pane={pane.key} /> : undefined} id={props.id} name={props.name} files={openFiles(pane.key, lensOf(pane))} start={start()} item={itemFor(pane)} itemOutdated={jump.itemOutdated} target={jump.aim() ?? dots.aim()} arrived={arrived} scroll={scroll(pane.key)} places={places} keys={api => { if (panes().at(-1) === pane) diffKeys = api; }} onReady={() => ready(pane)} to="tree" group={groupKey()} folds={folds} notes={notes} recover={() => showView("notes")} open={openAt} spots={spotted()} /></Loading>}>
            <Overview corner={pane === panes()[0] ? <corner.InRow pane={pane.key} /> : undefined} spots={spots.list()} lens={lensOf(pane)} grouped={lensed()(lensOf(pane))} listed={path => files().some(file => file.path === path)} choose={key => { choosePath(key); flush(); focusTree(key); }} back={() => { const first = rows()[0];

 if (first !== undefined) focusTree(first); }} ready={() => { diffKeys = undefined; ready(pane); }} />
          </Show>
        </div>;
      }}</For>
    </div>
  </section>;
};

/** U7186c: mounted over the centre while the Changes view is open for the selected Agent. */
export const ChangesView = () => {
  const { rail, hasView } = useConnectedProject();

  const agent = createMemo(() => {
    const node = rail.nodes.find(candidate => candidate.id === rail.selected());

    return node?.kind === "agent" ? { id: node.id, name: node.name } : null;
  }, { equals: (a, b) => a?.id === b?.id && a?.name === b?.name });

  return <Show when={(hasView("changes") || unmountDeferred()) && !mountDeferred() ? agent() : null} keyed>{each => <Loading><Surface id={each.id} name={each.name} /></Loading>}</Show>;
};
