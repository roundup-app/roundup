import { appDark, followAppAppearance } from "../settings/preferences";
import { boxesOf, boxPlace, drawnSource } from "./boxLines";
import { copy } from "./copy";
import { createElement } from "react";
import type { ComponentType } from "react";
import { createRoot } from "react-dom/client";
import * as v from "valibot";
import type { VisualMount } from "./visualBlocks";

export type CanvasElement = { id: string; version: number; isDeleted?: boolean; x?: number; y?: number; width?: number; height?: number };

/** Where the canvas shows the scene: a scene point is at `(point + scroll) * zoom` from the canvas corner. */
export type CanvasView = { scrollX: number; scrollY: number; zoom: { value: number } };

export type CanvasProps = {
  initialData: { elements: CanvasElement[]; scrollToContent: boolean };
  viewModeEnabled: boolean;
  zenModeEnabled: boolean;
  theme: "light" | "dark";
  UIOptions: { canvasActions: Record<string, boolean> };
  onChange(elements: readonly CanvasElement[], view?: CanvasView): void;
  /** Called once with the canvas handle; the Pad fits the scene to the canvas through it. */
  excalidrawAPI(api: { scrollToContent(target: readonly CanvasElement[], options: { fitToViewport: boolean; viewportZoomFactor: number }): void }): void;
};

/** The calls the Pad makes of Excalidraw. */
export type CanvasApi = {
  Excalidraw: ComponentType<CanvasProps>;
  /** Expands skeletons: a shape with a `label`, an arrow with `start` and `end` ids. Ids are kept, so a stored scene's bindings still point at their elements. */
  convertToExcalidrawElements(skeleton: Skeleton[], options: { regenerateIds: false }): CanvasElement[];
  /** Loads full elements a stored scene holds, keeping their bindings; converting them again would detach every arrow. */
  restoreElements(elements: Skeleton[]): CanvasElement[];
  /** Excalidraw's own SVG export of the elements: the drawing alone, with no tool bars. */
  exportToSvg(elements: CanvasElement[]): Promise<string>;
  /** Lays out Mermaid flowchart or sequence source as an editable scene. The converter loads on the first call, so a Pad without a Mermaid Drawing never requests it. */
  fromMermaid(text: string): Promise<CanvasElement[]>;
};

export type Skeleton = { type: string; id?: string | undefined; version?: number | undefined };

const Scene = v.object({ type: v.literal("excalidraw"), elements: v.array(v.looseObject({ type: v.string(), id: v.optional(v.string()), version: v.optional(v.number()) })) });

const parse = (text: string) => {
  const scene = v.safeParse(Scene, JSON.parse(text));

  if (!scene.success) throw new Error(copy.notAnExcalidrawScene);

  return scene.output.elements;
};

/** A scene the Pad itself wrote holds full elements; an Agent's holds skeletons. */
const isStored = (elements: Skeleton[]) => elements.length > 0 && elements.every((element) => element.version !== undefined);

const signature = (elements: readonly CanvasElement[]) => elements.map((element) => `${element.id}:${element.version}`).join(",");

/** A scene is JSON; any other body is Mermaid source (U7416a). */
const isScene = (text: string) => text.trimStart().startsWith("{");

const sceneElements = (canvas: CanvasApi, text: string) => {
  const skeleton = parse(text);

  return isStored(skeleton) ? canvas.restoreElements(skeleton) : canvas.convertToExcalidrawElements(skeleton, { regenerateIds: false });
};

/** U7415a: a Drawing's scene, or its Mermaid source laid out as one, as an SVG document; rejects when the text is neither. */
export const exportDrawing = async (canvas: CanvasApi, text: string) => {
  const elements = isScene(text) ? sceneElements(canvas, text) : await canvas.fromMermaid(drawnSource(text));

  return canvas.exportToSvg(elements.filter((element) => !element.isDeleted));
};

