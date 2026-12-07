import { cleanup, fireEvent } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const pinned = { pin: { facts: ["one", "two"] }, pin_checks: [{ fact: 1, kind: "drifted", note: "built it" }, { fact: 2, kind: "clashed", note: "no" }, { fact: 3, kind: "held" }] };

const mount = () => mountRail([agent("a", "idle", "ready", { ...pinned, can_continue_here: false }), agent("b", "idle", "ready")], [], () => null, () => false, { drawer: true });

it("a9141a_a_pinned_row_has_no_pin_control", async () => {
  await mount();

  const buttons = (id: string) => [...rowOf(id).querySelectorAll("button")].map(button => button.getAttribute("aria-label") ?? "");

  expect(buttons("a").filter(label => /pin/i.test(label))).toEqual([]);
  expect(buttons("a")).toEqual(buttons("b"));
});

it("a9141a_the_drawer_offers_no_pin_surface", async () => {
  await mount();

  for (const button of rowOf("a").querySelectorAll("button")) {
    await fireEvent.click(button);
    await settled();
    expect(document.querySelector(".pin-panel")).toBeNull();
  }
});
