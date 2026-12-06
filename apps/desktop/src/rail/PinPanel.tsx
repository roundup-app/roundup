import { createSignal, For, Show } from "solid-js";
import type { AgentNode } from "@contracts/agent/AgentNode";
import { Disclosure } from "../ui/Disclosure";
import { IconButton } from "../ui/IconButton";
import { cutSaid, pinReading, type PinRow } from "./pinFacts";
import { copy } from "./copy";
import { useConnectedProject } from "../state/connectedProject";
import "./pinPanel.css";

/** The Agent whose pin panel the Drawer was last opened for, so a second click on its 📌 closes it. */
export const [openPin, setOpenPin] = createSignal("");

const Row = (props: { row: PinRow }) => {
  const [open, setOpen] = createSignal(false);
  const words = () => `${props.row.note}${props.row.fixed ? ` ${copy.pinFixed}` : ""}`;

  return <>
    <tr class="pin-row" onClick={() => setOpen(!open())}>
      <td class="pin-said"><IconButton bare class="pin-row-button" aria-label={props.row.parts.said || props.row.parts.picked} aria-expanded={open() ? "true" : "false"}><i>{cutSaid(props.row.parts.said)}</i></IconButton></td>
      <td>{props.row.parts.picked}</td>
      <td class="pin-back"><span class="pin-mark-word" data-mark={props.row.mark}>{props.row.mark}</span> {words()}</td>
    </tr>
    <Show when={open()}>
      <tr class="pin-more"><td colspan={3}>
        <Show when={props.row.parts.said}>{said => <i class="pin-full">{said()}</i>}</Show>
        <Show when={props.row.parts.passedOver}>{passed => <p>{copy.pinPassedOver(passed())}</p>}</Show>
        <p><span class="pin-mark-word" data-mark={props.row.mark}>{props.row.mark}</span> {words()}</p>
      </td></tr>
    </Show>
  </>;
};

/** A8654b, A8654c: the facts of an Agent's pin that did not hold, and one line for the rest. It reads the node and keeps only which rows are open. */
export const PinPanel = (props: { id: string }) => {
  const connected = useConnectedProject();

  const node = (): AgentNode & { name: string } | undefined => {
    const found = connected.rail.nodes.find(each => each.id === props.id);

    return found?.kind === "agent" ? found : undefined;
  };

  const reading = () => {
    const pin = node()?.pin;

    return pin ? pinReading(pin, node()?.pin_checks) : undefined;
  };

  return <Show when={reading()}>{read => <section class="pin-panel">
    <h2>{node()?.name}</h2>
    <Show when={read().rows.length > 0}>
      <table>
        <colgroup><col /><col /><col /></colgroup>
        <thead><tr><th scope="col">{copy.pinSaid}</th><th scope="col">{copy.pinPicked}</th><th scope="col">{copy.pinCameBack}</th></tr></thead>
        <tbody><For each={read().rows}>{row => <Row row={row} />}</For></tbody>
      </table>
    </Show>
    <Show when={read().waiting.length > 0}>
      <Disclosure class="pin-waiting" label={copy.waiting(read().waiting.length)}>
        <For each={read().waiting}>{pick => <p class="pin-held">{pick}</p>}</For>
      </Disclosure>
    </Show>
    <Show when={read().rest.length > 0}>
      <Disclosure class="pin-rest" label={copy.held(read().rest.length)}>
        <For each={read().rest}>{pick => <p class="pin-held">{pick}</p>}</For>
      </Disclosure>
    </Show>
  </section>}</Show>;
};
