import { createRoot, flush } from "solid-js";
import { afterEach, expect, it, vi } from "vitest";
import type { WorktreeState } from "@contracts/agent/WorktreeState";
import { createFakeApp } from "../testing/fakeApp";
import { agent } from "../testing/nodes";
import { connectProject } from "./connectedProject";

const disposals: (() => void)[] = [];

afterEach(() => { disposals.splice(0).forEach((dispose) => dispose()); vi.useRealTimers(); });

const worktree = { path: "/p/a", branch: "topic", base: "base", adopted: false };

const facts: WorktreeState = { ahead: 7, behind: 2, dirty: true };

it("oc8788b_the_app_drops_its_worktree_state_poll", async () => {
  vi.useFakeTimers();
  const app = createFakeApp();
  app.handlers["rail.tree"] = () => [agent("a", "working", "busy", { worktree: { ...worktree } })];
  app.handlers["agent.worktreeState"] = () => facts;
  const connected = await connectProject(app, { path: "/p", name: "p" }, () => false, () => 0);
  createRoot((dispose) => { disposals.push(dispose); connected.worktrees.watch(() => true); });
  flush();
  await vi.advanceTimersByTimeAsync(0);
  expect(connected.worktrees.read("a")).toEqual({ failure: null, state: facts });
  await vi.advanceTimersByTimeAsync(60_000);
  expect(app.calls.filter((call) => call.method === "agent.worktreeState")).toHaveLength(1);
  const next = { ...facts, ahead: 9 };
  app.emit({ actor: { kind: "ext", id: "rupd", parent: null }, name: "agent.worktreeState", data: { id: "a", state: next } });
  await vi.advanceTimersByTimeAsync(0);
  expect(connected.worktrees.read("a")).toEqual({ failure: null, state: next });
  expect(app.calls.filter((call) => call.method === "agent.worktreeState")).toHaveLength(1);
  vi.useRealTimers();
});
