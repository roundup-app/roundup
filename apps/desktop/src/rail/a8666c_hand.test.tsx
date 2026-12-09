import { cleanup, fireEvent, screen, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { CardAsk } from "@contracts/agent/CardAsk";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const ask = (text: string, state: CardAsk["state"] = "open"): CardAsk => ({ ask: text, state });

const hand = (name: string) => rowOf(name).querySelector<HTMLElement>(".asks-hand");

const count = (name: string) => hand(name)?.dataset.count;

it("a8666c_a_row_counts_its_own_and_every_agent_under_it", async () => {
  await mountRail([
    agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two")] }),
    agent("b", "idle", "ready", { parent: "a", card_asks: [ask("three")] }),
    agent("c", "idle", "ready", { parent: "b", card_asks: [ask("four")] }),
  ]);

  expect(count("a")).toBe("4");
  expect(count("b")).toBe("2");
  expect(count("c")).toBe("1");
});

it("a8666c_a_collapsed_row_keeps_its_count", async () => {
  await mountRail([
    agent("a", "idle", "ready", { mode_prompt: "go" }),
    agent("b", "idle", "ready", { parent: "a", card_asks: [ask("x"), ask("y")] }),
  ]);
  const before = count("a");

  await fireEvent.click(within(rowOf("a")).getByRole("button", { name: "Collapse" }));
  await settled();

  expect(before).toBe("2");
  expect(count("a")).toBe("2");
});

it("a8666c_zero_open_asks_show_no_hand", async () => {
  await mountRail([agent("a", "idle", "ready"), agent("b", "idle", "ready", { card_asks: [] })]);

  expect(hand("a")).toBeNull();
  expect(hand("b")).toBeNull();
});

it("a8666c_done_asks_are_not_counted", async () => {
  await mountRail([agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two", "done"), ask("three", "done")] })]);

  expect(count("a")).toBe("1");
});

it("a8666c_the_hand_is_a_button_named_by_its_count", async () => {
  await mountRail([agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two"), ask("three")] })]);

  expect(within(rowOf("a")).getByRole("button", { name: "3 open asks" })).toBe(hand("a"));
});

it("a8666c_a_needs_you_label_and_the_count_stay_apart", async () => {
  await mountRail([agent("a", "needs-you", "asks: which one?", { card_asks: [ask("one")] })]);

  expect(rowOf("a").getAttribute("aria-label")).toContain("asks: which one?");
  expect(hand("a")?.getAttribute("aria-label")).toBe("1 open ask");
});

it("a8666c_the_hand_raises_no_toast_alert_or_badge", async () => {
  const { app } = await mountRail([agent("a", "idle", "ready", { card_asks: [ask("one"), ask("two")] })]);

  expect(screen.queryAllByRole("alert").map(each => each.textContent).join("")).toBe("");
  expect(rowOf("a").querySelector(".alert-level, .unread-dot")).toBeNull();
  expect(app.calls.filter(call => /badge/i.test(call.method))).toEqual([]);
});
