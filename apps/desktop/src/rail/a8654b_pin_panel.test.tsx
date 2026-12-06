import { cleanup, fireEvent, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { PinCheck } from "@contracts/agent/PinCheck";
import { agent } from "../testing/nodes";
import { cutSaid, parseFact, pinReading } from "./pinFacts";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const facts = [
  "no sidebar “keep the step column to fifty-four characters wide please” Passed over: a drawer",
  "plain pick with no quote",
  "“short words” the tabs stay",
  "held pick",
  "clash pick “a b”",
];

const checks: PinCheck[] = [
  { fact: 1, kind: "drifted", note: "built a drawer" },
  { fact: 2, kind: "held" },
  { fact: 3, kind: "held", note: "used tabs", fixed: true },
  { fact: 4, kind: "held" },
  { fact: 5, kind: "clashed", note: "test says no" },
];

const drawerOf = () => {
  const found = document.querySelector<HTMLElement>(".drawer");

  if (!found) throw new Error("no Drawer mounted");

  return found;
};

const open = async (pinChecks: PinCheck[] | undefined = checks) => {
  await mountRail([agent("a", "idle", "ready", { name: "planner", pin: { facts }, pin_checks: pinChecks })], [], () => null, () => false, { drawer: true });
  await fireEvent.click(within(rowOf("planner")).getByRole("button", { name: /Pinned/ }));
  await settled();

  return drawerOf();
};

const cells = (drawer: HTMLElement) => [...drawer.querySelectorAll("tbody tr.pin-row")].map(row => [...row.querySelectorAll("td")].map(cell => cell.textContent));

it("a8654b_only_facts_that_did_not_hold_get_a_row_in_pin_order", async () => {
  const drawer = await open();
  expect(cells(drawer).map(row => row[1])).toEqual(["no sidebar", "the tabs stay", "clash pick"]);
});

it("a8654b_said_is_cut_to_six_words_and_empty_without_a_quote", () => {
  expect(cutSaid("one two three four five six seven")).toBe("one two three four five six…");
  expect(cutSaid("one two three four five six")).toBe("one two three four five six");
  expect(parseFact("no quote here").said).toBe("");
  expect(parseFact("a “b c” d").said).toBe("b c");
});

it("a8654b_picked_leaves_out_the_quote_and_the_passed_over_part", () => {
  expect(parseFact(facts[0] ?? "")).toEqual({ said: "keep the step column to fifty-four characters wide please", passedOver: "a drawer", picked: "no sidebar" });
  expect(parseFact("neither  part").picked).toBe("neither  part");
});

it("a8654b_the_mark_is_bang_for_drifted_and_question_for_clashed_and_fixed_ends_the_words", async () => {
  const drawer = await open();
  expect(cells(drawer).map(row => row[2])).toEqual(["! built a drawer", "! used tabs fixed", "? test says no"]);
});

it("a8654b_the_panel_shows_no_date_time_or_subtitle", async () => {
  const drawer = await open();
  const section = drawer.querySelector<HTMLElement>(".pin-panel");

  if (!section) throw new Error("no pin panel");

  expect(within(section).getAllByRole("columnheader").map(head => head.textContent)).toEqual(["Said", "Picked", "Came back"]);
  expect(section.firstElementChild?.tagName).toBe("H2");
  expect([...section.children].slice(0, 2).map(child => child.tagName)).toEqual(["H2", "TABLE"]);
  expect(section.textContent).not.toMatch(/\d{1,2}:\d{2}|20\d\d/u);
});

it("a8654b_a_panel_with_no_failed_fact_shows_only_the_held_line", async () => {
  const drawer = await open([{ fact: 1, kind: "held" }, { fact: 2, kind: "held" }]);
  expect(drawer.querySelector("table")).toBeNull();
  expect(drawer.querySelectorAll(".pin-rest")).toHaveLength(1);
  expect(pinReading({ facts: ["x"] }, undefined)).toEqual({ rows: [], rest: [], waiting: ["x"] });
});
