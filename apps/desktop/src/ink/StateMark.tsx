import type { JSX } from "@solidjs/web";
import { Tip } from "../ui/Tip";
import "./StateMark.css";

/** U8889: a state a Daemon push, a timer or a load raises (loading, empty, not updating) shows as a dot in an element the surface mounts before and after it; it starts and ends as attributes, so no sibling changes size. */
export const StateMark = (props: { text: string | null | false | undefined; class?: string; live?: "off" | "polite"; busy?: boolean }): JSX.Element => (
  <Tip kind="changing" content={props.text || undefined} disabled={!props.text}>
    {trigger => <span {...trigger()} class={`state-mark${props.class ? ` ${props.class}` : ""}`} role={props.text ? "status" : undefined} aria-live={props.live} aria-label={props.text || undefined} aria-busy={props.busy ? "true" : undefined} data-state={props.text ? "on" : undefined} />}
  </Tip>
);
