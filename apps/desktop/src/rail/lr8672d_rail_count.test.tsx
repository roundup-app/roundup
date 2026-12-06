import { cleanup, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const file = (path: string, landed?: true) => {
  const entry: ChangedFile = { path, status: "modified", line: 1, counts: null, blob: null };

  if (landed) entry.landed = true;

  return entry;
};

const mountWith = (files: ChangedFile[]) =>
  mountRail([agent("a", "idle", "ready")], [], () => null, () => false, { pane: true }, [], { name: "p", path: "/p" }, app => { app.handlers["agent.ownedChanges"] = () => ({ groups: [{ repo: "/p", checkout: "/p", branch: "main", base: "main", files }] }); });

it("lr8672d_rail_count_leaves_landed_files_out", async () => {
  await mountWith([file("landed.ts", true), file("mine.ts"), file("other.ts")]);
  await within(rowOf("a")).findByRole("button", { name: "2 changed files" });
});

it("lr8672d_rail_count_is_zero_when_every_change_has_landed", async () => {
  const { app } = await mountWith([file("landed.ts", true)]);

  await settled();
  expect(app.calls.some(call => call.method === "agent.ownedChanges")).toBe(true);
  expect(within(rowOf("a")).queryByRole("button", { name: /changed file/ })).toBeNull();
});
