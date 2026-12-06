import type { Actor } from "@contracts/Actor";
import { currentOwner, type RailState } from "../state/rail";
import { captureFocus, focusTarget } from "../keys/focus";
import type { App } from "../app/seam";
import { shelfKeyScope } from "./keys";
import { copy } from "./copy";
import { BusyButton } from "../ui/BusyButton";
import { createItemFailures } from "../ink/itemFailures";
import { createContext, createEffect, createMemo, createSignal, flush, onCleanup, Show, untrack, useContext, type Accessor } from "solid-js";
import { type JSX, Portal } from "@solidjs/web";
import { createMessageToast, createMessageToasts } from "../ink/messageToast";
import { registerKeys } from "../keys/registry";
import { strandedFocus } from "../keys/stranded";

export const ShelfActions = createContext<{ mount: Accessor<HTMLDivElement | undefined>; open: Accessor<boolean>; /** U3730: the scope line, where the tab's one add control sits. */ scope: Accessor<HTMLElement | undefined> } | null>(null);

type Target<Id> = { id: Id; label: string; owner?: Actor | null | undefined; done?: boolean };

type Question<Id> = { kind: "question" | "pending"; targets: readonly Target<Id>[]; done: boolean };

/** The first row of a Shelf region, else the region itself made focusable. */
const entryOf = (region: HTMLElement): HTMLElement => {
  const firstRow = region.querySelector<HTMLElement>(".todo-row-button, .pad-name");

  if (firstRow) return firstRow;

  if (!region.hasAttribute("tabindex")) region.tabIndex = -1;

  return region;
};

