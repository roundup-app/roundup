import { cleanup, fireEvent, render, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mountAskBar, input, press } from "../ask/askFixture";
import { ConnectedProjectContext } from "../state/connectedProject";
import { ToastHost } from "../testing/toastHost";
import PadRichEditor from "./PadRichEditor";
import type { PadEditorHandle } from "./PadRichEditor";
import type { MermaidApi } from "./mermaidBlock";
import { bundledRenderers, useRenderers } from "./visualKinds";
import { readPick } from "./pickBlock";
import { copy } from "./copy";
import { AskBar } from "../ask/AskBar";
import type { RailNode } from "@contracts/agent/RailNode";
import { agent, workstream } from "../testing/nodes";

Range.prototype.getClientRects ??= () => document.body.getClientRects();

Range.prototype.getBoundingClientRect ??= () => new DOMRect();

const fake: MermaidApi = {
  initialize: () => {},
  parse: async () => {},
  render: async (_id, text) => ({ svg: `<svg data-source="${text.length}"><text>drawn</text></svg>` }),
};

beforeEach(() => {
  useRenderers({ ...bundledRenderers, mermaid: async () => fake });
});

afterEach(() => {
  cleanup();
  useRenderers(bundledRenderers);
});


const option = (caption: string, content: string) => `--- ${caption}\n${content}\n`;

const flow = "````mermaid\ngraph TD\nA-->B\n````";

const table = "| a | b |\n|---|---|\n| 1 | 2 |";

const code = "````ts\nconst x = 1;\n````";

const block = (agent: string | null, ...options: string[]) => `\`\`\`\`\`pick\n${agent ? `agent: ${agent}\n` : ""}${options.join("")}\`\`\`\`\`\n`;

const three = (agent: string | null = "docs") => block(agent, option("Flow", flow), option("Grid", table), option("Plain", code));

const mountPad = async (source: string, tree?: RailNode[]) => {
  const mounted = await mountAskBar([], null, tree);
  const writes = { change: 0, text: 0 };
  let editor: PadEditorHandle | undefined;

  render(() => <ToastHost><ConnectedProjectContext value={mounted.connected}>
    <PadRichEditor item="pad" label="Body" text={`before\n\n${source}\nafter\n`} readonly={false} autofocus={false} onChange={() => { writes.change++; }} onText={() => { writes.text++; }} onBlur={() => {}} onReady={(ready) => { editor = ready; }} />
  </ConnectedProjectContext></ToastHost>);
  await waitFor(() => expect(editor).toBeDefined());

  if (!editor) throw new Error("no editor");
  await waitFor(() => expect(document.querySelector(".visual-pick")).not.toBeNull());

  return { ...mounted, writes, editor, source: `before\n\n${source}\nafter\n` };
};

const options = () => [...document.querySelectorAll<HTMLElement>(".pick-option")];

const at = (index: number) => {
  const found = options()[index];

  if (!found) throw new Error(`no option ${index}`);

  return found;
};

const sent = (app: { calls: { method: string; params: unknown }[] }) => app.calls.filter((call) => call.method === "ask.send").map((call) => call.params);

it("pk1_a_pick_block_draws_its_options_in_order_with_letters_and_captions", async () => {
  await mountPad(three());

  expect(options().map((each) => [each.querySelector(".pick-letter")?.textContent, each.querySelector(".pick-caption")?.textContent])).toEqual([["A", "Flow"], ["B", "Grid"], ["C", "Plain"]]);
  await waitFor(() => expect(options()[0]?.querySelector("svg")).not.toBeNull());
  expect(options()[1]?.querySelector("table.pick-table td")).not.toBeNull();
  expect(options()[2]?.querySelector("pre")).not.toBeNull();
  expect(document.querySelector("[role=tablist]")).toBeNull();
});

it("pk1_a_block_outside_2_to_6_options_shows_source_and_one_error", async () => {
  await mountPad(block("docs", option("Only", code)));

  expect(document.querySelectorAll(".visual-pick .visual-error")).toHaveLength(1);
  expect(document.querySelector(".pick-option")).toBeNull();
  expect(readPick("--- x\n")).toEqual({ error: expect.stringContaining("holds 1") });
  expect(readPick("--- a\nplain words\n--- b\n" + code)).toEqual({ error: expect.stringContaining("option A") });
  expect(readPick("--- \n" + code + "\n--- b\n" + code)).toEqual({ error: expect.stringContaining("option A has no caption") });
  expect(readPick("--- a\n|---|---|\n--- b\n" + code)).toEqual({ error: expect.stringContaining("option A") });
  expect(readPick(["a", "b", "c", "d", "e", "f", "g"].map((caption) => option(caption, code)).join(""))).toEqual({ error: expect.stringContaining("7") });
});

