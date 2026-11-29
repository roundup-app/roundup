import { Show } from "solid-js";
import type { RailNode } from "@contracts/agent/RailNode";
import { Icon } from "../ink/Icon";
import { Tip } from "../ui/Tip";
import { copy } from "./copy";

/** HU18: a CI Agent has a `place`; its Terminal takes no input and no size from the pane. */
export const readOnlyIn = (nodes: readonly RailNode[], terminal: string): boolean => nodes.some(node => node.kind === "agent" && node.terminal_id === terminal && node.place !== undefined);

/** HU18: the lock in the corner of a CI Agent's Terminal, the only sign that it takes no input. */
export const ReadOnlyMark = (props: { selected: RailNode | null; terminal: string | null }) => (
  <Show when={props.terminal !== null && props.selected?.kind === "agent" && props.selected.place !== undefined}>
    <Tip kind="changing" text={copy.readOnlyTip}>{trigger => <span {...trigger()} class="pane-read-only" role="img" aria-label={copy.readOnlyMark}><Icon name="lock" /></span>}</Tip>
  </Show>
);
