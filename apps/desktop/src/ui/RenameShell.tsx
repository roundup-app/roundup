import {
  createEffect,
  createSignal,
  onCleanup,
  Show,
  useContext,
} from "solid-js";
import { makeEventListener } from "@solid-primitives/event-listener";
import { render } from "@solidjs/web";
import { ReducedMotionContext } from "../app/reducedMotion";
import { Icon } from "../ink/Icon";
import { copy } from "./copy";
import { IconButton } from "./IconButton";
import { durationMs } from "./reorderMotion";
import "./RenameShell.css";

// One pulse per object: a token that is new for each acknowledged rename, and null once its tick has passed.
type Pulse = { token: () => number; set: (token: number) => void; timer?: ReturnType<typeof setTimeout> };

let issued = 0;

const pulses = new Map<string, Pulse>();

const pulseOf = (object: string): Pulse => {
  const kept = pulses.get(object);

  if (kept) return kept;
  const [token, set] = createSignal(0);
  const made: Pulse = { token, set };
  pulses.set(object, made);

  return made;
};

/** An acknowledged rename the user made (U8132b): each `RenameMark` of `object` that exists in this tick plays its highlight once, and none after it, so a remount, a Project switch or a reload never replays it. The pulse is the object's own: another object's rename never cuts it, and a second one restarts it (U8132f). */
export const markRenamed = (object: string) => {
  const pulse = pulseOf(object);
  clearTimeout(pulse.timer);
  issued += 1;
  pulse.set(issued);
  pulse.timer = setTimeout(() => pulse.set(0));
};

/** The highlight of a renamed row, tab or title (U8132b): a layer of `--accent` whose opacity falls from `--highlight-peak` to 0 and is gone when it ends. Reduced motion draws none (M10). Put it in the element that carries the name. */
export const RenameMark = (props: { object: string }) => {
  const reduced = useContext(ReducedMotionContext);
  const [playing, setPlaying] = createSignal(false);
  let layer: HTMLSpanElement | undefined;

  createEffect(
    () => pulseOf(props.object).token(),
    (hit) => {
      if (!hit || reduced?.()) return;

      if (layer) {
        // A second rename of the same object restarts the one layer.
        layer.style.animation = "none";

        void layer.offsetWidth;
        layer.style.animation = "";
      }

      setPlaying(true);
    },
  );

  return (
    <Show when={playing()}>
      <span
        class="rename-mark"
        data-renamed=""
        aria-hidden="true"
        ref={(element) => {
          layer = element;
        }}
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
  // The cleanup cannot read `changed`, and the shell may already be detached from the page when it runs: both, and the shell's last box, are kept as they were.
  let shown = false;
  let box: DOMRect | undefined;

  const remember = () => {
    if (shell?.isConnected) box = shell.getBoundingClientRect();
  };

  createEffect(
    () => props.changed,
    (changed) => {
      shown = changed;
    },
  );

  // Any key, press or focus move may be what removes the field, and it runs before the removal.
  for (const type of ["keydown", "pointerdown", "focusout"])
    makeEventListener(document, type, remember, { capture: true });

  onCleanup(() => {
    if (!shell || reduced?.()) return;
    remember();

    if (box) leave(box, shown, shell.ownerDocument);
  });

  return (
    <span
      class="rename-shell"
      data-reduced={reduced?.() ? "" : undefined}
      ref={(element) => {
        shell = element;
        queueMicrotask(remember);
      }}
    >
      <Check shown={props.changed} save={props.save} />
    </span>
  );
};
