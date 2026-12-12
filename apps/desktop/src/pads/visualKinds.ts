import { createElement } from "react";
import { useContext } from "solid-js";
import { ConnectedProjectContext } from "../state/connectedProject";
import { isDoor } from "../state/doorNode";
import { loadLayout } from "../ui/graphLayout";
import { copy } from "./copy";
import type { CanvasApi } from "./drawingBlock";
import { mountDrawing } from "./drawingBlock";
import type { MermaidApi } from "./mermaidBlock";
import { mountMermaid } from "./mermaidBlock";
import { mountPick } from "./pickBlock";
import { mountToy } from "./toyBlock";
import type { AskFill, Controls, StatechartApi } from "./statechartBlock";
import { mountStatechart } from "./statechartBlock";
import { notDrawn, showUnreadable } from "./visualBlocks";
import type { VisualKind, VisualMount } from "./visualBlocks";

/** Where each renderer comes from. A renderer's module is requested when the first block of its kind mounts, never for a Pad without one. */
export type Renderers = {
  mermaid(): Promise<MermaidApi>;
  canvas(): Promise<CanvasApi>;
  statechart(): Promise<StatechartApi>;
};

export const bundledRenderers: Renderers = {
  statechart: async () => {
    const [{ createMachine, createActor }, layout, { XYPanZoom, getViewportForBounds, PanOnScrollMode }] = await Promise.all([import("xstate"), loadLayout(), import("@xyflow/system")]);

    return {
      createMachine: (config) => {
        // SAFETY: the config is a plain states map with string targets, which `createMachine` accepts.
        const machine = createMachine(config as never);

        return () => createActor(machine);
      },
      layout,
      XYPanZoom,
      getViewportForBounds,
      panOnScrollMode: PanOnScrollMode.Free,
    };
  },
  mermaid: async () => {
    const { default: mermaid } = await import("mermaid");

    return {
      initialize: (config) => mermaid.initialize(config),
      parse: async (text) => {
        await mermaid.parse(text);
      },
      render: (id, text) => mermaid.render(id, text),
    };
  },
  canvas: async () => {
    const [module] = await Promise.all([import("@excalidraw/excalidraw"), import("@excalidraw/excalidraw/index.css").then(() => import("./excalidraw.css"))]);

    return {
      // SAFETY: CanvasProps lists the props this Pad passes, each a subset of what Excalidraw accepts and reports.
      Excalidraw: (props) => createElement(module.Excalidraw, props as never),
      // SAFETY: a skeleton is Excalidraw's own input shape, and its output elements all carry `id` and `version`.
      convertToExcalidrawElements: (skeleton, options) => module.convertToExcalidrawElements(skeleton as never, options),
      // SAFETY: stored elements are Excalidraw's own output, and restoring them keeps `id` and `version`.
      restoreElements: (elements) => module.restoreElements(elements as never, null) as never,
      exportToSvg: async (elements) =>
        // SAFETY: the elements are Excalidraw's own output, as in `restoreElements`.
        new XMLSerializer().serializeToString(await module.exportToSvg({ elements: elements as never, appState: { exportBackground: true, viewBackgroundColor: "#ffffff" }, files: null })),
      fromMermaid: async (text) => {
        const { parseMermaidToExcalidraw } = await import("@excalidraw/mermaid-to-excalidraw");
        const { elements } = await parseMermaidToExcalidraw(text);

        // SAFETY: the converter's output is a skeleton, and Excalidraw's own expansion gives it ids and versions.
        return module.convertToExcalidrawElements(elements as never, { regenerateIds: false });
      },
    };
  },
};

const lazy = <Api>(load: () => Promise<Api>, mount: (api: Api) => VisualMount): VisualMount => (host, context) => {
  let release: (() => void) | undefined;
  let live = true;

  // A renderer that fails to load or to draw shows the block's text and the failure, never an empty block.
  void load()
    .then((api) => {
      if (live) release = mount(api)(host, context);
    })
    .catch((failure: Error) => {
      if (live) release = showUnreadable(host, context.text, notDrawn(failure));
    });

  return () => {
    live = false;
    release?.();
  };
};

let renderers = bundledRenderers;

/** Swaps where the renderers come from; a test passes its own. */
export const useRenderers = (next: Renderers) => {
  renderers = next;
};

/** The empty Drawing the `/` menu inserts. */
export const emptyDrawing = { language: "excalidraw", body: '{"type":"excalidraw","version":2,"elements":[]}' };

/** The renderers in use, for the export of a Pad's blocks. */
export const currentRenderers = () => renderers;

/** The statechart viewer for a surface that draws its own controls, requested as a Pad's is. */
export const statechartMount = (controls: Controls, ask?: AskFill): VisualMount => lazy(renderers.statechart, (api) => mountStatechart(api, controls, ask));

const drawnKinds = (ask?: AskFill) =>
  new Map<string, VisualKind>([
    ["mermaid", { fullScreen: true, textWhenFocused: true, mount: lazy(renderers.mermaid, mountMermaid) }],
    ["statechart", { fullScreen: true, textWhenFocused: false, mount: lazy(renderers.statechart, (api) => mountStatechart(api, undefined, ask)) }],
    ["excalidraw", { fullScreen: true, textWhenFocused: false, mount: lazy(renderers.canvas, mountDrawing) }],
  ]);

/** PK1: a `pick` block's options are drawn by the kinds above; `onPick` hears the writing Agent's name (or none) and the letter. A `toy` block (TY1) is drawn beside it; `onUse` hears the writing Agent's name and the fill. */
export const visualKinds = (onFill: (agent: string | null, fill: string) => void = () => {}) => {
  const kinds = drawnKinds(onFill);

  kinds.set("pick", { textWhenFocused: false, mount: mountPick(() => drawnKinds(), (agent, letter) => onFill(agent, copy.pickFill(letter))) });
  kinds.set("toy", { textWhenFocused: false, mount: mountToy(onFill) });

  return kinds;
};

/** PK3, TY3: a block fills the Ask bar; PK9: the fill names the writing Agent only when exactly one Door, of either kind and at any depth, has that Rail name. */
export const useAskFill = () => {
  const connected = useContext(ConnectedProjectContext);

  return (agent: string | null, fill: string) => {
    const wanted = agent?.trim().toLowerCase();
    const named = wanted === undefined ? [] : (connected?.rail.nodes ?? []).filter((node) => isDoor(node) && node.name.trim().toLowerCase() === wanted);
    const who = named.length === 1 && named[0] ? `@${named[0].name} ` : "";

    connected?.panels.fillAsk(`${who}${fill}`);
  };
};
