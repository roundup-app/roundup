import { cleanup, fireEvent, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { CardAsk } from "@contracts/agent/CardAsk";
import type { RailNode } from "@contracts/agent/RailNode";
import { agent, event } from "../testing/nodes";
import { mountRail, rowOf, settled } from "../rail/railFixture";

afterEach(cleanup);

const ask = (text: string, over: Partial<CardAsk> = {}): CardAsk => ({ ask: text, state: "open", ...over });

const must = <Value,>(value: Value | null | undefined): Value => {
  if (value === null || value === undefined) throw new Error("missing element");

  return value;
};

const hand = (name: string) => must(rowOf(name).querySelector<HTMLElement>(".asks-hand"));

const drawer = () => document.querySelector<HTMLElement>('.drawer[data-open="true"]');

const titled = () => must(drawer()).querySelector<HTMLElement>(".asks-drawer")?.dataset.row;

const row = () => must(document.querySelector<HTMLElement>(".asks-row"));

const doneLine = () => must(document.querySelector<HTMLElement>(".asks-done"));

const proofRows = () => document.querySelectorAll(".asks-done-list .asks-row").length;

const mount = (tree: RailNode[]) => mountRail(tree, [], () => null, () => true, { drawer: true });

const open = async (name: string) => { await fireEvent.click(hand(name)); await settled(); };

const asked = () => [...document.querySelectorAll(".asks-words")].map(each => each.textContent);

it("a8666d_a_click_opens_the_drawer_titled_with_the_row", async () => {
  await mount([agent("a", "idle", "ready", { card_asks: [ask("one")] })]);
  await open("a");

  expect(titled()).toBe("a");
  expect(within(must(drawer())).getAllByRole("heading")).toHaveLength(1);
  expect(within(must(drawer())).getAllByRole("columnheader")).toHaveLength(2);
});

it("a8666d_a_second_click_close_and_esc_close_it", async () => {
  await mount([agent("a", "idle", "ready", { card_asks: [ask("one")] }), agent("b", "idle", "ready", { card_asks: [ask("two")] })]);
  await open("a");
  await open("a");
  expect(drawer()).toBeNull();

  await open("a");
  await fireEvent.click(within(must(drawer())).getByRole("button", { name: "Close" }));
  await settled();
  expect(drawer()).toBeNull();

  await open("a");
  await fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
  await settled();
  expect(drawer()).toBeNull();

  await open("a");
  await open("b");
  expect(titled()).toBe("b");
  expect(asked()).toEqual(["two"]);
});

it("a8666d_open_asks_list_in_rail_order_then_sent_order", async () => {
  await mount([
    agent("a", "idle", "ready", { order: 0, card_asks: [ask("a1"), ask("a2")] }),
    agent("c", "idle", "ready", { parent: "a", order: 1, card_asks: [ask("c1")] }),
    agent("b", "idle", "ready", { parent: "a", order: 0, card_asks: [ask("b1"), ask("b2")] }),
  ]);
  await open("a");

  expect(asked()).toEqual(["a1", "a2", "b1", "b2", "c1"]);
});

it("a8666d_an_agent_row_shows_only_for_more_than_one_agent", async () => {
  await mount([
    agent("a", "idle", "ready", { card_asks: [ask("a1")] }),
    agent("b", "idle", "ready", { parent: "a", card_asks: [ask("b1")] }),
    agent("c", "idle", "ready", { card_asks: [ask("c1")] }),
  ]);
  await open("a");
  expect([...document.querySelectorAll(".asks-agent")].map(each => each.textContent)).toEqual(["a", "b"]);
  await open("a");

  await open("c");
  expect(document.querySelectorAll(".asks-agent")).toHaveLength(0);
});

it("a8666d_done_asks_fold_into_one_line_and_list_their_proof_on_click", async () => {
  await mount([agent("a", "idle", "ready", { card_asks: [ask("open one"), ask("shipped", { state: "done", proof: "merged in a1b2c3" })] })]);
  await open("a");

  expect(asked()).toEqual(["open one"]);
  expect(proofRows()).toBe(0);
  expect(doneLine().dataset.count).toBe("1");

  await fireEvent.click(doneLine());
  expect(proofRows()).toBe(1);

  await fireEvent.click(doneLine());
  expect(proofRows()).toBe(0);
});

it("a8666d_a_click_on_a_row_shows_the_words_whole", async () => {
  await mount([agent("a", "idle", "ready", { card_asks: [ask("a long wish")] })]);
  await open("a");

  expect(row().dataset.whole).toBe("false");
  await fireEvent.click(row());
  expect(row().dataset.whole).toBe("true");
  await fireEvent.click(row());
  expect(row().dataset.whole).toBe("false");
});

it("a8666d_a_target_in_where_calls_open_target_once_and_does_not_expand", async () => {
  const { app } = await mount([agent("a", "idle", "ready", { card_asks: [ask("wish", { where: "see https://example.com/x for it" })] })]);
  await open("a");

  await fireEvent.click(must(document.querySelector(".asks-where a")));

  expect(app.openedTargets).toEqual([{ kind: "url", url: "https://example.com/x" }]);
  expect(row().dataset.whole).toBe("false");
});

it("a8666d_the_list_follows_a_change_while_open", async () => {
  let tree: RailNode[] = [agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two")] })];
  const { app } = await mountRail(tree, [], () => null, () => true, { drawer: true }, [], undefined, fake => { fake.handlers["rail.tree"] = () => tree; });
  await open("a");
  expect(asked()).toEqual(["one", "two"]);

  tree = [agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two", { state: "done", proof: "p" })] })];
  app.emit(event({ name: "rail.changed" }));

  await waitFor(() => expect(asked()).toEqual(["one"]));
  expect(doneLine().dataset.count).toBe("1");
});

it("a8666d_the_drawer_sends_nothing_and_selects_nothing", async () => {
  const { app, rail } = await mount([agent("a", "idle", "ready", { card_asks: [ask("one")] })]);
  const before = app.calls.length;
  await open("a");
  await fireEvent.click(row());
  await fireEvent.click(must(document.querySelector("th")));

  expect(rail.selected()).toBeNull();
  expect(app.calls.slice(before).filter(call => !/^(rail|provenance|worktree|terminal|machine|pad)\./.test(call.method))).toEqual([]);
});
