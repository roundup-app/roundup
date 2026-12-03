import { Show } from "solid-js";
import { copy } from "./copy";
import type { RepeatScan } from "./repeats";

/** U7685e, U8545a: what the repeat check says while it runs or stops short; a finished, failed or empty check says nothing. */
export const RepeatStates = (props: { scan: RepeatScan}) => <Show when={props.scan.scanning() || props.scan.partial()}>
  <section class="flow-states" aria-label={copy.repeats}>
    <Show when={props.scan.scanning()}><p>{copy.checkingRepeats}</p></Show>
    <Show when={props.scan.partial()}><p>{copy.repeatsPartial}</p></Show>
  </section>
</Show>;
