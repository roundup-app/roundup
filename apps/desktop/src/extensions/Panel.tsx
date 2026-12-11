import "./styles.css";
import { createMemo, createSignal, For, Show, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { Element } from "@contracts/extension/Element";
import type { Panel } from "@contracts/extension/Panel";
import { useConnectedProject } from "../state/connectedProject";
import { dirOf } from "../state/panels";
import { registerKeys } from "../keys/registry";
import { BusyButton } from "../ui/BusyButton";
import { Disclosure } from "../ui/Disclosure";
import { IconButton } from "../ui/IconButton";
import { Listbox, ListboxItem } from "../ui/Listbox";
import { KeyChip } from "../keys/KeyChip";
import { PANEL_KEYS } from "../keys/chords";
import { choiceIcon, icons, stepState } from "./icons";
import type { Glyph } from "@contracts/extension/Glyph";
import type { Shade } from "@contracts/extension/Shade";
import { copy } from "./copy";
import { drawStatechart } from "./Statechart";

type Context = { panel: Panel; render: string; dir: string; down: boolean; focused: boolean; spent: boolean; chosen: string | undefined; choose: (id: string) => void; click: (element: string) => Promise<void>; ask: (item: string) => void; answer: (todo: number, choice: string) => void; open: (agent: string) => void };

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

  const headed = context.panel.elements[others[0] ?? ""]?.kind === "heading" && context.panel.elements[others[1] ?? ""]?.kind === "sentence";

  const open = () => {
    const chosen = context.chosen === undefined ? undefined : context.panel.elements[context.chosen];

    return chosen?.kind === "wait-row" ? chosen : undefined;
  };

  const detail = () => {
    const wait = open();

    return wait ? drawAll(wait.children, context) : null;
  };

  return <div class="panel-stack">
    {headed ? <div class="panel-head">{drawAll(others.slice(0, 2), context)}</div> : null}
    {drawAll(headed ? others.slice(2) : others, context)}
    <Show when={waits.length > 0}>
      <div class="panel-split">
        <div class="panel-list">
        <Listbox class="panel-waits" label={copy.waits} disabled={context.down} value={context.chosen} onValueChange={context.choose}>{drawAll(waits, context)}</Listbox>
        <p class="panel-foot">{context.focused ? copy.footFocused : copy.footUnfocused}</p>
        </div>
        <div class="panel-detail">{detail()}</div>
      </div>
    </Show>
  </div>;
};

