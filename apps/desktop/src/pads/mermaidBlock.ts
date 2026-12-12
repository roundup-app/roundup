import { tokenColour, tokenValue } from "../ui/tokenColour";
import { boxesOf, boxPlace, drawnSource } from "./boxLines";
import { appDark } from "../settings/preferences";
import { copy } from "./copy";
import { mapMermaidColours } from "./drawingColours";
import type { VisualMount } from "./visualBlocks";

/** The calls the Pad makes of Mermaid. */
export type MermaidApi = {
  initialize(config: { startOnLoad: boolean; securityLevel: "strict"; theme: "base"; themeVariables: Record<string, string | Record<string, string>>; xyChart: { height: number } }): void;
  parse(text: string): Promise<void>;
  render(id: string, text: string): Promise<{ svg: string }>;
};

let counter = 0;

/** U7312c: the five Pad colours, in the order a pie's slices take them. */
const padTones = ["--pad-blue", "--pad-green", "--pad-amber", "--pad-purple", "--red"];

/** The height Mermaid draws a pie at, before CSS shows it at the chart height. */
const MERMAID_PIE_HEIGHT = 450;

/** The error's first line: Mermaid's own message continues with a code frame. */
const firstLine = (error: Error) => error.message.split("\n")[0]?.trim() || copy.invalidDiagram;

/** The diagram as SVG text; rejects with Mermaid's error when the text is invalid. */
export const renderMermaid = async (mermaid: MermaidApi, text: string) => {
  const chartHeight = parseFloat(tokenValue("--pad-chart-height"));
  const grey = tokenColour("--grey");
  const hairline = tokenColour("--hairline");
  // U7312c: a pie's labels show at the small text size once the pie scales to the chart height.
  const pieLabel = `calc(var(--text-small) * ${MERMAID_PIE_HEIGHT / chartHeight})`;

  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: "base",
    themeVariables: {
      background: tokenColour("--ground"),
      primaryColor: tokenColour("--sunken"),
      primaryTextColor: tokenColour("--text"),
      primaryBorderColor: tokenColour("--grey"),
      lineColor: tokenColour("--grey"),
      secondaryColor: tokenColour("--sunken"),
      tertiaryColor: tokenColour("--ground"),
      textColor: tokenColour("--text"),
      fontFamily: tokenValue("--font-ui"),
      // U7312c: pie slices take the five Pad colours, labels are grey and lines are hairlines.
      ...Object.fromEntries(padTones.map((tone, at) => [`pie${at + 1}`, tokenColour(tone)])),
      // Mermaid draws slices at 0.7 opacity by default, which dulls the Pad colours.
      pieOpacity: "1",
      pieStrokeColor: tokenColour("--ground"),
      pieOuterStrokeColor: hairline,
      pieSectionTextColor: tokenColour("--ground"),
      pieLegendTextColor: grey,
      pieTitleTextColor: tokenColour("--text"),
      pieLegendTextSize: pieLabel,
      pieSectionTextSize: pieLabel,
      xyChart: {
        backgroundColor: tokenColour("--ground"),
        titleColor: tokenColour("--text"),
        plotColorPalette: tokenColour("--pad-blue"),
        xAxisLabelColor: grey,
        yAxisLabelColor: grey,
        xAxisTitleColor: grey,
        yAxisTitleColor: grey,
        xAxisTickColor: hairline,
        yAxisTickColor: hairline,
        xAxisLineColor: hairline,
        yAxisLineColor: hairline,
      },
    },
    // U7312c: an xychart's plot is the chart height Token tall.
    xyChart: { height: chartHeight },
  });
  // `parse` first: a failed `render` leaves its error diagram in the document.
  const drawn = mapMermaidColours(drawnSource(text), appDark() ? "dark" : "light");

  await mermaid.parse(drawn);

  return (await mermaid.render(`pad-mermaid-${counter++}`, drawn)).svg;
};

