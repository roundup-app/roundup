import { cleanup, fireEvent, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { PinCheck } from "@contracts/agent/PinCheck";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const facts = Array.from({ length: 15 }, (_, index) => `pick ${index + 1}`);

const mount = (checks?: PinCheck[]) => mountRail([agent("a", "idle", "ready", { name: "planner", pin: { facts }, ...checks && { pin_checks: checks } })], [], () => null, () => false, { drawer: true });

const mark = () => within(rowOf("planner")).getByRole("button", { name: /Pinned/ });

const openPanel = async () => {
  await fireEvent.click(mark());
  await settled();
};

const heldChecks = (from: number): PinCheck[] => facts.slice(from).map((_, index) => ({ fact: from + index + 1, kind: "held" }));

const lines = () => [...document.querySelectorAll(".pin-panel .disclosure-trigger")].map(line => line.textContent?.trim());

const tableRows = () => document.querySelectorAll(".pin-panel tbody .pin-row");

it("a8829a_a_pin_with_no_checks_shows_a_bare_mark_and_one_waiting_line", async () => {
  await mount();
  expect(mark().getAttribute("aria-label")).toBe("Pinned");
  await openPanel();
  expect(tableRows()).toHaveLength(0);
  expect(lines()).toEqual(["15 waiting for its report"]);
});

it("a8829a_the_mark_counts_the_facts_in_the_table_and_the_lines_count_the_rest", async () => {
  await mount([{ fact: 1, kind: "drifted", note: "a" }, { fact: 2, kind: "clashed", note: "b" }, ...heldChecks(2)]);
  expect(mark().getAttribute("aria-label")).toBe("Pinned: 2 facts");
  await openPanel();
  expect(tableRows()).toHaveLength(2);
  expect(lines()).toEqual(["13 held"]);
  cleanup();
  await mount([{ fact: 1, kind: "held", note: "was off", fixed: true }, ...heldChecks(1)]);
  cleanup();
  await mount(heldChecks(0));
  expect(mark().getAttribute("aria-label")).toBe("Pinned");
  await openPanel();
  expect(lines()).toEqual(["15 held"]);
});

it("a8829a_the_waiting_line_lists_the_picks_and_folds_again", async () => {
  await mount([{ fact: 1, kind: "drifted", note: "a" }]);
  await openPanel();
  expect(lines()).toEqual(["14 waiting for its report"]);

  const line = () => {
    const found = document.querySelector<HTMLElement>(".pin-waiting button");

    if (!found) throw new Error("no waiting line");

    return found;
  };

  expect(line().getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(line());
  await settled();
  expect(line().getAttribute("aria-expanded")).toBe("true");
  expect(document.querySelectorAll(".pin-waiting .pin-held")).toHaveLength(14);
  await fireEvent.click(line());
  await settled();
  expect(document.querySelectorAll(".pin-waiting .pin-held")).toHaveLength(0);
});
