import { createEffect, createSignal, onCleanup, Show, useContext } from "solid-js";
import type { JSX } from "@solidjs/web";
import { ReducedMotionContext } from "../app/reducedMotion";
import { Icon } from "../ink/Icon";
import { copy } from "./copy";
import { IconButton } from "./IconButton";
import { markRenamed } from "./renameMark";

const HIGHLIGHT_MS = 560;

const PRESS_MS = 100;

/** Whether Enter would send this text as a new name (U8132a). */
export const sendsRename = (text: string, current: string) => {
  const value = text.trim();

  return value !== "" && value !== current;
};

/** The user's own acknowledged rename draws its highlight, unless motion is reduced (U8132b, U8132e). */
export const markUserRename = (object: string, reduced: boolean) => { if (!reduced) markRenamed(object, HIGHLIGHT_MS); };

/** The check inside a rename frame: it shows while `shown`, takes no focus and does what Enter does; it scales out over `--duration-press` when the name matches again. */
export const RenameCheck = (props: { shown: boolean; send: () => void }) => {
  const reduced = useContext(ReducedMotionContext);
  const [leaving, setLeaving] = createSignal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  let was = false;

  createEffect(() => props.shown, shown => {
    const hid = was && !shown;
    was = shown;
    clearTimeout(timer);

    if (!hid || reduced?.()) {
      setLeaving(false);

      return;
    }

    setLeaving(true);
    timer = setTimeout(() => setLeaving(false), PRESS_MS);
  });
  onCleanup(() => clearTimeout(timer));

  return <Show when={props.shown || leaving()}>
    <IconButton bare class="rename-check" tabindex="-1" aria-label={copy.save} data-leaving={props.shown ? undefined : ""} disabled={!props.shown}
      onPointerDown={event => event.preventDefault()} onMouseDown={event => event.preventDefault()}
      onClick={event => { event.stopPropagation(); props.send(); }}><Icon name="check" /></IconButton>
  </Show>;
};

/** The frame and check around a rename field that has no `NameField` of its own (U8132); the field inside keeps its commit code. */
export const RenameShell = (props: { text: string; current: string; send: () => void; class?: string; children: JSX.Element }) => {
  const reduced = useContext(ReducedMotionContext);

  return <div class={props.class} data-rename-shell="" data-reduced={reduced?.() ? "" : undefined}>
    {props.children}
    <RenameCheck shown={sendsRename(props.text, props.current)} send={props.send} />
  </div>;
};
