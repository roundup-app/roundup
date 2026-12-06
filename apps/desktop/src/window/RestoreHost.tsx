import { createSignal, For, Show } from "solid-js";
import type { LinkContent } from "@contracts/link/LinkContent";
import type { RestoreItem } from "@contracts/link/RestoreItem";
import { plainFailure } from "../app/refusalCopy";
import { useConnectedProject } from "../state/connectedProject";
import { BusyButton } from "../ui/BusyButton";
import { linkCopy } from "./copy";

type Restore = Extract<LinkContent, { kind: "restore" }>;

/** SCL8683: the Drawer body of a restore link: the clear's items, brought back together by one action. */
export const RestoreHost = (props: { content: Restore }) => {
  const { app } = useConnectedProject();
  const [restored, setRestored] = createSignal<ReadonlySet<string>>(new Set());
  const [failure, setFailure] = createSignal<string | null>(null);
  const items = () => props.content.items.map((item): RestoreItem => restored().has(item.operation) ? { ...item, restorable: false } : item);
  const offered = () => items().filter(item => item.restorable);

  const restore = async () => {
    const { project } = props.content;
    const done = new Set<string>();

    setFailure(null);

    try {
      for (const { kind, operation } of offered()) {
        if (done.has(operation)) continue;

        if (kind === "agent") await app.rpc("rail.restore", { project, operation });
        else if (kind === "todo") await app.rpc("todo.restore", { operation });
        else await app.rpc("pad.restore", { project, operation });

        done.add(operation);
      }
    } catch (error) {
      setFailure(error instanceof Error ? plainFailure(error) : String(error));
    }

    setRestored(before => new Set([...before, ...done]));
  };

  return <section aria-label={linkCopy.restoreTitle}>
    <h2>{linkCopy.restoreTitle}</h2>
    <ul>
      <For each={items()}>{item => <li>{item.name} <Show when={!item.restorable}>{linkCopy.restoreGone}</Show></li>}</For>
    </ul>
    <Show when={failure()}>{message => <p role="alert">{message()}</p>}</Show>
    <Show when={offered().length > 0}>
      <BusyButton kind="primary" busyLabel={linkCopy.restoringBusy} onClick={restore}>{linkCopy.restoreAction}</BusyButton>
    </Show>
  </section>;
};
