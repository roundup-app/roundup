import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { RailNode } from "@contracts/agent/RailNode";
import type { CurrentPanel } from "@contracts/extension/CurrentPanel";
import { mountCentre } from "../testing/centreFixture";

afterEach(cleanup);

const extension: RailNode = { id: "ext:/hum", name: "hum", parent: null, order: 0, kind: "extension", state: "running", health: null, panel: true };

const shown: CurrentPanel = {
  dir: "/hum", render: "r1",
  panel: { root: "root", elements: {
    root: { kind: "stack", children: ["ask", "cap"] },
    ask: { kind: "wait-row", icon: "message-circle-question", title: "Review the change", children: ["askHead", "askActions"] },
    askHead: { kind: "decision-head", question: "Review the change", reason: "#140 shop-web" },
    askActions: { kind: "action-bar", default: "approve", children: ["approve", "note"] },
    approve: { kind: "button", label: "Approve", action: { name: "answer", args: {}, answer: { todo: 140, choice: "Approve" } } },
    note: { kind: "button", label: "Write a note", icon: "square-pen", action: { name: "ask", args: {}, ask: { item: "140" } } },
    cap: { kind: "wait-row", icon: "gauge", title: "Keep going? 8 runs since your last answer", children: ["capHead", "capActions"] },
    capHead: { kind: "decision-head", question: "Keep going? 8 runs since your last answer" },
    capActions: { kind: "action-bar", default: "go", children: ["go", "stop"] },
    go: { kind: "button", label: "Continue", action: { name: "answer", args: {}, answer: { todo: 141, choice: "Continue" } } },
    stop: { kind: "button", label: "Stop", icon: "square-stop", action: { name: "answer", args: {}, answer: { todo: 141, choice: "Stop" } } },
  } },
};

const mount = () => mountCentre([extension], { select: extension.id, prepare: app => {
  app.handlers["panel.read"] = () => shown;
  app.handlers["panel.click"] = () => null;
  // SAFETY: the test reads only that `todo.answer` was called, never its answer.
  app.handlers["todo.answer"] = () => ({} as never);
} });

const answers = (app: { calls: { method: string }[] }) => app.calls.filter(call => call.method === "todo.answer");

it("hu28_each_open_question_is_a_wait", async () => {
  await mount();
  await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(2));
});

it("hu28_choices_are_answer_buttons", async () => {
  const { app } = await mount();

  await screen.findByText("#140 shop-web");
  fireEvent.click(screen.getByRole("button", { name: "Approve" }));
  await waitFor(() => expect(answers(app)).toHaveLength(1));
  expect(answers(app)[0]).toMatchObject({ params: { id: 140, choice: "Approve" } });
  expect(app.calls.some(call => call.method === "panel.click")).toBe(false);
});

it("hu28_write_a_note_opens_the_ask_bar_on_the_todo", async () => {
  const { app } = await mount();

  await screen.findByText("#140 shop-web");
  fireEvent.click(screen.getByRole("button", { name: "Write a note" }));
  expect(answers(app)).toHaveLength(0);
  expect(app.calls.some(call => call.method === "panel.click")).toBe(false);
});

it("hu28_the_run_cap_wait_offers_continue_and_stop", async () => {
  const { app } = await mount();

  fireEvent.click(await screen.findByRole("option", { name: /Keep going\? 8 runs since your last answer/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Stop" }));
  await waitFor(() => expect(answers(app)).toHaveLength(1));
  expect(answers(app)[0]).toMatchObject({ params: { id: 141, choice: "Stop" } });
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  await waitFor(() => expect(answers(app)).toHaveLength(2));
  expect(answers(app)[1]).toMatchObject({ params: { id: 141, choice: "Continue" } });
});
