import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { RpcError } from "../app/seam";
import { deferred } from "../pads/padsFixture";
import { door } from "../testing/nodes";
import { mountTodos, todo, todoCallsTo } from "../todos/testHarness";
import { questionClosed, stubDialogLayout } from "./bulkQuestionHarness";

afterEach(cleanup);

stubDialogLayout();

const writer = { kind: "agent" as const, id: "a", parent: null };
const live = [door("a", "working", "busy", { name: "Loop control" })];
const row = (id: number) => screen.queryByRole("button", { name: new RegExp(`^(?:Idle|Blocked|Done) #${id} `) });
const unfold = async () => fireEvent.click(await screen.findByRole("button", { name: /\d+ done/ }));
const doneOf = (count: number) => Array.from({ length: count }, (_, at) => todo(at + 1, { done: true, owner: writer }));

it("u8696a_clear_done_rows_leave_before_the_daemon_answers", async () => {
  const { app, store } = await mountTodos(doneOf(3), true, live);
  const kept = deferred<null>();
  app.handlers["todo.delete"] = async params => {
    await kept.promise;
    store.todos = [];

    return { operation: params.operation, deleted: params.ids, missing: [], state: "deleted" };
  };

  await unfold();
  expect(row(1)).not.toBeNull();
  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await waitFor(() => expect(row(1)).toBeNull());
  expect([row(2), row(3)]).toEqual([null, null]);
  expect(screen.queryByText("Pending")).toBeNull();
  kept.resolve(null);
});

it("u8696a_clear_done_shows_no_owner_or_warning_text", async () => {
  const { app } = await mountTodos(doneOf(500), true, live);
  const kept = deferred<null>();
  app.handlers["todo.delete"] = async params => {
    await kept.promise;

    return { operation: params.operation, deleted: params.ids, missing: [], state: "deleted" };
  };

  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await waitFor(() => expect(todoCallsTo(app, "todo.delete")).toHaveLength(1));
  expect(screen.queryByText(/Owned by|Loop control|may still be writing|Pending/)).toBeNull();
  kept.resolve(null);
});

it("u8696a_bulk_delete_warns_only_for_a_live_owner_of_an_open_target", async () => {
  const { app } = await mountTodos([todo(1, { owner: writer }), todo(2, { done: true, owner: writer }), todo(3), todo(4)], true, live);
  const pick = async (id: number) => fireEvent.click(await screen.findByRole("button", { name: new RegExp(`^(?:Idle|Blocked|Done) #${id} `) }), { metaKey: true });
  await unfold();
  await pick(2);
  await pick(4);
  fireEvent.click(screen.getByRole("button", { name: "Delete 2" }));
  await waitFor(() => expect(todoCallsTo(app, "todo.delete")).toHaveLength(1));
  expect(screen.queryByText(/may still be writing/)).toBeNull();
  await questionClosed();

  await pick(1);
  await pick(3);
  fireEvent.click(screen.getByRole("button", { name: "Delete 2" }));
  await screen.findByText("Loop control may still be writing. Deleting does not stop them.");
  expect(todoCallsTo(app, "todo.delete")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Delete anyway" }));
  await waitFor(() => expect(todoCallsTo(app, "todo.delete")).toHaveLength(2));
});

const refuse = (app: Awaited<ReturnType<typeof mountTodos>>["app"]) => {
  const state = { refusing: true };
  app.handlers["todo.delete"] = params => {
    if (state.refusing) throw new RpcError(-32003, "refused");

    return { operation: params.operation, deleted: params.ids, missing: [], state: "deleted" };
  };

  return state;
};

it("u8696b_a_refused_delete_restores_rows_with_one_retry", async () => {
  const { app } = await mountTodos(doneOf(2), true, live);
  refuse(app);
  await unfold();
  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await screen.findByText("Couldn't delete 2 Todos");
  expect(screen.getAllByRole("button", { name: "Retry" })).toHaveLength(1);
  expect(row(1)).not.toBeNull();
  expect(row(2)).not.toBeNull();
  expect(screen.queryByText("Pending")).toBeNull();
});

it("u8696b_retry_deletes_the_restored_rows", async () => {
  const { app, store } = await mountTodos(doneOf(2), true, live);
  const state = refuse(app);
  await unfold();
  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await screen.findByText("Couldn't delete 2 Todos");
  state.refusing = false;
  const handler = app.handlers["todo.delete"]!;
  const kept = deferred<null>();
  app.handlers["todo.delete"] = async params => {
    await kept.promise;
    store.todos = [];

    return handler(params);
  };

  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(row(1)).toBeNull());
  expect(row(2)).toBeNull();
  expect(todoCallsTo(app, "todo.delete").map(call => (call.params as { ids: number[] }).ids)).toEqual([[1, 2], [1, 2]]);
  kept.resolve(null);
});
