import { cleanup } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent, door } from "../testing/nodes";
import { mountRail, rowGlyph } from "./railFixture";

afterEach(cleanup);

it("r8883b_the_rail_row_shows_an_undelivered_order", async () => {
  await mountRail([
    door("w", "idle", "ready", { name: "payments", workstream_state: "idle" }),
    agent("a", "idle", "ready", { parent: "w", name: "helper", undelivered: "terminal write failed" }),
    agent("b", "idle", "ready", { parent: "w", name: "fine" }),
  ]);

  expect(rowGlyph("helper").getAttribute("aria-label")).toContain("order not delivered: terminal write failed");
  expect(rowGlyph("fine").getAttribute("aria-label")).not.toContain("order not delivered");
});
