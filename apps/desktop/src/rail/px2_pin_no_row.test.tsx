import { cleanup, fireEvent, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { copy } from "./copy";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

it("px2_a_panel_with_no_row_shows_the_name_and_the_count_line", async () => {
  await mountRail([agent("a", "idle", "ready", { name: "planner", pin: { facts: ["a", "b"] }, pin_checks: [{ fact: 1, kind: "held" }] })], [], () => null, () => false, { drawer: true });
  await fireEvent.click(within(rowOf("planner")).getByRole("button", { name: /Pinned/ }));
  await settled();

  const panel = document.querySelector<HTMLElement>(".pin-panel");

  expect(panel?.querySelector("table")).toBeNull();
  expect([...panel?.children ?? []].map(child => child.tagName)).toEqual(["H2", "P"]);
  expect(panel?.textContent).toBe(`planner${copy.pinCounts(1, 1)}`);
});
