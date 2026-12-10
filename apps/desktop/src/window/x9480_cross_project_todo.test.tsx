import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, expect, it, vi } from "vitest";
import { saveAppSettings } from "../settings/preferences";
import { App } from "../App";
import { createProjectDrafts } from "../state/connectedProject";
import { todoRow } from "../testing/rowPatchRig";
import { createFakeApp } from "../testing/fakeApp";
import type { ProjectCalls } from "../app/seam";
import { RpcError } from "../app/seam";

const SOURCE = { name: "Source", path: "/repos/source" };

const TARGET = "/repos/target";

const CREATES = new Set(["agent.spawn", "agent.createMode", "rail.createWorkstream", "rail.startDoor", "agent.restartMode"]);

const AGENT = { id: "1", name: "builder" };

afterEach(async () => { cleanup(); vi.restoreAllMocks(); await saveAppSettings({ permissionMode: "" }); localStorage.clear(); });

const mounted = async () => {
  const app = createFakeApp();
  app.opened.project = SOURCE;
  app.add(TARGET);
  let answer: Parameters<NonNullable<ProjectCalls["serveActions"]>>[0] | undefined;
  app.serveActions = async handler => { answer = handler; };

  render(() => <App drafts={createProjectDrafts()} app={app} reducedMotion={() => true} clock={() => 0} />);
  await screen.findByRole("tab", { name: SOURCE.name });
  await vi.waitFor(() => expect(answer).toBeDefined());

  if (!answer) throw new Error("the App registered no answerer");

  return { target: app.of(TARGET), answer };
};

it.each([
  ["todo.update", { method: "project.todoUpdate", params: { id: 106, title: "New", body: null } }, { id: 106, title: "New", body: null }],
  ["todo.assign", { method: "project.todoAssign", params: { id: 107, owner: { kind: "ext", id: "ext:hum", parent: null } } }, { id: 107, owner: { kind: "ext", id: "ext:hum", parent: null } }],
] as const)("x9480a_a_cross_project_todo_call_adds_no_row_or_worktree (%s)", async (method, request, called) => {
  const { target, answer } = await mounted();
  target.handlers[method] = () => todoRow(called.id);

  // SAFETY: each table row is one request variant with the params its method takes.
  const result = await answer({ id: 5, ...request, params: { ...request.params, path: TARGET, source: SOURCE.path, agent: AGENT } } as never);

  expect(result).toMatchObject({ result: { id: called.id } });
  expect(target.calls.filter(call => /^todo\.(update|assign)$/.test(call.method)).map(call => [call.method, call.params])).toEqual([[method, called]]);
  expect(target.calls.filter(call => CREATES.has(call.method))).toEqual([]);
});

it("x9480b_a_todo_assigned_to_an_extension_creates_no_agent", async () => {
  const { target, answer } = await mounted();
  target.handlers["todo.assign"] = ({ owner }) => {
    if (owner === "hum") throw new RpcError(-32602, "owner `hum` is not an Actor: did you mean `ext:hum`?");

    return todoRow(107);
  };

  const refused = await answer({ id: 6, method: "project.todoAssign", params: { id: 107, owner: "hum", path: TARGET, source: SOURCE.path, agent: AGENT } });

  expect(refused).toMatchObject({ error: { code: -32602 } });
  expect("error" in refused && refused.error.message).toBe("owner `hum` is not an Actor: did you mean `ext:hum`?");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(target.calls.some(call => CREATES.has(call.method))).toBe(false);
});
