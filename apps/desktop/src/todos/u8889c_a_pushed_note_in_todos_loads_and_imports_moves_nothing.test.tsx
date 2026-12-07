import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { stubDialogLayout } from "../shelf/bulkQuestionHarness";
import { Deferred } from "../ui/Deferred";
import { event } from "../testing/nodes";
import { mountTodos, todo } from "./testHarness";

afterEach(cleanup);

stubDialogLayout();

it("u8889c_a_pushed_note_in_todos_loads_and_imports_moves_nothing: Todo deleted by another Agent is one toast whose Dismiss works", async () => {
  const mounted = await mountTodos([todo(5, { title: "ship it" })], true);
  const row = await screen.findByRole("button", { name: /#5/ });

  row.focus();
  fireEvent.keyDown(row, { key: "Enter", code: "Enter" });
  const drawer = await screen.findByRole("complementary", { name: "Drawer" });

  await within(drawer).findByRole("region", { name: "Activity" });
  mounted.store.todos = [];
  mounted.app.emit(event({ name: "todo.deleted", data: { id: 5 } }));

  const toast = (await screen.findByText(/#5 was deleted/)).closest<HTMLElement>(".app-toasts");

  expect(toast).not.toBeNull();
  expect(drawer.contains(toast)).toBe(false);
  expect(document.querySelectorAll(".todo-deleted-notice, .mounted-line[role=status]")).toHaveLength(0);
  const dismiss = screen.getByRole("button", { name: /dismiss/i });

  fireEvent.click(dismiss);
  await waitFor(() => expect(dismiss.isConnected).toBe(false));
});

it("u8889c_a_pushed_note_in_todos_loads_and_imports_moves_nothing: a load shows a mark that ends as attributes", async () => {
  let release: (value: string) => void = () => {};

  const pending = new Promise<string>(resolve => { release = resolve; });

  const view = render(() => <Deferred label="Pads" load={() => pending}>{name => <input aria-label="Pad name" value={name} />}</Deferred>);
  const mark = await screen.findByLabelText(/Pads/);

  expect(mark.textContent).toBe("");
  expect(view.container.querySelector(".mounted-line [role=status]:not(.state-mark)")).toBeNull();
  release("pad");
  await screen.findByRole("textbox");
});
