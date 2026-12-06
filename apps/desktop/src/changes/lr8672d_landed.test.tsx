import { cleanup, fireEvent, screen, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import type { OwnedChanges } from "@contracts/agent/OwnedChanges";
import { agent } from "../testing/nodes";
import { mountRail, rowOf } from "../rail/railFixture";
import { copy } from "./copy";
import { treeRow } from "./noteHarness";

afterEach(cleanup);

const file = (path: string, landed?: true) => {
  const entry: ChangedFile = { path, status: "modified", line: 1, counts: null, blob: null };

  if (landed) entry.landed = true;

  return entry;
};

const owned = (...files: ChangedFile[]): OwnedChanges => ({ groups: [{ repo: "/p", checkout: "/p", branch: "main", base: "main", files }] });

const mountWith = (changes: OwnedChanges) =>
  mountRail([agent("a", "idle", "ready")], [], () => null, () => false, { pane: true }, [], { name: "p", path: "/p" }, app => { app.handlers["agent.ownedChanges"] = () => changes; });

it("lr8672d_changes_marks_a_landed_file_already_on_main", async () => {
  await mountWith(owned(file("landed.ts", true), file("mine.ts")));

  fireEvent.click(await within(rowOf("a")).findByRole("button", { name: "1 changed file" }));
  await screen.findByRole("region", { name: "Changes" });
  expect(within(await treeRow("landed.ts")).getByText(copy.alreadyOnMain)).toBeTruthy();
  expect(within(await treeRow("mine.ts")).queryByText(copy.alreadyOnMain)).toBeNull();
});
