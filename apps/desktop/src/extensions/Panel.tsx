import "./styles.css";
import { createMemo, createSignal, Show, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { Element } from "@contracts/extension/Element";
import type { Panel } from "@contracts/extension/Panel";
import { useConnectedProject } from "../state/connectedProject";
import { dirOf } from "../state/panels";
import { registerKeys } from "../keys/registry";
import { BusyButton } from "../ui/BusyButton";
import { icons } from "./icons";
import { copy } from "./copy";
import { copy as shared } from "../sharedCopy";

type Context = { panel: Panel; render: string; dir: string; down: boolean; chosen: string | undefined; choose: (id: string) => void; click: (element: string) => Promise<void> };

const draw = (id: string, context: Context): JSX.Element => {
  const element = context.panel.elements[id];

  return element ? drawn(element, id, context) : null;
};

const drawAll = (ids: readonly string[], context: Context): JSX.Element => ids.map(id => draw(id, context));

type Of<K extends Element["kind"]> = Extract<Element, { kind: K }>;

const nothing = (): JSX.Element => null;

const drawStack = (element: Of<"stack">, _id: string, context: Context): JSX.Element => {
  const waits = element.children.filter(child => context.panel.elements[child]?.kind === "wait-row");
  const others = element.children.filter(child => !waits.includes(child));

  const open = () => {
    const chosen = context.chosen === undefined ? undefined : context.panel.elements[context.chosen];

    return chosen?.kind === "wait-row" ? chosen : undefined;
  };

  const detail = () => {
    const wait = open();

    return wait ? drawAll(wait.children, context) : null;
  };

  return <div class="panel-stack">
    {drawAll(others, context)}
    <Show when={waits.length > 0}>
      <div class="panel-split">
        <ul class="panel-waits" role="listbox" aria-label={copy.waits}>{drawAll(waits, context)}</ul>
        <div class="panel-detail">{detail()}</div>
      </div>
    </Show>
  </div>;
};

const drawWait = (element: Of<"wait-row">, id: string, context: Context): JSX.Element => {
  const Icon = icons[element.icon];
  const chosen = () => context.chosen === id;

  return <li class="panel-wait" role="option" aria-selected={chosen() ? "true" : "false"} data-chosen={chosen() ? "" : undefined} aria-disabled={context.down ? "true" : undefined} onClick={() => { if (!context.down) context.choose(id); }}>
    <span class="panel-icon"><Icon size={16} aria-hidden="true" /></span><span class="panel-wait-title">{element.title}</span>
  </li>;
};

const drawRow = (element: Of<"row">, _id: string, context: Context): JSX.Element =>
  <div class="panel-row"><span class="panel-row-title">{element.title}</span>{element.chip ? <span class="panel-chip" data-tone="neutral">{element.chip}</span> : null}{element.since ? <span class="panel-since">{element.since}</span> : null}{drawAll(element.children, context)}</div>;

const drawButton = (element: Of<"button">, id: string, context: Context): JSX.Element =>
  <BusyButton kind="quiet" busyLabel={shared.sending} aria-disabled={context.down ? "true" : undefined} onClick={() => context.down ? undefined : context.click(id)}>{element.label}</BusyButton>;

type Drawers = { [K in Element["kind"]]: (element: Of<K>, id: string, context: Context) => JSX.Element };

/** #8070 draws the other eight kinds, and the panel has no text field (P16). */
const drawers: Drawers = {
  stack: drawStack, "wait-row": drawWait, row: drawRow, button: drawButton,
  heading: element => <h2 class="panel-title">{element.text}</h2>,
  text: element => <p class="panel-text">{element.text}</p>,
  chip: element => <span class="panel-chip" data-tone={element.tone}>{element.text}</span>,
  "step-track": nothing, "decision-head": nothing, "fact-row": nothing, "value-chip": nothing, "choice-row": nothing, "error-excerpt": nothing, "action-bar": nothing, "history-fold": nothing, input: nothing,
};

const drawn = (element: Element, id: string, context: Context): JSX.Element => {
  // SAFETY: `drawers[kind]` takes exactly the Element of that kind.
  const drawer = drawers[element.kind] as (element: Element, id: string, context: Context) => JSX.Element;

  return drawer(element, id, context);
};

/** U8069: the centre of an Extension's Mode: the panel the Daemon last read for it, its waits on one side and the open wait on the other. While the node is down the last panel stays, dimmed, with its controls off. */
const ExtensionPanel = (props: { id: string; name: string; down: boolean; health: string | null | undefined }) => {
  const { panels, app } = useConnectedProject();
  const dir = () => dirOf(props.id);
  const [focused, setFocused] = createSignal(false);
  let section: HTMLElement | undefined;

  void panels.read(untrack(dir));

  registerKeys({ kind: "region", element: () => section }, [{
    chords: ["ArrowUp", "ArrowDown"],
    when: () => !props.down,
    run: event => { event.preventDefault(); panels.move(dir(), event.key === "ArrowDown" ? 1 : -1); },
  }]);

  const drawing = createMemo(() => {
    const current = panels.current(dir());

    return current?.panel && current.render ? { panel: current.panel, render: current.render } : undefined;
  }, { equals: (a, b) => a?.render === b?.render });

  return <section class="extension-panel" ref={element => { section = element; }} tabindex="0" aria-label={copy.panel(props.name)} data-down={props.down ? "" : undefined} data-focused={focused() ? "" : undefined}
    onFocusIn={() => setFocused(true)} onFocusOut={event => { if (!(event.relatedTarget instanceof Node) || !event.currentTarget.contains(event.relatedTarget)) setFocused(false); }}>
    <Show when={props.down}><p class="panel-health">{props.health}</p></Show>
    <Show when={drawing()} keyed fallback={<p class="panel-empty">{copy.beforeShow}</p>}>
      {({ panel, render }) => draw(panel.root, { panel, render, dir: dir(), get down() { return props.down; }, get chosen() { return panels.chosen(dir()); }, choose: id => panels.choose(dir(), id), click: async element => { await app.rpc("panel.click", { render, element, inputs: {} }); } })}
    </Show>
  </section>;
};

/** U8069: the panel of the selected Extension's Mode, over the centre's Terminal panes; nothing for any other selection. */
export const ExtensionCentre = () => {
  const { rail } = useConnectedProject();

  const selected = createMemo(() => {
    const node = rail.nodes.find(each => each.id === rail.selected());

    return node?.kind === "extension" ? node : undefined;
  });

  return <Show when={selected()}>{node => <ExtensionPanel id={node().id} name={node().name} down={node().state === "stopped"} health={node().health} />}</Show>;
};