const NUMBERED = /^(#\d+)\s+(.*)$/;

/** A title that opens with `#<n> `, its number drawn quiet. */
const numbered = (title: string): JSX.Element => {
  const split = NUMBERED.exec(title);

  return split ? <><span class="panel-meta">{split[1]}</span> {split[2]}</> : title;
};

const drawWait = (element: Of<"wait-row">, id: string, context: Context): JSX.Element => {
  const Icon = icons[element.icon];
  const named = element.chip ? context.panel.elements[element.chip] : undefined;
  const chip = named?.kind === "chip" ? named : undefined;

  return <ListboxItem class="panel-wait" value={id}>
    <span class="panel-icon" data-tone={element.tone ?? undefined}><Icon size={16} aria-hidden="true" /></span>
    <span class="panel-wait-title">{numbered(element.title)}</span>
    {chip ? <span class="panel-chip" data-tone={chip.tone}>{chip.text}</span> : null}
  </ListboxItem>;
};

const drawLead = (element: Of<"heading">): JSX.Element =>
  element.tone ? <h2 class="panel-lead" data-shade={element.tone}>{element.text}</h2> : <h2 class="panel-title">{numbered(element.text)}</h2>;

const drawSentence = (element: Of<"sentence">, _id: string, context: Context): JSX.Element =>
  <p class="panel-sentence">
    <For each={element.parts}>{part => part.link
      ? <button type="button" class="panel-link" onClick={() => context.choose(part.link ?? "")}>{part.text}</button>
      : <span data-shade={part.tone ?? undefined}>{part.text}</span>}</For>
  </p>;

const drawRow = (element: Of<"row">, _id: string, context: Context): JSX.Element => {
  const named = element.chip ? context.panel.elements[element.chip] : undefined;
  const chip = named?.kind === "chip" ? named : undefined;

  return <div class="panel-row"><span class="panel-row-title">{element.title}</span>{chip ? <span class="panel-chip" data-tone={chip.tone}>{chip.text}</span> : null}{element.since ? <span class="panel-since">{element.since}</span> : null}{drawAll(element.children, context)}</div>;
};

const asking = (element: Of<"button">): boolean => element.action.name === "ask" || element.action.name === "answer";

/** EP20, HU7: an ask button opens the Ask bar on its item and an answer button calls `todo.answer`; neither calls `panel.click`. */
const press = (element: Of<"button">, id: string, context: Context): void => {
  if (element.action.open) {
    context.open(element.action.open.agent);

    return;
  }

  if (element.action.answer) {
    context.answer(element.action.answer.todo, element.action.answer.choice);

    return;
  }

  if (asking(element)) {
    if (element.action.ask) context.ask(element.action.ask.item);

    return;
  }

  if (!off(context)) void context.click(id);
};

const off = (context: Context): boolean => context.down || context.spent;

const opens = (element: Of<"button">): boolean => element.action.open != null;

/** EP24: an `open` press runs in the App and spends no render, so only the panel being down stops it. */
const blocked = (element: Of<"button">, context: Context): boolean => opens(element) ? false : off(context);

const drawButton = (element: Of<"button">, id: string, context: Context): JSX.Element =>
  <BusyButton kind="quiet" busyLabel={copy.sending} aria-disabled={blocked(element, context) ? "true" : undefined} onClick={() => blocked(element, context) ? undefined : press(element, id, context)}>{element.label}</BusyButton>;

const drawQuiet = (element: Of<"button">, id: string, context: Context): JSX.Element => {
  const Icon = element.icon ? icons[element.icon] : undefined;

  if (!Icon) return drawButton(element, id, context);

  const disabled = () => !asking(element) && blocked(element, context);

  return <IconButton class="panel-quiet" aria-label={element.label} aria-disabled={disabled() ? "true" : undefined} onClick={() => press(element, id, context)}>
    <Icon size={16} aria-hidden="true" />
  </IconButton>;
};

const drawDefault = (element: Of<"button">, id: string, context: Context): JSX.Element =>
  <BusyButton kind="primary" class="panel-default" busyLabel={copy.sending} aria-disabled={blocked(element, context) ? "true" : undefined} onClick={() => blocked(element, context) ? undefined : press(element, id, context)}>
    {element.label}<Show when={context.focused && !blocked(element, context) && !element.action.answer}><KeyChip keys={PANEL_KEYS.act} /></Show>
  </BusyButton>;

const shadeTone = (shade: Shade | null | undefined) => shade === "amber" ? "waiting" : shade === "red" ? "fault" : "neutral";

const GLYPHS: Record<Exclude<Glyph, "none">, { icon: "circle-check" | "circle-x" | "contrast"; tone: string }> = {
  pass: { icon: "circle-check", tone: "pass" }, fail: { icon: "circle-x", tone: "fail" }, partial: { icon: "contrast", tone: "partial" },
};

const GlyphMark = (props: { glyph: Glyph }) => {
  const mark = () => props.glyph === "none" ? undefined : GLYPHS[props.glyph];

  return <Show when={mark()} fallback={<span class="panel-glyph" aria-hidden="true" />}>{found => {
    const Icon = icons[found().icon];

    return <span class="panel-glyph" data-tone={found().tone} aria-hidden="true"><Icon size={16} aria-hidden="true" /></span>;
  }}</Show>;
};

const drawStepTrack = (element: Of<"step-track">, _id: string, context: Context): JSX.Element =>
  <div class="panel-steps" data-tone={shadeTone(element.tone)}>
    <ol class="panel-step-list">
      <For each={element.steps}>{(step, index) => <li class="panel-step" data-state={stepState(index(), element.at, element.passed)}>
        <Show when={element.actions?.[index()]?.open?.agent} fallback={step}>{agent => <button type="button" data-button="quiet" class="panel-step-open" aria-current={index() === element.at ? "step" : undefined} onClick={() => context.open(agent())}>{step}</button>}</Show>
      </li>}</For>
    </ol>
    <span class="panel-meta">{element.label}</span>
  </div>;

const drawDecision = (element: Of<"decision-head">): JSX.Element => {
  const Icon = icons["message-circle-question"];

  return <div class="panel-decision">
    <span class="panel-icon"><Icon size={16} aria-hidden="true" /></span>
    <div class="panel-decision-text">
      <p class="panel-question">{element.question}</p>
      <Show when={element.reason}><p class="panel-meta">{element.reason}</p></Show>
    </div>
  </div>;
};

const drawFact = (element: Of<"fact-row">): JSX.Element => {
  const Icon = icons[element.icon];

  return <div class="panel-fact" data-tone={shadeTone(element.tone)}>
    <span class="panel-icon"><Icon size={16} aria-hidden="true" /></span>
    <span class="panel-label">{element.label}</span>
    <span class="panel-value"><GlyphMark glyph={element.glyph} /><span class="panel-value-text" data-mono={element.mono ? "" : undefined}>{element.value}</span><Show when={element.note}><span class="panel-meta">{element.note}</span></Show></span>
  </div>;
};

const drawChoice = (element: Of<"choice-row">): JSX.Element => {
  const Icon = icons[choiceIcon(element.run)];

  return <div class="panel-choice">
    <span class="panel-icon"><Icon size={16} aria-hidden="true" /></span>
    <span class="panel-choice-title">{element.title}</span>
    <Show when={element.pick}><span class="panel-chip" data-tone="neutral">{element.pick}</span></Show>
    <Show when={element.beat}><span class="panel-meta">{copy.beat(element.beat ?? "")}</span></Show>
  </div>;
};

const drawError = (element: Of<"error-excerpt">): JSX.Element => {
  const Icon = icons["triangle-alert"];

  return <div class="panel-error">
    <span class="panel-icon"><Icon size={16} aria-hidden="true" /></span>
    <div class="panel-error-text">
      <p class="panel-error-first">{element.first}</p>
      <Show when={element.hidden > 0}>
        <Disclosure class="panel-fold" label={copy.moreLines(element.hidden, element.full.length)}><pre class="panel-error-full">{element.full}</pre></Disclosure>
      </Show>
    </div>
  </div>;
};

const Ticks = (props: { outcomes: readonly Glyph[] }) =>
  <span class="panel-ticks"><For each={props.outcomes}>{outcome => <span class="panel-tick" data-outcome={outcome} aria-hidden="true" />}</For></span>;

const drawHistory = (element: Of<"history-fold">): JSX.Element => {
  const earlier = () => element.outcomes.slice(0, Math.max(0, element.outcomes.length - element.recent.length));

  return <div class="panel-history">
    <Disclosure class="panel-fold" label={element.summary}>
      <div class="panel-history-body">
        <Ticks outcomes={element.outcomes} />
        <For each={element.recent}>{run => <p class="panel-run">{run}</p>}</For>
        <Show when={element.earlier > 0}>
          <Disclosure class="panel-fold" label={copy.showEarlier(element.earlier)}><Ticks outcomes={earlier()} /></Disclosure>
        </Show>
      </div>
    </Disclosure>
  </div>;
};

const drawActions = (element: Of<"action-bar">, _id: string, context: Context): JSX.Element =>
  <div class="panel-actions">
    <For each={element.children}>{id => {
      const child = context.panel.elements[id];

      if (child?.kind !== "button") return draw(id, context);

      return id === element.default && (!asking(child) || child.action.answer) ? drawDefault(child, id, context) : drawQuiet(child, id, context);
    }}</For>
  </div>;

type Drawers = { [K in Element["kind"]]: (element: Of<K>, id: string, context: Context) => JSX.Element };

/** U8070: the panel has no text field (P16), so `input` draws nothing. */
const drawers: Drawers = {
  stack: drawStack, "wait-row": drawWait, row: drawRow, button: drawButton,
  heading: drawLead, sentence: drawSentence,
  text: element => <p class="panel-text">{element.text}</p>,
  chip: element => <span class="panel-chip" data-tone={element.tone}>{element.text}</span>,
  "step-track": drawStepTrack, statechart: (element, id, context) => drawStatechart(`${context.dir}/${id}`, element, context.open), "decision-head": drawDecision, "fact-row": drawFact, "choice-row": drawChoice, "error-excerpt": drawError, "action-bar": drawActions, "history-fold": drawHistory,
  "value-chip": element => <span class="panel-chip" data-tone={shadeTone(element.tone)}>{element.text}</span>,
  input: nothing,
};

const drawn = (element: Element, id: string, context: Context): JSX.Element => {
  // SAFETY: `drawers[kind]` takes exactly the Element of that kind.
  const drawer = drawers[element.kind] as (element: Element, id: string, context: Context) => JSX.Element;

  return drawer(element, id, context);
};

/** The element id the chosen wait's action bar names as its default. */
const defaultOf = (panel: Panel, chosen: string | undefined): string | undefined => {
  const wait = chosen === undefined ? undefined : panel.elements[chosen];

  if (wait?.kind !== "wait-row") return undefined;

  for (const id of wait.children) {
    const child = panel.elements[id];

    if (child?.kind !== "action-bar") continue;

    const button = panel.elements[child.default];

    return button?.kind === "button" && !asking(button) ? child.default : undefined;
  }

  return undefined;
};

/** U8069: the centre of an Extension's Mode: the panel the Daemon last read for it, its waits on one side and the open wait on the other. While the node is down the last panel stays, dimmed, with its controls off. */
const ExtensionPanel = (props: { id: string; name: string; down: boolean; health: string | null | undefined }) => {
  const { panels, app, rail } = useConnectedProject();
  const dir = () => dirOf(props.id);
  const [focused, setFocused] = createSignal(false);
  const [sent, setSent] = createSignal<string>();
  let section: HTMLElement | undefined;

  void panels.read(untrack(dir));

  const drawing = createMemo(() => {
    const current = panels.current(dir());

    return current?.panel && current.render ? { panel: current.panel, render: current.render } : undefined;
  }, { equals: (a, b) => a?.render === b?.render });

  const spent = () => sent() === drawing()?.render;

  const click = async (render: string, element: string): Promise<void> => {
    if (props.down || sent() === render) return;

    setSent(render);
    await app.rpc("panel.click", { render, element, inputs: {} });
  };

  registerKeys({ kind: "region", element: () => section }, [{
    chords: ["ArrowUp", "ArrowDown"],
    when: () => !props.down,
    run: event => {
      if (event.target instanceof Element && event.target.closest("[role=listbox]")) return;

      event.preventDefault(); panels.move(dir(), event.key === "ArrowDown" ? 1 : -1); },
  }, {
    chords: ["Enter"],
    when: event => !props.down && focused() && !(event.target instanceof Element && event.target.closest("button, [role=button], [role=listbox]")),
    run: event => {
      const now = drawing();
      const element = now ? defaultOf(now.panel, panels.chosen(dir())) : undefined;
      const button = element === undefined ? undefined : now?.panel.elements[element];

      if (!now || element === undefined || button?.kind !== "button") return;

      event.preventDefault();

      if (button.action.open) {
        open(button.action.open.agent);

        return;
      }

      void click(now.render, element);
    },
  }]);

  const open = (agent: string) => rail.select(agent, "open");

  return <section class="extension-panel" ref={element => { section = element; }} tabindex="0" aria-label={copy.panel(props.name)} data-down={props.down ? "" : undefined} data-focused={focused() ? "" : undefined}
    onFocusIn={() => setFocused(true)} onFocusOut={event => { if (!(event.relatedTarget instanceof Node) || !event.currentTarget.contains(event.relatedTarget)) setFocused(false); }}>
    <Show when={props.down}><p class="panel-health">{props.health}</p></Show>
    <Show when={drawing()} keyed fallback={<p class="panel-empty">{copy.beforeShow}</p>}>
      {({ panel, render }) => draw(panel.root, { panel, render, dir: dir(), get down() { return props.down; }, get focused() { return focused(); }, get spent() { return spent(); }, get chosen() { return panels.chosen(dir()); }, choose: id => panels.choose(dir(), id), click: element => click(render, element), ask: item => panels.askOn(props.name, item), answer: (todo, choice) => { void app.rpc("todo.answer", { id: todo, choice }); }, open })}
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