/** U149: an Excalidraw scene on a canvas, editable unless the Pad is read-only. */
export const mountDrawing = (canvas: CanvasApi): VisualMount => (host, { text, readonly, replace }) => {
  let root: ReturnType<typeof createRoot> | undefined;
  let stopAppearance: (() => void) | undefined;
  // Loading may touch versions; only the user's own gesture counts as an edit.
  let touched = false;
  // U7414c: the drawing shows clean (Excalidraw's view mode, no tool bars) until Edit.
  let editing = false;
  let render = () => {};

  const frame = document.createElement("div");
  const surface = document.createElement("div");

  frame.className = "visual-drawing-frame";
  surface.className = "visual-drawing-surface";
  frame.append(surface);
  const edit = document.createElement("button");

  const setEditing = (next: boolean) => {
    if (editing === next) return;
    editing = next;
    edit.hidden = next;
    host.classList.toggle("visual-drawing-editing", next);
    render();

    // Focus moves into the canvas once React has mounted the editing layers, so Esc reaches this block's capture handler.
    if (next) requestAnimationFrame(() => host.querySelector<HTMLElement>(".excalidraw")?.focus());

    // listener-owner: removed when Edit ends and on release
    if (next) document.addEventListener("pointerdown", outside, true);
    else document.removeEventListener("pointerdown", outside, true);
  };

  const outside = (event: PointerEvent) => {
    if (!(event.target instanceof Node) || !host.contains(event.target)) setEditing(false);
  };

  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !editing) return;
    event.stopPropagation();
    setEditing(false);
    edit.focus();
  };

  let live = true;

  const down = () => {
    touched = true;
  };

  host.classList.add("visual-drawing");
  host.addEventListener("pointerdown", down);
  host.addEventListener("keydown", () => (touched = true));
  // listener-owner: the mount's release function removes it
  host.addEventListener("keydown", escape, true);

  edit.type = "button";
  edit.dataset.button = "quiet";
  edit.className = "visual-drawing-edit";
  edit.textContent = copy.editDrawing;
  edit.hidden = readonly;
  // listener-owner: the mount's release function removes it
  edit.addEventListener("click", () => setEditing(true));
  host.append(frame);

  if (!readonly) frame.append(edit);

  const fail = () => {
    const source = document.createElement("pre");
    const line = document.createElement("p");

    source.textContent = text;
    line.className = "visual-error";
    line.setAttribute("role", "alert");
    line.textContent = copy.notAnExcalidrawScene;
    host.replaceChildren(source, line);
  };

  const show = (elements: CanvasElement[]) => {
    let last = signature(elements);
    let fitted = false;
    let view: CanvasView = { scrollX: 0, scrollY: 0, zoom: { value: 1 } };
    let picked: CanvasElement | undefined;
    let handle: Parameters<CanvasProps["excalidrawAPI"]>[0] | undefined;

    const initialData = { elements, scrollToContent: true };

    root = createRoot(surface);

    render = () => root?.render(
      createElement(canvas.Excalidraw, {
        initialData,
        viewModeEnabled: readonly || !editing,
        zenModeEnabled: readonly || !editing,
        theme: appDark() ? "dark" : "light",
        UIOptions: { canvasActions: { loadScene: false, saveToActiveFile: false, export: false, saveAsImage: false } },
        excalidrawAPI: (api) => (handle ??= fitted ? undefined : api),
        onChange: (current, next) => {
          // Excalidraw's constructor-time scroll is lost and measures the window; fit once the canvas has mounted and been measured.
          // The scene fills 60% of the canvas. The canvas is a fixed 360 px, so the 20% left above and below is 72 px, clear of Excalidraw's 57 px footer and its toolbar.
          if (handle) {
            handle.scrollToContent(elements, { fitToViewport: true, viewportZoomFactor: 0.6 });
            handle = undefined;
            fitted = true;
          }

          if (next) view = next;
          mark();

          if (readonly) return;

          if (!touched) {
            last = signature(current);

            return;
          }

          if (signature(current) === last) return;
          last = signature(current);
          // Visual slots preserve their own widget on this transaction; capture every scene
          // immediately so navigation or reload during a gesture cannot lose it.
          replace(JSON.stringify({ type: "excalidraw", version: 2, elements: current.filter((element) => !element.isDeleted) }));
        },
      }),
    );

    const targets = new Map<CanvasElement, HTMLElement>();

    const mark = () => {
      const overlay = surface.querySelector<HTMLElement>(":scope > .box-selected");

      targets.forEach((target, element) => {
        target.style.left = `${((element.x ?? 0) + view.scrollX) * view.zoom.value}px`;
        target.style.top = `${((element.y ?? 0) + view.scrollY) * view.zoom.value}px`;
        target.style.width = `${(element.width ?? 0) * view.zoom.value}px`;
        target.style.height = `${(element.height ?? 0) * view.zoom.value}px`;
      });

      if (!picked) return overlay?.remove();
      const shown = overlay ?? surface.appendChild(Object.assign(document.createElement("div"), { className: "box-selected" }));
      const { zoom, scrollX, scrollY } = view;

      shown.dataset.box = picked.id;
      shown.style.left = `${((picked.x ?? 0) + scrollX) * zoom.value}px`;
      shown.style.top = `${((picked.y ?? 0) + scrollY) * zoom.value}px`;
      shown.style.width = `${(picked.width ?? 0) * zoom.value}px`;
      shown.style.height = `${(picked.height ?? 0) * zoom.value}px`;
    };

    const boxes = isScene(text) ? new Map() : boxesOf(text);
    const place = boxPlace(host, boxes);

    // DB2: a click on a box with a line or link shows them under the drawing; any other click on the drawing clears them (DB3). Excalidraw's view mode reports no hit, so the click's scene point is tested against the boxes.
    // Keyboard path: each box with a line or link has a focusable button over it, in scene order; Enter or Space picks it.
    if (place)
      for (const element of elements) {
        if (!boxes.has(element.id) || element.isDeleted) continue;
        const target = document.createElement("button");

        target.type = "button";
        target.className = "box-target";
        target.setAttribute("aria-label", element.id);
        // listener-owner: the target is a child of the surface, removed with the block.
        target.addEventListener("click", (event) => {
          event.stopPropagation();
          picked = element;
          place.show(element.id);
          mark();
        });
        targets.set(element, target);
        surface.append(target);
      }

    if (place)
      // listener-owner: the surface is torn down with the block, which has no Solid owner.
      surface.addEventListener("click", (event) => {
        if (editing) return;

        const corner = (surface.querySelector(".excalidraw") ?? surface).getBoundingClientRect();
        const x = (event.clientX - corner.left) / view.zoom.value - view.scrollX;
        const y = (event.clientY - corner.top) / view.zoom.value - view.scrollY;
        const area = (element: CanvasElement) => (element.width ?? 0) * (element.height ?? 0);
        const hits = elements.filter((element) => boxes.has(element.id) && !element.isDeleted && x >= (element.x ?? 0) && x <= (element.x ?? 0) + (element.width ?? 0) && y >= (element.y ?? 0) && y <= (element.y ?? 0) + (element.height ?? 0));

        picked = hits.sort((a, b) => area(a) - area(b))[0];
        place.show(picked?.id ?? null);
        mark();
      });

    render();
    stopAppearance = followAppAppearance(render);
  };

  if (isScene(text)) {
    try {
      show(sceneElements(canvas, text));
    } catch {
      fail();
    }
  } else {
    canvas.fromMermaid(drawnSource(text)).then(
      (elements) => {
        if (live) show(elements);
      },
      () => {
        if (live) fail();
      },
    );
  }

  return () => {
    live = false;
    document.removeEventListener("pointerdown", outside, true);
    stopAppearance?.();
    // Unmounting during React's own render pass throws; defer it.
    queueMicrotask(() => root?.unmount());
  };
};