it("pk1_an_option_whose_renderer_fails_shows_its_source_and_one_alert", async () => {
  useRenderers({ ...bundledRenderers, mermaid: () => Promise.reject(new Error("chunk failed\nat load")) });
  await mountPad(three());

  await waitFor(() => expect(document.querySelectorAll(".visual-pick [role=alert]")).toHaveLength(1));
  expect(at(0).querySelector("[role=alert]")?.textContent).toBe(copy.notDrawn("chunk failed"));
  expect(at(0).querySelector("pre")).not.toBeNull();
});

it("pk1_agent_text_in_a_caption_runs_nothing", async () => {
  await mountPad(block("docs", option("<img src=x onerror=window.hit=1>", code), option("<script>window.hit=1</script>", code)));

  expect(document.querySelectorAll(".pick-caption")).toHaveLength(2);
  expect(document.querySelector(".visual-pick img, .visual-pick script")).toBeNull();
  expect("hit" in window).toBe(false);
});

it("pk1_selecting_writes_nothing_and_the_source_stays_byte_exact", async () => {
  const { writes, editor, source } = await mountPad(three());
  const before = editor.getText();

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  fireEvent.keyDown(at(1), { key: "Escape" });

  expect(writes).toEqual({ change: 0, text: 0 });
  expect(editor.getText()).toBe(before);
  expect(before).toBe(source);
});

it("pk2_a_click_selects_one_option_and_a_second_click_picks_it", async () => {
  await mountPad(three());
  fireEvent.click(at(2));

  expect(options().map((each) => each.getAttribute("aria-pressed"))).toEqual(["false", "false", "true"]);
  fireEvent.click(at(0));
  expect(options().map((each) => each.getAttribute("aria-pressed"))).toEqual(["true", "false", "false"]);
  expect(document.querySelector(".is-picked")).toBeNull();
  fireEvent.click(at(0));
  expect(options()[0]?.classList.contains("is-picked")).toBe(true);
});

it("pk2_enter_on_the_selected_option_picks_it", async () => {
  const user = userEvent.setup();

  await mountPad(three());
  at(1).focus();
  await user.keyboard("{Enter}");
  expect(options()[1]?.getAttribute("aria-pressed")).toBe("true");
  expect(document.querySelector(".is-picked")).toBeNull();
  await user.keyboard("{Enter}");
  expect(options()[1]?.classList.contains("is-picked")).toBe(true);
});

it("pk2_selecting_leaves_every_other_element_where_it_was", async () => {
  await mountPad(three());
  const row = at(0).parentElement ?? document.body;
  const before = [...row.children];
  const around = [...(row.closest(".visual-block")?.parentElement?.children ?? [])];

  fireEvent.click(at(2));

  expect([...row.children]).toEqual(before);
  expect([...(row.closest(".visual-block")?.parentElement?.children ?? [])]).toEqual(around);
});

it("pk2_esc_clears_the_selection", async () => {
  await mountPad(three());
  fireEvent.click(at(1));
  fireEvent.keyDown(at(1), { key: "Escape" });
  expect(options().every((each) => each.getAttribute("aria-pressed") === "false")).toBe(true);

  fireEvent.click(at(1));
  fireEvent.pointerDown(document.body);
  expect(options().every((each) => each.getAttribute("aria-pressed") === "false")).toBe(true);
});

it("pk2_the_options_are_buttons_with_a_pressed_state", async () => {
  await mountPad(three());
  const buttons = options();

  expect(buttons.every((each) => each.tagName === "BUTTON" && each.hasAttribute("aria-pressed"))).toBe(true);
  at(0).focus();
  fireEvent.keyDown(at(0), { key: "ArrowRight" });
  expect(document.activeElement).toBe(buttons[1]);
});

it("pk3_a_pick_opens_the_ask_bar_filled_with_the_agent_and_the_letter", async () => {
  await mountPad(three());
  fireEvent.click(at(2));
  fireEvent.click(at(2));

  await waitFor(() => expect(input()?.value).toBe("@docs picked C: "));
  expect(document.activeElement).toBe(input());
  expect(input()?.selectionStart).toBe("@docs picked C: ".length);
});

