import {
  createEffect,
  createSignal,
  onCleanup,
  Show,
  useContext,
} from "solid-js";
import { render } from "@solidjs/web";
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

/** The check, shown or not: the live one is pressed, the leaving one is only drawn. */
const Check = (props: { shown: boolean; save?: () => void }) => (
  <IconButton
    bare
    class="rename-check"
    tabindex="-1"
    aria-label={copy.save}
    data-shown={String(props.shown)}
    aria-hidden={props.shown ? undefined : "true"}
    inert={!props.shown}
    onPointerDown={(event) => event.preventDefault()}
    onMouseDown={(event) => event.preventDefault()}
    onClick={(event) => {
      event.stopPropagation();
      props.save?.();
    }}
  >
    <Icon name="check" />
  </IconButton>
);

/** The frame fades out and the check scales out where the field was, drawn fixed from the field's last box; the field is gone and takes no key. */
const leave = (box: DOMRect, shown: boolean, doc: Document) => {
  // `render` empties its container, so the ghost gets one of its own.
  const host = doc.createElement("div");
  host.style.display = "contents";
  doc.body.append(host);

  const dispose = render(
    () => (
      <span
        class="rename-shell"
        data-leaving=""
        aria-hidden="true"
        inert
        style={{
          position: "fixed",
          inset: "auto",
          top: `${box.top}px`,
          left: `${box.left}px`,
          width: `${box.width}px`,
          height: `${box.height}px`,
        }}
      >
        <Check shown={shown} />
      </span>
    ),
    host,
  );

  setTimeout(
    () => {
      dispose();
      host.remove();
    },
    durationMs("--duration-crossfade", doc.documentElement),
  );
};

/**
 * One shell frames every rename (U8132): put it beside the field in the element that holds it. It draws the frame around the field, shows the check exactly when `changed` says Enter would send, and leaves the frame and the check fading where the field was. The caller owns the field, its commit and its keys; `save` does what Enter does.
 */
export const RenameShell = (props: { changed: boolean; save: () => void }) => {
  const reduced = useContext(ReducedMotionContext);
  let shell: HTMLSpanElement | undefined;
  // The cleanup cannot read `changed`: its owner may be gone with the field.
  let shown = false;

  createEffect(
    () => props.changed,
    (changed) => {
      shown = changed;
    },
  );

  onCleanup(() => {
    if (shell?.isConnected && !reduced?.())
      leave(shell.getBoundingClientRect(), shown, shell.ownerDocument);
  });

  return (
    <span
      class="rename-shell"
      data-reduced={reduced?.() ? "" : undefined}
      ref={(element) => {
        shell = element;
      }}
    >
      <Check shown={props.changed} save={props.save} />
    </span>
  );
};
