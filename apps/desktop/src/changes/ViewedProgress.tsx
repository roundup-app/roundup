import { Show } from "solid-js";
import { Icon } from "../ink/Icon";
import { BusyButton } from "../ui/BusyButton";
import { copy } from "./copy";
import type { notesFor } from "./notes";

// U8010d: once every item is viewed and notes wait, the Send notes icon; otherwise nothing.
export const ViewedProgress = (props: { id: string; name: string; viewed: number; total: number; notes: ReturnType<typeof notesFor> }) => {
  const sendable = () => props.total > 0 && props.viewed === props.total && props.notes.list(props.id).length > 0 && props.notes.state(props.id).kind !== "unknown";
  const failed = () => props.notes.failure(props.id) !== null;

  return <Show when={sendable()}>
    <span class="changes-send">
      <BusyButton kind="icon" aria-label={failed() ? copy.retry : copy.sendNotesTo(props.name)} busy={props.notes.state(props.id).kind === "pending"} busyLabel={copy.sending} onClick={() => props.notes.send(props.id)}><Icon name={failed() ? "rotate-cw" : "send"} /></BusyButton>
    </span>
  </Show>;
};
