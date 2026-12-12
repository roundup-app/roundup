import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { createRoot, flush } from "solid-js";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { AppSeam } from "../app/seam";
import { CHORDS } from "../keys/chords";
import { createFakeApp } from "../testing/fakeApp";
import { createTodoUndo } from "../state/undo";
import { watchDeletions } from "./deletions";
import { createToastQueue } from "./queue";
import { Toasts } from "./Toasts";

beforeEach(() => vi.useFakeTimers());

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

type Params = { operation: string; ids?: number[]; name?: string; expectedIncarnation?: string };

const mount = async () => {
  const calls: string[] = [];

  const rpc = async (method: string, params: Params) => {
    calls.push(method);

    switch (method) {
      case "daemon.ping": return { projectKey: "p" };
      case "todo.delete": return { operation: params.operation, deleted: (params.ids ?? []).filter(id => id !== 99), missing: [], state: "deleted" };
      case "todo.restore": return { operation: params.operation, deleted: [], missing: [], state: "restored", restoration: "r" };
      case "pad.delete": return { operation: params.operation, project: "p", restored: false, pad: { name: params.name, incarnation: params.expectedIncarnation } };
      case "pad.restore": return { operation: params.operation, project: "p", restored: true, pad: { name: "x", incarnation: "i" } };
      case "rail.remove": return { deletion: { operation: "o", project: "p", restored: false } };
      default: return null;
    }
  };

  // SAFETY: the history under test sends only the methods answered above.
  const app: AppSeam = { ...createFakeApp(), rpc: rpc as never };
  const undo = createRoot(() => createTodoUndo());
  undo.reconnect(app);
  let queue!: ReturnType<typeof createToastQueue>;
  render(() => {
    queue = createToastQueue(() => true, () => {});
    watchDeletions(undo, queue, "/p");

    return <Toasts queue={queue} />;
  });

  const lines = () => [...document.querySelectorAll(".undo-toast-line")].map(line => line.textContent);
  const settle = async () => { await vi.advanceTimersByTimeAsync(0); flush(); await vi.advanceTimersToNextFrame(); };

  return { undo, calls, lines, settle };
};

const pad = (name: string) => ({ name, incarnation: `i-${name}` });

it("u9657a_a_todo_delete_raises_one_toast", async () => {
  const { undo, lines, settle } = await mount();
  await undo.remove([5], "todo:5", { 5: "File the five picked Intent ideas…" });
  await settle();
  expect(lines()).toEqual(['Deleted "File the five picked Intent ideas…"']);
});

it("u9657a_the_chip_reads_the_chord_registry", async () => {
  const { undo, settle } = await mount();
  await undo.removePads([pad("a")], "pad:i");
  await settle();
  expect(document.querySelector(".undo-toast kbd")?.textContent).toBe(CHORDS["edit.undo"].keys);
});

it("u9657a_a_pad_delete_raises_one_toast", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removePads([pad("Project Map Roadmap")], "pad:i");
  await settle();
  expect(lines()).toEqual(['Deleted "Project Map Roadmap"']);
});

it("u9657a_a_set_raises_one_toast_with_its_count", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removePads([pad("a"), pad("b"), pad("c")], "shelf");
  await settle();
  expect(lines()).toEqual(["Deleted 3 Pads"]);
});

it("u9657a_a_set_of_todos_raises_one_toast_with_its_count", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1, 2], "shelf", { 1: "one", 2: "two" });
  await settle();
  expect(lines()).toEqual(["Deleted 2 Todos"]);
});

it("u9657a_a_second_deletion_replaces_the_toast", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  await undo.removeTodos([2], "shelf", { 2: "two" });
  await settle();
  await vi.advanceTimersByTimeAsync(500);
  expect(lines()).toEqual(['Deleted "two"']);
});

it("u9657a_a_set_of_one_reads_as_the_item", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  expect(lines()).toEqual(['Deleted "one"']);
});

it("u9657a_partial_failure_counts_the_deleted_subset", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1, 99, 3], "shelf", { 1: "one", 3: "three" });
  await settle();
  expect(lines()).toEqual(["Deleted 2 Todos"]);
});

it("u9657a_rail_removal_raises_none", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeRail("a", "Agent", "rail");
  await settle();
  expect(lines()).toEqual([]);
});

it("u9657b_undo_button_runs_the_undo_once", async () => {
  const { undo, calls, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  fireEvent.click(screen.getByRole("button", { name: /^Undo/ }));
  await settle();
  expect(calls.filter(call => call === "todo.restore")).toHaveLength(1);
  expect(lines()).toEqual([]);
  expect(undo.available()).toBe(false);
});

it("u9657b_a_later_undoable_action_closes_the_toast", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  await undo.removeRail("a", "Agent", "rail");
  await settle();
  expect(lines()).toEqual([]);
});

it("u9657b_close_keeps_the_deletion_undoable", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  await settle();
  await vi.advanceTimersByTimeAsync(500);
  expect(lines()).toEqual([]);
  expect(undo.available()).toBe(true);
});

it("u9657b_undo_after_the_toast_left_still_works", async () => {
  const { undo, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  await vi.advanceTimersByTimeAsync(6000);
  await settle();
  expect(lines()).toEqual([]);
  await undo.undo("shelf");
  expect(undo.available()).toBe(false);
  expect(undo.redoAvailable()).toBe(true);
});

it("u9657b_chord_and_button_share_one_history", async () => {
  const { undo, calls, lines, settle } = await mount();
  await undo.removeTodos([1], "shelf", { 1: "one" });
  await settle();
  await undo.undo("shelf");
  await settle();
  expect(lines()).toEqual([]);
  expect(calls.filter(call => call === "todo.restore")).toHaveLength(1);
  expect(undo.available()).toBe(false);
});
