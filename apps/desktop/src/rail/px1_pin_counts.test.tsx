import { cleanup, fireEvent, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { PinCheck } from "@contracts/agent/PinCheck";
import { copy } from "./copy";
import { agent } from "../testing/nodes";
import { pinReading } from "./pinFacts";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const open = async (facts: string[], checks?: PinCheck[]) => {
  await mountRail([agent("a", "idle", "ready", { name: "planner", pin: { facts }, ...checks && { pin_checks: checks } })], [], () => null, () => false, { drawer: true });
  await fireEvent.click(within(rowOf("planner")).getByRole("button", { name: /Pinned/ }));
  await settled();

  return document.querySelector<HTMLElement>(".pin-panel");
};

const line = async (facts: string[], checks?: PinCheck[]) => {
  const text = (await open(facts, checks))?.querySelector(".pin-counts")?.textContent ?? null;

  cleanup();

  return text;
};

it("px1_one_text_line_counts_the_not_checked_and_the_held_facts", async () => {
  expect(await line(["a", "b", "c", "d"], [{ fact: 1, kind: "drifted", note: "x" }, { fact: 2, kind: "held" }])).toBe(copy.pinCounts(2, 1));
  expect(await line(["a"])).toBe(copy.pinCounts(1, 0));
  expect(await line(["a"], [{ fact: 1, kind: "held" }])).toBe(copy.pinCounts(0, 1));
  expect(await line(["a"], [{ fact: 1, kind: "drifted", note: "x" }])).toBeNull();
});

it("px1_the_line_is_not_a_button_and_lists_no_fact", async () => {
  const panel = await open(["fact one", "fact two"], [{ fact: 1, kind: "held" }]);
  const counts = panel?.querySelector<HTMLElement>(".pin-counts");

  if (!counts) throw new Error("no count line");

  const before = panel?.innerHTML;

  expect(counts.querySelector("button, [aria-expanded]")).toBeNull();
  await fireEvent.click(counts);
  await settled();
  expect(panel?.innerHTML).toBe(before);
  expect(panel?.querySelectorAll("[aria-expanded]")).toHaveLength(0);
});

it("px1_every_fact_is_in_one_of_a_row_the_not_checked_count_or_the_held_count", () => {
  const facts = ["a", "b", "c", "d", "e"];
  const read = pinReading({ facts }, [{ fact: 1, kind: "drifted", note: "x" }, { fact: 2, kind: "held", note: "y", fixed: true }, { fact: 3, kind: "held" }]);

  expect([read.rows.length, read.kept, read.unchecked]).toEqual([2, 1, 2]);
});
