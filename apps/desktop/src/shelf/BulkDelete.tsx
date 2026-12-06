import { captureFocus, focusTarget } from "../keys/focus";
import type { App } from "../app/seam";
import { shelfKeyScope } from "./keys";
import { copy } from "./copy";
import { BusyButton } from "../ui/BusyButton";
import { createItemFailures } from "../ink/itemFailures";
import { createContext, createEffect, createMemo, createSignal, flush, onCleanup, Show, untrack, useContext, type Accessor } from "solid-js";
import { type JSX, Portal } from "@solidjs/web";
import { createMessageToast } from "../ink/messageToast";
import { registerKeys } from "../keys/registry";
import { strandedFocus } from "../keys/stranded";

export const ShelfActions = createContext<{ mount: Accessor<HTMLDivElement | undefined>; open: Accessor<boolean>; /** U3730: the scope line, where the tab's one add control sits. */ scope: Accessor<HTMLElement | undefined> } | null>(null);

type Target<Id> = { id: Id; label: string };

type Pending<Id> = { targets: readonly Target<Id>[]; done: boolean };

/** The first row of a Shelf region, else the region itself made focusable. */
const entryOf = (region: HTMLElement): HTMLElement => {
  const firstRow = region.querySelector<HTMLElement>(".todo-row-button, .pad-name");

  if (firstRow) return firstRow;

  if (!region.hasAttribute("tabindex")) region.tabIndex = -1;

  return region;
};