/** U3787a: dispatch the frozen set immediately; retain failed rows after readback. */
export const createBulkDelete = <Id,>(props: {
  app: Pick<App, "ask">;
  rail?: Pick<RailState, "nodes" | "exitOf">;
  selected: Accessor<readonly Id[]>;
  targets: Accessor<readonly Target<Id>[]>;
  done?: Accessor<readonly Target<Id>[]>;
  /** U8696a: takes the rows out of the list at the click; the returned call puts the given ids (default all) back. */
  hide?: (ids: readonly Id[]) => (only?: readonly Id[]) => void;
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
}) => {
  const host = useContext(ShelfActions);
  const [question, setQuestion] = createSignal<Question<Id> | null>(null);
  // P3557c: a failure shows while its row is a target and a selection or question is open.
  const failures = createItemFailures<Id>(() => props.selected().length > 0 || question() !== null ? props.targets().map(target => target.id) : []);

  const failed = () => props.targets().flatMap(target => {
    const message = failures.failure(target.id);

    return message === undefined ? [] : [{ target, message }];
  });

  const clearFailures = () => untrack(props.targets).forEach(target => failures.clear(target.id));
  const [readFailure, setReadFailure] = createSignal<string | null>(null);
  const [refused, setRefused] = createSignal<Question<Id> | null>(null);
  let readback: (() => Promise<void>) | undefined;
  let revision = 0;
  let deleteButton: HTMLButtonElement | undefined;
  let returnTo: HTMLElement | null = null;
  let nextFocus: () => HTMLElement | null = () => null;

  const reset = () => {
    revision += 1;
    setQuestion(null);
    clearFailures();
    setReadFailure(null);
    setRefused(null);
    props.clear();
  };

  createEffect(createMemo(() => `${props.context()}:${host?.open()}`), () => reset(), { defer: true });
  onCleanup(() => { revision += 1; });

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
    const asked: Question<Id> = { kind: "question", targets: unique, done };

    setRefused(null);
    setQuestion(asked);

    if (liveWriters(unique).length === 0) void confirm(asked);
  };

  const liveWriters = (targets: readonly Target<Id>[]) => {
    const live = targets.flatMap(target => {
      const owner = target.done === true || !props.rail ? undefined : currentOwner(props.rail, target.owner);

      return owner?.live ? [owner] : [];
    });

    return [...new Map(live.map(owner => [owner.id, owner])).values()];
  };

  const cancelQuestion = () => {
    setQuestion(null);
    returnTo?.focus();
  };

  const retry = () => {
    const kept = refused();

    if (!kept) return;
    setRefused(null);
    setQuestion(kept);
    void confirm(kept);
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

  const confirm = async (kept: Question<Id>) => {
    const focus = captureFocus();
    const mine = revision;
    const targets = kept.targets;
    setQuestion({ ...kept, kind: "pending", targets });

    for (const target of targets) failures.clear(target.id);
    const ids = targets.map(target => target.id);
    const restore = props.hide?.(ids);
    flush();
    const result = await props.remove(ids);

    const refusal = result.filter(item => targets.some(target => target.id === item.id));
    restore?.(refusal.map(item => item.id));

    if (refusal.length === targets.length) {
      setRefused({ ...kept, kind: "question" });
      props.replace([]);
      setQuestion(null);
      queueMicrotask(() => focus(() => focusAfter()?.focus()));

      return;
    }

    // A lost response can follow a committed delete; readback precedes retry.
    readback = async () => {
      const message = await props.reload();

      if (mine !== revision) return;
      restore?.();
      setReadFailure(message);

      if (message !== null) return;

      if (kept.done && refusal.length > 0) props.reveal?.();

      for (const item of refusal) if (props.targets().some(row => row.id === item.id)) failures.fail(item.id, item.message);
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

      if (question()?.kind === "question") cancelQuestion();
      else if (!question()) { props.cancelSelection(); clearFailures(); }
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

  const writers = createMemo(() => {
    const kept = question();

    return kept?.kind === "question" ? liveWriters(kept.targets) : [];
  });

  const labelOf = (target: Target<Id>) => `${target.label}${props.noun === "Todos" ? ` #${String(target.id)}` : ""}`;

  const busy = () => (question()?.kind === "pending" ? "true" : "false");
  const shown = () => (readFailure() === null ? failed() : []);
  const failureText = (failure: { target: Target<Id>; message: string }) => `${copy.couldNotDelete} ${labelOf(failure.target)}${copy.colon}${failure.message}`;

  const clearFailure = (failure: { target: Target<Id> }) => failures.clear(failure.target.id);

  createMessageToast({ started: true, get message() { return readFailure(); }, dismiss: () => setReadFailure(null), recover: { run: () => readback?.() } });

  // One toast per failed row, each living as long as its failure shows.
  createMessageToasts(shown, failure => ({ started: true, message: failureText(failure), dismiss: () => clearFailure(failure) }));

  const bar = () => (
    <Show when={props.selected().length > 1 || failed().length > 0 || question()?.kind === "pending" || question()?.kind === "question" || refused() !== null || readFailure() !== null}>
      <div class="shelf-bulk" role="group" aria-label={copy.shelfDeletion} data-deletion-pending={busy()} aria-busy={busy()}>
        <Show when={props.selected().length > 0}>
          <div class="shelf-bulk-line" hidden={question()?.kind === "question"}>
            <span>{props.selected().length}{copy.selected}</span>
            <BusyButton kind="quiet" ref={(button: HTMLButtonElement) => { deleteButton = button; }} busy={question()?.kind === "pending"} busyLabel={copy.deleting} onClick={() => ask()}>{copy.deleteWord}{props.selected().length}</BusyButton>
            <button data-button="quiet" type="button" disabled={question()?.kind === "pending"} onClick={() => { props.cancelSelection(); clearFailures(); }}>{copy.clear}</button>
          </div>
        </Show>
        <Show when={writers().length > 0}>
          <div class="shelf-bulk-line">
            <span>{copy.agentsMayStillBeWritingDeletingDoesNot(writers().map(owner => owner.name).join(copy.comma))}</span>
            <button data-button="quiet" type="button" onClick={() => void confirm(question()!)}>{copy.deleteAnyway}</button>
            <button data-button="quiet" type="button" onClick={cancelQuestion}>{copy.cancel}</button>
          </div>
        </Show>
        <Show when={refused()}>
          {kept => (
            <div class="shelf-bulk-line">
              <span>{copy.couldntDelete(kept().targets.length, props.noun)}</span>
              <button data-button="quiet" type="button" onClick={retry}>{copy.retry}</button>
            </div>
          )}
        </Show>
      </div>
    </Show>
  );

  const Bar = (): JSX.Element => host ? <Show when={host.mount()}>{(mount) => <Portal mount={mount()}>{bar()}</Portal>}</Show> : bar();

  return { ask, key, Bar, pending: () => question()?.kind === "pending" };
};
