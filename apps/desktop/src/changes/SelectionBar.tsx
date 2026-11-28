import { createSignal, Show } from "solid-js";
import { Icon } from "../ink/Icon";
import { IconButton } from "../ui/IconButton";
import { Popover } from "../ui/Popover";
import { anchorBox } from "../ui/anchorBox";
import { copy } from "./copy";

/** U8033a: one bar at a time, beside the lines of the file the user last selected in. */
const [owner, setOwner] = createSignal<object>();

export const createBarOwner = () => {
  const token = {};

  return { shown: () => owner() === token, show: () => setOwner(token), hide: () => { if (owner() === token) setOwner(undefined); } };
};

/** U8033a: Pierre marks the selected lines in its own DOM; the bar sits beside the last of them, else beside the file's diff. */
const lastSelected = (host: HTMLElement | undefined) => [...host?.querySelector("diffs-container")?.shadowRoot?.querySelectorAll<HTMLElement>("[data-selected-line]") ?? []].at(-1);

/** U8033a: a zero-width box at the reader's inner right edge, as tall as the last selected row, so the bar sits inside the diff pane and centres on that row. */
const reach = (host: HTMLElement | undefined) => {
  const pane = host?.getBoundingClientRect() ?? new DOMRect();
  const row = anchorBox(lastSelected(host)) ?? pane;

  return new DOMRect(pane.right, row.top, 0, row.height);
};

/** U8033a: the icon buttons that explain the selected lines in words or as a diagram, or note them. */
export const SelectionBar = (props: { open: boolean; host: HTMLElement | undefined; explain: boolean; ask: (form: "words" | "diagram") => void; note: () => void; dismiss: () => void }) => (
  <Show when={props.open}>
    <Popover.Root open closeOnInteractOutside onOpenChange={({ open }) => { if (!open) props.dismiss(); }}>
      <Popover.Content side="left" align="center" class="selection-bar" aria-label={copy.selectionBar}
        anchor={{ getBoundingClientRect: () => reach(props.host) }}>
        <Show when={props.explain}>
          <IconButton aria-label={copy.explainWords} onClick={() => props.ask("words")}><Icon name="letter-text" /></IconButton>
          <IconButton aria-label={copy.explainDiagram} onClick={() => props.ask("diagram")}><Icon name="network" /></IconButton>
        </Show>
        <IconButton aria-label={copy.noteOn.lines} onClick={props.note}><Icon name="note-plus" /></IconButton>
      </Popover.Content>
    </Popover.Root>
  </Show>
);