it("pk3_a_pick_sends_nothing_until_enter", async () => {
  const { app } = await mountPad(three());

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("@docs picked A: "));
  expect(sent(app)).toEqual([]);
});

it("pk3_enter_sends_one_ask_with_the_pick_and_the_words", async () => {
  const { app } = await mountPad(three());

  app.handlers["ask.send"] = () => ({ id: "a1", text: "", at: 0n, parts: [] });
  fireEvent.click(at(2));
  fireEvent.click(at(2));
  await waitFor(() => expect(input()?.value).toBe("@docs picked C: "));
  fireEvent.input(input() ?? document.body, { target: { value: "@docs picked C: shorter" } });
  press("Enter");

  await waitFor(() => expect(sent(app)).toHaveLength(1));
  expect(sent(app)[0]).toMatchObject({ text: "@docs picked C: shorter" });
});

it("pk3_a_block_with_no_agent_line_fills_the_letter_alone", async () => {
  await mountPad(three(null));
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("picked A: "));
});

it("pk3_a_deleted_fill_never_comes_back_when_the_bar_opens_again", async () => {
  const { connected, unmount } = await mountPad(three());

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  fireEvent.input(input() ?? document.body, { target: { value: "" } });
  press("Escape");
  unmount();
  cleanup();

  render(() => <ToastHost><ConnectedProjectContext value={connected}><AskBar /></ConnectedProjectContext></ToastHost>);
  await new Promise((done) => setTimeout(done, 100));
  expect(input()?.value ?? "").toBe("");
});

it("pk3_a_project_switch_neither_reopens_the_bar_nor_repeats_the_fill", async () => {
  const { connected, unmount } = await mountPad(three());

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  press("Escape");
  unmount();
  cleanup();

  for (let back = 0; back < 3; back++) {
    const view = render(() => <ToastHost><ConnectedProjectContext value={connected}><AskBar /></ConnectedProjectContext></ToastHost>);

    await new Promise((done) => setTimeout(done, 50));
    expect(input()).toBeNull();
    view.unmount();
  }

  render(() => <ToastHost><ConnectedProjectContext value={connected}><AskBar /></ConnectedProjectContext></ToastHost>);
  press("Slash", { metaKey: true });
  await waitFor(() => expect(input()).not.toBeNull());
  expect((input()?.value ?? "").split("picked B:").length - 1).toBeLessThanOrEqual(1);
});

it("pk3_a_second_pick_after_the_bar_remounts_replaces_the_first", async () => {
  const { connected, unmount } = await mountPad(three());

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  unmount();
  cleanup();

  render(() => <ToastHost><ConnectedProjectContext value={connected}>
    <PadRichEditor item="pad" label="Body" text={three()} readonly={false} autofocus={false} onChange={() => {}} onText={() => {}} onBlur={() => {}} onReady={() => {}} />
    <AskBar />
  </ConnectedProjectContext></ToastHost>);
  await waitFor(() => expect(options()).toHaveLength(3));
  fireEvent.click(at(0));
  fireEvent.click(at(0));

  await waitFor(() => expect(input()?.value).toBe("@docs picked A: "));
});

it("pk3_a_dismissed_pick_leaves_the_bar_empty_and_keeps_the_words", async () => {
  await mountPad(three());

  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  press("Escape");
  press("Slash", { metaKey: true });
  await waitFor(() => expect(input()).not.toBeNull());
  expect(input()?.value).toBe("");

  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("@docs picked A: "));
  fireEvent.input(input() ?? document.body, { target: { value: "@docs picked A: my words" } });
  press("Escape");
  press("Slash", { metaKey: true });
  await waitFor(() => expect(input()?.value).toBe("my words"));
});

it("pk3_a_sent_pick_leaves_the_bar_empty", async () => {
  const { app } = await mountPad(three());

  app.handlers["ask.send"] = () => ({ id: "a1", text: "", at: 0n, parts: [] });
  fireEvent.click(at(2));
  fireEvent.click(at(2));
  await waitFor(() => expect(input()?.value).toBe("@docs picked C: "));
  press("Enter");
  await waitFor(() => expect(sent(app)).toHaveLength(1));
  fireEvent.click(at(0));
  fireEvent.click(at(0));

  await waitFor(() => expect(input()?.value).toBe("@docs picked A: "));
});

