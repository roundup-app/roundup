import { createSignal, onCleanup, Show } from "solid-js";
import type { JSX } from "@solidjs/web";

/** R9119b: closed popup machinery mounts one frame after first layout; `fallback` holds the same box until then. */
export const AfterFirstFrame = (props: { children: JSX.Element; fallback?: JSX.Element }) => {
  const [later, setLater] = createSignal(false);
  const frame = requestAnimationFrame(() => setLater(true));

  onCleanup(() => cancelAnimationFrame(frame));

  return <Show when={later()} fallback={props.fallback}>{props.children}</Show>;
};
