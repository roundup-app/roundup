import type ELKClass from "elkjs/lib/elk.bundled.js";

export type Point = { x: number; y: number };

export type Size = { width: number; height: number };

export type Layout = {
  width: number;
  height: number;
  boxes: Record<string, Point>;
  routes: Record<string, Point[]>;
  labels: Record<string, Point>;
};

/** What a graph asks of the layout beyond the Pad statechart's defaults: elk's own `layoutOptions`, laid over them; a move without a label size carries no label. */
export type LayoutOptions = { elk?: Record<string, string> };

/** Places each box (`[id, size]`), routes each move (under the default SPLINES a cubic spline's points, start then two controls per segment, then the end; under ORTHOGONAL a polyline's corners) and centres its label where it is clear of boxes and other lines; `moves` are `[key, from, to, label size]`. */
export type LayoutGraph = (
  boxes: [string, Size][],
  moves: [string, string, string, Size?][],
  direction?: "DOWN" | "RIGHT",
  options?: LayoutOptions,
) => Promise<Layout>;

/** The one layered layout the App draws graphs with (a Pad's statechart, the Changes readback's diagram): `elkjs`, requested when the first graph draws and never before. */
export const loadLayout = async (load: () => Promise<{ default: typeof ELKClass }> = () => import("elkjs/lib/elk.bundled.js")): Promise<LayoutGraph> => {
  const { default: ELK } = await load();
  const elk = new ELK();

  return async (boxes, moves, direction = "DOWN", options = {}) => {
    const graph = await elk.layout({
      id: "root",
      layoutOptions: {
        "elk.algorithm": "layered",
        "elk.direction": direction,
        "elk.edgeRouting": "SPLINES",
        "elk.edgeLabels.inline": "true",
        ...options.elk,
      },
      children: boxes.map(([id, size]) => ({ id, ...size })),
      edges: moves.map(([id, from, to, label]) => ({
        id,
        sources: [from],
        targets: [to],
        labels: label ? [{ text: id, ...label }] : [],
      })),
    });

    const point = (at: { x: number; y: number }) => ({ x: at.x, y: at.y });

    const labelAt = (edge: {
      labels?: { x?: number; y?: number; width?: number; height?: number }[];
    }) => {
      const label = edge.labels?.[0];

      return {
        x: (label?.x ?? 0) + (label?.width ?? 0) / 2,
        y: (label?.y ?? 0) + (label?.height ?? 0) / 2,
      };
    };

    return {
      width: (graph.width ?? 0) + 1,
      height: (graph.height ?? 0) + 1,
      boxes: Object.fromEntries(
        (graph.children ?? []).map((child) => [
          child.id,
          { x: child.x ?? 0, y: child.y ?? 0 },
        ]),
      ),
      labels: Object.fromEntries(
        (graph.edges ?? []).map((edge) => [edge.id, labelAt(edge)]),
      ),
      routes: Object.fromEntries(
        (graph.edges ?? []).map((edge) => {
          const section = edge.sections?.[0];

          return [
            edge.id,
            section
              ? [
                  point(section.startPoint),
                  ...(section.bendPoints ?? []).map(point),
                  point(section.endPoint),
                ]
              : [],
          ];
        }),
      ),
    };
  };
};