/** U3787a: dispatch the frozen set immediately; retain failed rows after readback. U8696: Clear done's rows leave at the click and come back only if the Daemon refuses them. */
export const createBulkDelete = <Id,>(props: {
  app: Pick<App, "ask">;
  selected: Accessor<readonly Id[]>;
  targets: Accessor<readonly Target<Id>[]>;
  done?: Accessor<readonly Target<Id>[]>;
  context: Accessor<string>;
  noun: "Todos" | "Pads";
  replace: (ids: readonly Id[]) => void;
  clear: () => void;
  cancelSelection: () => void;
  afterRemoval?: () => () => HTMLElement | null;
  /** U6455a: the row holding focus, selected alone after a full success. */
  focused?: () => Id | undefined;
  remove: (ids: readonly Id[]) => Promise<readonly { id: Id; message: string }[]>;
  blocked: Accessor<boolean>;
  reload: () => Promise<string | null>;
  reveal?: () => void;
  /** Takes the rows of `ids` off the list until `unhide` returns them. */
  hide?: (ids: readonly Id[]) => void;
  unhide?: (ids: readonly Id[]) => void;
}) => {
  const host = useContext(ShelfActions);
  const [question, setQuestion] = createSignal<Pending<Id> | null>(null);
  // P3557c: a failure shows while its row is a target and a selection or question is open.
  const failures = createItemFailures<Id>(() => props.selected().length > 0 || question() !== null ? props.targets().map(target => target.id) : []);

  const failed = () => props.targets().flatMap(target => {
    const message = failures.failure(target.id);

    return message === undefined ? [] : [{ target, message }];
  });

  const clearFailures = () => untrack(props.targets).forEach(target => failures.clear(target.id));
  const [readFailure, setReadFailure] = createSignal<string | null>(null);
  let readback: (() => Promise<void>) | undefined;
  let hiding: readonly Id[] = [];
  let revision = 0;
  let deleteButton: HTMLButtonElement | undefined;
  let returnTo: HTMLElement | null = null;
  let nextFocus: () => HTMLElement | null = () => null;

  const reset = () => {
    revision += 1;
    props.unhide?.(hiding);
    hiding = [];
    setQuestion(null);
    clearFailures();
    setReadFailure(null);
    props.clear();
  };

  createEffect(createMemo(() => `${props.context()}:${host?.open()}`), () => reset(), { defer: true });
  onCleanup(() => { revision += 1; props.unhide?.(hiding); });

  let returnRegion: HTMLElement | null = null;

  const ask = (done = false, focused?: Id) => {
    if (question() || props.blocked()) return;
    const targets = done ? props.done?.() ?? [] : props.targets().filter((target) => focused === undefined ? props.selected().includes(target.id) : target.id === focused);

    if (targets.length === 0) return;
    const unique = [...new Map(targets.map((target) => [target.id, { ...target }])).values()];
    returnTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    returnRegion = returnTo?.closest<HTMLElement>("[data-history-region]")
      ?? returnTo?.closest(".shelf")?.querySelector<HTMLElement>(props.noun === "Todos" ? ".todos-tab" : ".pads-tab") ?? null;
    nextFocus = props.afterRemoval?.() ?? (() => null);
    const asked: Pending<Id> = { targets: unique, done };

    setQuestion(asked);
    void confirm(asked);
  };

  /** The opener while it lives, else a Shelf control that does: a deleted row's button is gone. */
  const focusAfter = (): HTMLElement | null => {
    const next = nextFocus();

    if (next) return next;

    if (returnTo?.isConnected) return returnTo;

    if (returnRegion?.isConnected) return entryOf(returnRegion);

    if (deleteButton?.isConnected) return deleteButton;

    return focusTarget("shelf.first") ?? focusTarget("shelf.tabs")?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]') ?? null;
  };

  const selectFocused = () => {
    const next = untrack(() => props.focused?.());

    if (next !== undefined) props.replace([next]);
  };

  const confirm = async (kept: Pending<Id>) => {
    const focus = captureFocus();
    const mine = revision;
    const targets = kept.targets;
    const ids = targets.map(target => target.id);

    for (const target of targets) failures.clear(target.id);

    // Clear done: no row of the set is selected, so its rows leave at once and return only if refused.
    if (kept.done) { hiding = [...hiding, ...ids]; props.hide?.(ids); }

    const result = await props.remove(ids);

    const refused = result.filter(item => targets.some(target => target.id === item.id));

    // A lost response can follow a committed delete; readback precedes retry.
    readback = async () => {
      const message = await props.reload();

      if (mine !== revision) return;
      setReadFailure(message);

      if (message !== null) return;
      props.unhide?.(ids);
      hiding = hiding.filter(id => !ids.includes(id));
      flush();

      if (kept.done && refused.length > 0) props.reveal?.();

      for (const item of refused) if (props.targets().some(row => row.id === item.id)) failures.fail(item.id, item.message);
      flush();
      const remaining = failed();
      props.replace(remaining.map(({ target }) => target.id));
      setQuestion(null);
      readback = undefined;
      queueMicrotask(() => focus(() => focusAfter()?.focus()));

      if (remaining.length === 0) queueMicrotask(selectFocused);
    };

    await readback();
  };

  const key = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;

    if (event.key === "Escape" && (question() || props.selected().length > 0)) {
      event.preventDefault();
      event.stopPropagation();

      if (!question()) { props.cancelSelection(); clearFailures(); }
    } else if (event.key === "Backspace" && !event.repeat && props.selected().length > 0) {
      event.preventDefault();
      event.stopPropagation();
      ask();
    }
  };

  registerKeys({ kind: "app" }, [{ chords: ["Backspace"], when: event => props.selected().length > 0 && strandedFocus(event, ".shelf"), run: key }]);
  registerKeys(shelfKeyScope, [
    { chords: ["Escape"], when: event => props.selected().length > 0 && !(event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable], .todo-blocker")), run: key },
    { chords: ["Backspace"], when: event => props.selected().length > 0 && event.target instanceof Element && event.target.closest(".shelf-bulk") !== null, run: key },
  ]);

  registerKeys({ kind: "region", element: () => host ? focusTarget("shelf.tabs") : undefined }, [{ chords: ["Escape"], when: () => props.selected().length > 0, run: key }]);

  const labelOf = (target: Target<Id>) => `${target.label}${props.noun === "Todos" ? ` #${String(target.id)}` : ""}`;

  const busy = () => (question() === null ? "false" : "true");
  const shown = () => (readFailure() === null ? failed() : []);
  const noun = () => (shown().length === 1 ? props.noun.slice(0, -1) : props.noun);

  /** One line for the whole failure, with Retry deleting the failed rows again; each row's cause sits under Details. */
  const retry = () => {
    props.replace(shown().map(({ target }) => target.id));
    flush();
    ask();
  };

  createMessageToast({ started: true, get message() { return readFailure(); }, dismiss: () => setReadFailure(null), recover: { run: () => readback?.() } });

  createMessageToast({
    started: true,
    get message() { return shown().length > 0 ? copy.couldNotDelete(shown().length, noun()) : null; },
    get details() { return shown().map(failure => `${labelOf(failure.target)}${copy.colon}${failure.message}`).join("\n"); },
    dismiss: () => shown().forEach(({ target }) => failures.clear(target.id)),
    recover: { run: retry },
  });

  const bar = () => (
    <Show when={props.selected().length > 1 || failed().length > 0 || readFailure() !== null}>
      <div class="shelf-bulk" role="group" aria-label={copy.shelfDeletion} data-deletion-pending={busy()} aria-busy={busy()}>
        <Show when={props.selected().length > 0}>
          <div class="shelf-bulk-line">
            <span>{props.selected().length}{copy.selected}</span>
            <BusyButton kind="quiet" ref={(button: HTMLButtonElement) => { deleteButton = button; }} busy={question() !== null} busyLabel={copy.deleting} onClick={() => ask()}>{copy.deleteWord}{props.selected().length}</BusyButton>
            <button data-button="quiet" type="button" disabled={question() !== null} onClick={() => { props.cancelSelection(); clearFailures(); }}>{copy.clear}</button>
          </div>
        </Show>
      </div>
    </Show>
  );

  const Bar = (): JSX.Element => host ? <Show when={host.mount()}>{(mount) => <Portal mount={mount()}>{bar()}</Portal>}</Show> : bar();

  return { ask, key, Bar, pending: () => question() !== null };
};
