import { cleanup, fireEvent, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { PinCheck } from "@contracts/agent/PinCheck";
import { copy } from "./copy";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const facts = ["no sidebar “keep the step column to fifty-four characters wide” Passed over: a drawer", "tabs stay", "plain held pick"];

const checks: PinCheck[] = [
  { fact: 1, kind: "drifted", note: "built a drawer and then some" },
  { fact: 2, kind: "held", note: "was off", fixed: true },
  { fact: 3, kind: "held" },
];

const mount = () => mountRail([agent("a", "idle", "ready", { name: "planner", pin: { facts }, pin_checks: checks })], [], () => null, () => false, { drawer: true });

const openPanel = async () => {
  await fireEvent.click(within(rowOf("planner")).getByRole("button", { name: /Pinned/ }));
  await settled();
};

const must = <T extends Element>(found: T | null): T => {
  if (!found) throw new Error("not on screen");

  return found;
};

const moreWords = () => [...document.querySelectorAll(".pin-more")].map(more => more.textContent);

const rowButtons = () => [...document.querySelectorAll<HTMLElement>(".pin-row-button")];

it("a8654c_a_row_expands_to_the_full_words_and_what_it_passed_over", async () => {
  await mount();
  await openPanel();

  const [first, second] = rowButtons();

  await fireEvent.click(must(first ?? null));
  await settled();
  expect(first?.getAttribute("aria-expanded")).toBe("true");
  expect(moreWords()).toEqual(["keep the step column to fifty-four characters widePassed over: a drawer! built a drawer and then some"]);
  await fireEvent.click(must(first ?? null));
  await settled();
  expect(moreWords()).toEqual([]);
  await fireEvent.click(must(second ?? null));
  await settled();
  expect(moreWords()).toEqual(["! was off fixed"]);
});

it("a8654c_a_reopened_panel_is_folded", async () => {
  await mount();
  await openPanel();
  await fireEvent.click(must(rowButtons()[0] ?? null));
  await settled();
  await fireEvent.click(within(must(document.querySelector<HTMLElement>(".drawer"))).getByRole("button", { name: "Close" }));
  await settled();
  await openPanel();
  expect(moreWords()).toEqual([]);
});

it("a8654c_a_fixed_drift_is_a_row_and_not_held", async () => {
  await mount();
  await openPanel();
  expect(document.querySelectorAll(".pin-row")).toHaveLength(2);
  expect(document.querySelector(".pin-counts")?.textContent).toBe(copy.pinCounts(0, 1));
});
