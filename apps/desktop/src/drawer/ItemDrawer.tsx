import { plainFailure } from "../app/refusalCopy";
import { createMemo, createSignal, Errored, Loading, onCleanup, refresh, Show, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { Event } from "@contracts/Event";
import { copy } from "./copy";
import { dismissable } from "../ink/recovery";
import { BlockedFailure } from "../ink/MountedLine";
import { createMessageToast } from "../ink/messageToast";
import { useConnectedProject } from "../state/connectedProject";
import { lastTouchLine, padTouchSentence } from "./touchLine";

/**
 * Body of a Drawer for `todo:<id>` or `pad:<name>`. It fetches `provenance.history` first and only then calls
 * `read`: the read is itself a Touch by the user, and fetching after it would show "you read" at the moment of opening.
 */
type Props<Value> = {
  item: string;
  read: () => Promise<Value>;
  /** U190: a Pad's line is a sentence in `--font-ui`; a Todo's stays the mono `last` line. */
  sentence?: boolean;
  /** U190: an Event that makes a new Touch, so the line is read again. */
  touchedBy?: (event: Event) => boolean;
  /** PV2: a sentence line is the child's to draw, under the title; the Drawer's foot holds none. */
  children: (value: Value, line: () => string | null) => JSX.Element;
};

export const ItemDrawer = <Value,>(props: Props<Value>) => (
  <Show when={props.item} keyed>{(_item) => <ItemDrawerBody {...props} />}</Show>
);

const ItemDrawerBody = <Value,>(props: Props<Value>) => {
  const connected = useConnectedProject();

  const [newer, setNewer] = createSignal<string | null>(null);
  let latest = 0;
  const [failure, setFailure] = createSignal<string | null>(null);

  const lineOf = (history: Parameters<typeof lastTouchLine>[0]) =>
    (props.sentence ? padTouchSentence : lastTouchLine)(history, connected.rail.nameOf);

  const first = untrack(() => props.item);

  const loaded = createMemo(() => untrack(async () => {
    const history = await connected.app.rpc("provenance.history", { item: first });

    return { line: untrack(() => lineOf(history)), value: await untrack(props.read) };
  }));

  const refreshHistory = async () => {
    const mine = ++latest;
    const item = props.item;

    try {
      const history = await connected.app.rpc("provenance.history", { item });

      if (mine === latest) { setNewer(lineOf(history)); setFailure(null); }
    } catch (error) {
      if (mine === latest) setFailure(error instanceof Error ? plainFailure(error) : String(error));
    }
  };

  onCleanup(connected.events.subscribe((event) => {
    if (props.touchedBy?.(event)) void refreshHistory();
  }));
  onCleanup(() => { latest += 1; });

  const historyLine = dismissable(failure);
  // U7310d: a failed history refresh shows as a toast.
  createMessageToast({ started: true, get message() { return historyLine.message(); }, dismiss: historyLine.dismiss, recover: { run: () => refreshHistory(), label: copy.tryAgain } });

  return (
    <Errored fallback={(error, reset) => {
      const failed = error();

      return <BlockedFailure message={failed instanceof Error ? failed.message : String(failed)} recover={{ run: () => { refresh(loaded); reset(); }, label: copy.tryAgain }} />;
    }}>
      <Loading><Show when={loaded()}>
        {(item) => (
          <>
            {props.children(item().value, () => newer() ?? item().line)}
            <Show when={!props.sentence && (newer() ?? item().line)}>
              {(line) => (
                <p class="light item-drawer-footer" style={props.sentence ? { "font-family": "var(--font-ui)" } : { "white-space": "pre" }}>
                  {line()}
                </p>
              )}
            </Show>
          </>
        )}
      </Show></Loading>
    </Errored>
  );
};
