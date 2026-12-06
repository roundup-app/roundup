import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { mountTodos, todo, todoCallsTo } from "../todos/testHarness";
import { agent } from "../testing/nodes";
import { deferred } from "../pads/padsFixture";
import { RpcError } from "../app/seam";
import { questionClosed, stubDialogLayout } from "./bulkQuestionHarness";

afterEach(cleanup);

stubDialogLayout();

const WRITER = { kind: "agent", id: "writer", parent: null } as const;

const done = (count: number) => Array.from({ length: count }, (_, at) => todo(at + 1, { done: true, owner: at === 0 ? WRITER : null }));

/** The fake Daemon's own `todo.delete`, so a test can hold or refuse it and still pass the call on. */
const deleting = (app: Awaited<ReturnType<typeof mountTodos>>["app"]) => {
  const handler = app.handlers["todo.delete"];

  if (!handler) throw new Error("the fake Daemon serves todo.delete");

  return handler;
};

it("u8696_clear_done_shows_no_bar_for_an_owner_or_a_writer", async () => {
  const { app } = await mountTodos(done(500), true, [agent("writer", "running", "writing")]);
  const answer = deferred<null>();
  const remove = deleting(app);
  app.handlers["todo.delete"] = async params => { await answer.promise;

 return remove(params); };

  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await waitFor(() => expect(todoCallsTo(app, "todo.delete")).toHaveLength(1));
  // The owner list, the writer warning and the status all lived in the Shelf's deletion bar.
  expect(document.querySelector(".shelf-bulk")).toBeNull();
  answer.resolve(null);
  await questionClosed();
  expect(document.querySelector(".shelf-bulk")).toBeNull();
});

it("u8696_clear_done_rows_leave_before_the_daemon_answers", async () => {
  const { app } = await mountTodos(done(3));
  const answer = deferred<null>();
  const remove = deleting(app);
  app.handlers["todo.delete"] = async params => { await answer.promise;

 return remove(params); };

  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await waitFor(() => expect(document.querySelector(".shelf-done-line")).toBeNull());
  expect(todoCallsTo(app, "todo.delete")).toHaveLength(1);
  answer.resolve(null);
  await questionClosed();
});

it("u8696_refused_clear_done_returns_the_rows_with_one_retry", async () => {
  const { app } = await mountTodos(done(2));
  const remove = deleting(app);
  let refuse = true;

  app.handlers["todo.delete"] = params => {
    if (refuse) throw new RpcError(-32001, "denied");

    return remove(params);
  };

  fireEvent.click(await screen.findByRole("button", { name: "Clear done" }));
  await screen.findByText("Couldn't delete 2 Todos");
  expect(document.querySelector(".shelf-done-line")).not.toBeNull();
  refuse = false;
  // getByRole throws unless exactly one Retry shows.
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(document.querySelector(".shelf-done-line")).toBeNull());
  await questionClosed();
  expect(todoCallsTo(app, "todo.delete").map(call => call.params)).toEqual([{ operation: expect.any(String), ids: [1, 2] }, { operation: expect.any(String), ids: [1, 2] }]);
});