it("pk3_the_fill_names_the_blocks_agent_whichever_agent_is_selected", async () => {
  const { connected } = await mountPad(three());

  connected.rail.select("ops");
  fireEvent.click(at(1));
  fireEvent.click(at(1));

  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
});

it("pk5_a_changed_block_shows_the_new_options_with_no_selection", async () => {
  const mounted = await mountPad(three());

  fireEvent.click(at(1));
  mounted.editor.setText(`before\n\n${block("docs", option("New A", code), option("New B", code))}\nafter\n`);
  await waitFor(() => expect(options().map((each) => each.querySelector(".pick-caption")?.textContent)).toEqual(["New A", "New B"]));
  expect(options().every((each) => each.getAttribute("aria-pressed") === "false")).toBe(true);
});

it("pk6_a_pick_block_raises_no_toast_alert_or_badge", async () => {
  await mountPad(three());
  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));

  expect(document.querySelector("[role=alert]:not([data-ui-sdk-announcer]), [data-toast], .toast, [data-unseen]")).toBeNull();
});

it("pk6_a_resting_pick_block_starts_no_timer", async () => {
  vi.useFakeTimers();

  try {
    await mountPad(three());
    const before = vi.getTimerCount();

    vi.advanceTimersByTime(60_000);
    expect(vi.getTimerCount()).toBeLessThanOrEqual(before);
    expect(options().every((each) => each.getAttribute("aria-pressed") === "false")).toBe(true);
  } finally {
    vi.useRealTimers();
  }
});

const drawing = (elements: number) => {
  const items = Array.from({ length: elements }, (_, at) => ({ type: "rectangle", id: `e${at}`, x: at, y: 0, width: 10, height: 10, label: { text: "x".repeat(300) } }));

  return `\`\`\`\`excalidraw\n${JSON.stringify({ type: "excalidraw", version: 2, elements: items })}\n\`\`\`\``;
};

const fakeCanvas = () => {
  useRenderers({
    ...bundledRenderers,
    canvas: async () => ({ Excalidraw: () => null, convertToExcalidrawElements: () => [], restoreElements: () => [], fromMermaid: async () => [], exportToSvg: async () => "<svg><text>drawn</text></svg>" }),
  });
};

it("pk8_two_drawing_options_draw_select_and_pick_whatever_their_size", async () => {
  fakeCanvas();
  const big = drawing(65);

  expect(big.length).toBeGreaterThan(22_000);
  await mountPad(block("Sketching Skill For Structure", option("With the move", big), option("Without the move", drawing(1))));
  expect(options().map((node) => node.textContent)).toEqual([expect.stringContaining("With the move"), expect.stringContaining("Without the move")]);
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("picked A: "));
});

it("pk8_a_pad_of_twelve_drawing_picks_draws_each_one", async () => {
  fakeCanvas();
  await mountPad(Array.from({ length: 12 }, () => block("docs", option("A1", drawing(3)), option("B1", drawing(5)))).join("\n"));
  await waitFor(() => expect(document.querySelectorAll(".visual-pick")).toHaveLength(12));
  expect(options()).toHaveLength(24);
});

const nested = [
  { ...workstream("root", { name: "Lead" }) },
  { ...agent("sk", "working", "busy", { parent: "root", name: "Sketching Skill For Structure" }) },
];

it("pk9_a_nested_door_is_named_by_its_rail_name", async () => {
  await mountPad(block("Sketching Skill For Structure", option("A1", code), option("B1", code)), nested);
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("@Sketching Skill For Structure picked A: "));
});

it("pk9_the_name_ignores_case_and_surrounding_spaces", async () => {
  await mountPad(block("  sketching skill for structure ", option("A1", code), option("B1", code)), nested);
  fireEvent.click(at(1));
  fireEvent.click(at(1));
  await waitFor(() => expect(input()?.value).toBe("@Sketching Skill For Structure picked B: "));
});

it("pk9_an_unknown_or_ambiguous_name_still_opens_the_bar_with_the_letter_alone", async () => {
  await mountPad(block("nobody", option("A1", code), option("B1", code)), nested);
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("picked A: "));
  expect(document.activeElement).toBe(input());
  cleanup();
  await mountPad(block("twin", option("A1", code), option("B1", code)), [workstream("t1", { name: "twin" }), agent("t2", "working", "busy", { parent: "t1", name: "Twin" })]);
  fireEvent.click(at(0));
  fireEvent.click(at(0));
  await waitFor(() => expect(input()?.value).toBe("picked A: "));
});
