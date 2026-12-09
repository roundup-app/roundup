import { Show, type Accessor } from "solid-js";
import type { JSX } from "@solidjs/web";
import { Icon } from "../ink/Icon";
import { IconButton } from "../ui/IconButton";
import { copy } from "./copy";
import { wholeWord } from "./nameLine";
import { PadChangesAction, type Changes } from "./PadChanges";

/** PV1, PV2: the title, the Pad's icon-only actions with Edit at the end, and the touch line 4 px under it. */
export const PadHead = (props: {
  heading: JSX.Element;
  touch: Accessor<string | null>;
  reading: boolean;
  deleted: boolean;
  changes: Changes;
  deleteBlocked: boolean;
  onExport: () => void;
  onDelete: () => void;
  onEdit: () => void;
  onDone: () => void;
}) => (
  <header class="pad-head">
    <div class="pad-head-row">
      <span class="pad-head-title">{props.heading}</span>
      <div class="pad-actions">
        <IconButton style={wholeWord} aria-label={copy.exportMd} onClick={props.onExport}><Icon name="export" /></IconButton>
        <PadChangesAction changes={props.changes} />
        <Show when={!props.deleted}>
          <IconButton icon="delete" style={wholeWord} aria-label={copy.delete} disabled={props.deleteBlocked} onClick={props.onDelete}><Icon name="trash" /></IconButton>
        </Show>
        <span class="pad-actions-divider" aria-hidden="true" />
        <Show when={props.reading} fallback={<IconButton class="pad-done" style={wholeWord} aria-label={copy.done} onClick={props.onDone}><Icon name="check" /></IconButton>}>
          <IconButton style={wholeWord} aria-label={copy.edit} tooltip={`${copy.edit}  E`} disabled={props.deleted} onClick={props.onEdit}><Icon name="edit" /></IconButton>
        </Show>
      </div>
    </div>
    <Show when={props.touch()}>{line => <p class="pad-touch">{line()}</p>}</Show>
  </header>
);
