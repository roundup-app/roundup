import { cleanup, fireEvent, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent, workstream } from "../../testing/nodes";
import { mountRail, railCallsTo, rowOf } from "../railFixture";
import { questionProbe } from "../../testing/menuProbe";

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

const unlandedState = (mounted: Awaited<ReturnType<typeof mountRail>>) => {
  mounted.app.handlers["agent.worktreeState"] = () => ({ dirty: true, ahead: 1, behind: 0 });
  mounted.app.handlers["agent.changedFiles"] = () => ({ files: [{ path: "notes.txt", status: "untracked", line: 1, counts: null, blob: null }] });
  mounted.app.handlers["rail.remove"] = () => null;
  mounted.app.handlers["rail.removeSelection"] = () => ({ removed: [], kept: [] });
};

it.each([
  ["this", { id: "door", worktree: "keep" }],
  ["all", { id: "door", scope: "all" }],
] as const)("g5 removing a Workstream whose Door holds unlanded work asks once: %s", async (answer, call) => {
  const mounted = await mountRail([workstream("door", { worktree })], []);
  unlandedState(mounted);
  fireEvent.contextMenu(rowOf("door"));
  await mounted.app.pickMenu("Remove");
  await waitFor(() => expect(mounted.app.removalQuestions).toHaveLength(1));
  expect(mounted.app.removalQuestions[0]).toMatchObject({ thisLabel: "Remove this", allLabel: "Remove all" });
  expect(mounted.app.removalQuestions[0]?.message).toContain("Unlanded: 1 ahead");

  mounted.app.answerRemoval?.(answer);

  await waitFor(() => expect(railCallsTo(mounted.app, "rail.remove")).toEqual([call]));
});

it.each([
  ["this", "keep"],
  ["all", "discard"],
] as const)("g5 removing selected rows with unlanded work asks once for the selection: %s", async (answer, fate) => {
  const mounted = await mountRail([agent("a", "done", "", { terminal_id: null, order: 0, worktree }), agent("b", "done", "", { terminal_id: null, order: 1 })], []);
  unlandedState(mounted);

  for (const id of ["a", "b"]) {
    rowOf(id).focus();
    fireEvent.click(rowOf(id), { metaKey: true });
  }

  await waitFor(() => expect(document.querySelectorAll(".rail-row[data-selected]")).toHaveLength(2));
  fireEvent.contextMenu(rowOf("a"));
  await mounted.app.pickMenu("Remove all");
  await waitFor(() => expect(mounted.app.removalQuestions).toHaveLength(1));
  expect(mounted.app.removalQuestions[0]).toMatchObject({ thisLabel: "Keep branch", allLabel: "Discard work" });
  expect(railCallsTo(mounted.app, "rail.removeSelection")).toEqual([]);

  questionProbe.answer?.(answer);

  await waitFor(() => expect(railCallsTo(mounted.app, "rail.removeSelection")).toEqual([{ ids: ["a", "b"], worktree: fate }]));
});
