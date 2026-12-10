import type { JSX } from "@solidjs/web";

/** R9119a: the production build drops a rule naming an App class no source spells, so each row's class names are spelled whole here, never joined from a stem. */
const classes = {
  "rail-fold": { content: "rail-fold-content", name: "rail-fold-name" },
  "pad-fold": { content: "pad-fold-content", name: "pad-fold-name" },
} as const;

/** The content of a fold row: its optional glyph, then its label. The Rail's row adds a status glyph, the Pads' has none. */
export const FoldContent = (props: { label: string; glyph?: JSX.Element; /** The class stem of the row's own styles: the Pads tab's row is a Shelf row, not a Rail row, so the Rail's measurements and styles skip it. */ stem?: keyof typeof classes }) => (
  <span class={classes[props.stem ?? "rail-fold"].content}>{props.glyph}<span class={classes[props.stem ?? "rail-fold"].name}>{props.label}</span></span>
);
