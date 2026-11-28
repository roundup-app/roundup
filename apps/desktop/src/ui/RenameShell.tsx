import {
  createEffect,
  createSignal,
  onCleanup,
  Show,
  useContext,
} from "solid-js";
import { ReducedMotionContext } from "../app/reducedMotion";
import { Icon } from "../ink/Icon";
import { copy } from "./copy";
import { IconButton } from "./IconButton";
import { durationMs } from "./reorderMotion";
import "./RenameShell.css";

const [marked, setMarked] = createSignal<string | null>(null);

/** An acknowledged rename the user made (U8132b): each `RenameMark` of `object` that exists in this tick plays its highlight once, and none after it, so a remount, a Project switch or a reload never replays it. */
export const markRenamed = (object: string) => {
  setMarked(object);
  setTimeout(() => setMarked(null));
};

/** The highlight of a renamed row, tab or title (U8132b): a layer of `--accent` whose opacity falls from `--highlight-peak` to 0 and is gone when it ends. Reduced motion draws none (M10). Put it in the element that carries the name. */
export const RenameMark = (props: { object: string }) => {
  const reduced = useContext(ReducedMotionContext);
  const [playing, setPlaying] = createSignal(false);

  createEffect(
    () => marked() === props.object,
    (hit) => {
      if (hit && !reduced?.()) setPlaying(true);
    },
  );

  return (
    <Show when={playing()}>
      <span
        class="rename-mark"
        data-renamed=""
        aria-hidden="true"
        onAnimationEnd={() => setPlaying(false)}
      />
    </Show>
  );
};

/** The frame fades out and the check scales out where the field was, as its own copy fixed in place; the field is gone and takes no key. */
const leave = (shell: HTMLElement) => {
  if (!shell.isConnected) return;
  const rect = shell.getBoundingClientRect();
  const ghost = shell.cloneNode(true);

  if (!(ghost instanceof HTMLElement)) return;
  ghost.setAttribute("inert", "");
  ghost.setAttribute("aria-hidden", "true");
  ghost.setAttribute("data-leaving", "");
  Object.assign(ghost.style, {
    position: "fixed",
    inset: "auto",
    top: `${rect.top}px`,
    left: `${rect.left}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
  });
  shell.ownerDocument.body.append(ghost);
  setTimeout(
    () => ghost.remove(),
    durationMs("--duration-crossfade", shell.ownerDocument.documentElement),
  );
};

/**
 * One shell frames every rename (U8132): put it beside the field in the element that holds it. It draws the frame around the field, shows the check exactly when `changed` says Enter would send, and leaves the frame and the check fading where the field was. The caller owns the field, its commit and its keys; `save` does what Enter does.
 */
export const RenameShell = (props: { changed: boolean; save: () => void }) => {
  const reduced = useContext(ReducedMotionContext);
  let shell: HTMLSpanElement | undefined;

  onCleanup(() => {
    if (shell && !reduced?.()) leave(shell);
  });

  return (
    <span
      class="rename-shell"
      data-reduced={reduced?.() ? "" : undefined}
      ref={(element) => {
        shell = element;
      }}
    >
      <IconButton
        class="rename-check"
        tabindex="-1"
        aria-label={copy.save}
        data-shown={String(props.changed)}
        aria-hidden={props.changed ? undefined : "true"}
        inert={!props.changed}
        onPointerDown={(event) => event.preventDefault()}
        onMouseDown={(event) => event.preventDefault()}
        onClick={(event) => {
          event.stopPropagation();
          props.save();
        }}
      >
        <Icon name="check" />
      </IconButton>
    </span>
  );
};
