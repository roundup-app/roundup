import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { Tip } from "../ui/Tip";
import "./StateMark.css";

/** U8889: a state a Daemon push, a timer or a load raises (loading, empty, not updating) shows as a dot in an element the surface mounts before and after it, so no sibling changes size. The mark is a live region from its first render and holds the state as hidden text, so a screen reader hears each change; a new `press` repeats the same text. */
export const StateMark = (props: { text: string | null | false | undefined; class?: string; live?: "off" | "polite"; busy?: boolean; press?: number }): JSX.Element => (
  <Tip kind="changing" content={props.text || undefined} disabled={!props.text}>
    {trigger => <span {...trigger()} class={`state-mark${props.class ? ` ${props.class}` : ""}`} role="status" aria-live={props.live} aria-atomic="true" aria-label={props.text || undefined} aria-busy={props.busy ? "true" : undefined} data-state={props.text ? "on" : undefined}>
      <Show when={String(props.press ?? 0)} keyed>{_press => <span class="state-mark-text">{props.text || ""}</span>}</Show>
    </span>}
  </Tip>
);
