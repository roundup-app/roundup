import { cleanup, fireEvent, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent } from "../../testing/nodes";
import { mountRail, railCallsTo, rowOf } from "../railFixture";

afterEach(cleanup);

const worktree = { path: "/p/probe", branch: "probe", adopted: false, base: "main" };

const mountProbe = async (state: { dirty: boolean; ahead: number }) => {
  const mounted = await mountRail([agent("probe", "working", "busy", { worktree })], []);
  mounted.app.handlers["agent.worktreeState"] = () => ({ ...state, behind: 0 });
  mounted.app.handlers["agent.changedFiles"] = () => ({ files: [{ path: "notes.txt", status: "untracked", line: 1, counts: null, blob: null }] });
  mounted.app.handlers["rail.remove"] = () => null;
  fireEvent.contextMenu(rowOf("probe"));
  await mounted.app.pickMenu("Remove");

  return mounted.app;
};

it.each([
  ["this", "keep"],
  ["all", "discard"],
] as const)("g5 removing a running Agent with unlanded work offers keep or discard: %s", async (answer, fate) => {
  const app = await mountProbe({ dirty: true, ahead: 2 });
  await waitFor(() => expect(app.removalQuestions).toHaveLength(1));
  expect(app.removalQuestions[0]).toMatchObject({ thisLabel: "Keep branch", allLabel: "Discard work", message: "Changed: notes.txt\nUnlanded: 2 ahead" });
  expect(railCallsTo(app, "rail.remove")).toEqual([]);

  app.answerRemoval?.(answer);

  await waitFor(() => expect(railCallsTo(app, "rail.remove")).toEqual([{ id: "probe", worktree: fate }]));
});

it("g5 an Agent whose Worktree holds nothing removes with the plain question", async () => {
  const app = await mountProbe({ dirty: false, ahead: 0 });
  await waitFor(() => expect(app.questions).toHaveLength(1));
  expect(app.removalQuestions).toEqual([]);

  app.answerQuestion?.(true);

  await waitFor(() => expect(railCallsTo(app, "rail.remove")).toEqual([{ id: "probe" }]));
});