/** DB2: the box a click lands on, by the id Mermaid gives its node, `<svg id>-flowchart-<box>-<n>`. */
const boxAt = (event: MouseEvent) => {
  const node = event.target instanceof Element ? event.target.closest("g.node") : null;

  return { node, id: /flowchart-(.+)-\d+$/.exec(node?.id ?? "")?.[1] ?? null };
};

/** DB2: a click on a box with a line or link shows them under the drawing; any other click in the drawing clears them (DB3). */
const pick = (host: HTMLElement, text: string) => {
  const boxes = boxesOf(text);
  const place = boxPlace(host, boxes);

  if (!place) return;

  const clear = () => {
    host.querySelectorAll(".is-selected").forEach((node) => {
      node.classList.remove("is-selected");
      node.querySelector(":scope > .box-selected")?.remove();
    });
  };

  // Capture: the Pad opens a focused block's text on a click, which removes the drawing the line belongs to.
  // listener-owner: a capture-phase click must run before the diagram's own handlers; the host goes with the block.
  host.addEventListener(
    "click",
    (event) => {
      const { node, id } = boxAt(event);

      if (event.target instanceof Element && event.target.closest(".box-place")) return;

      clear();

      if (!place.show(id) || !node) return;
      event.stopPropagation();
      node.classList.add("is-selected");

      const mark = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      const box = node instanceof SVGGraphicsElement ? node.getBBox?.() : null;

      mark.setAttribute("class", "box-selected");
      mark.setAttribute("style", "fill: var(--selected); pointer-events: none");

      if (box) {
        mark.setAttribute("x", String(box.x));
        mark.setAttribute("y", String(box.y));
        mark.setAttribute("width", String(box.width));
        mark.setAttribute("height", String(box.height));
      }

      node.insertBefore(mark, node.querySelector(":scope > .label"));
    },
    true,
  );

  // Keyboard path: each box with a line or link is a button in reading order; Enter or Space clicks it.
  host.querySelectorAll<SVGGElement>("g.node").forEach((node) => {
    const id = /flowchart-(.+)-\d+$/.exec(node.id)?.[1];

    if (!id || !boxes.has(id)) return;
    node.setAttribute("role", "button");
    node.setAttribute("tabindex", "0");
    node.setAttribute("aria-label", node.textContent?.trim() || id);
    node.classList.add("box-target", "mermaid-box");

    // Mermaid's `#<svg id> .node rect` outranks any class rule, so the ground draws the node's `color`, which the hover and focus rules set.
    const ground = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    const box = node.getBBox?.();

    ground.setAttribute("class", "box-ground");
    ground.setAttribute("style", "fill: currentColor; stroke: none; pointer-events: none");

    if (box) {
      ground.setAttribute("x", String(box.x));
      ground.setAttribute("y", String(box.y));
      ground.setAttribute("width", String(box.width));
      ground.setAttribute("height", String(box.height));
    }

    node.insertBefore(ground, node.querySelector(":scope > .label"));
    // listener-owner: the node goes with the host's innerHTML.
    node.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      node.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    });
  });
};

/** U148: the block as SVG, or its text and one error line. */
export const mountMermaid = (mermaid: MermaidApi): VisualMount => (host, { text }) => {
  let live = true;

  host.classList.add("visual-mermaid");
  void renderMermaid(mermaid, text).then(
    (svg) => {
      // Mermaid's `strict` level has already sanitized the SVG.
      if (!live) return;
      host.innerHTML = svg;
      pick(host, text);
    },
    (error: Error) => {
      if (!live) return;
      const source = document.createElement("pre");
      const line = document.createElement("p");

      source.textContent = text;
      line.className = "visual-error";
      line.setAttribute("role", "alert");
      line.textContent = copy.mermaid(firstLine(error));
      host.replaceChildren(source, line);
    },
  );

  return () => {
    live = false;
  };
};
