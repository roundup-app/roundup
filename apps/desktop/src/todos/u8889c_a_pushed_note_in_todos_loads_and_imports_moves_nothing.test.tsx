import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { stubDialogLayout } from "../shelf/bulkQuestionHarness";
import { Deferred } from "../ui/Deferred";
import { event, workstream } from "../testing/nodes";
import { connectFakeProject } from "../terminal/paneHarness";
import { ToastHost } from "../testing/toastHost";
import { ConnectedProjectContext } from "../state/connectedProject";
import { Rail } from "../rail/Rail";
import { ProjectSettingsView } from "../rail/ProjectSettings";
import { openProjectPage } from "../testing/menuProbe";
import { copy as importerCopy } from "../importer/copy";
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

  expect(mark.textContent).toBe(mark.getAttribute("aria-label"));
  expect(view.container.querySelector(".mounted-line [role=status]:not(.state-mark)")).toBeNull();
  release("pad");
  await screen.findByRole("textbox");
});

it("u8889c_a_pushed_note_in_todos_loads_and_imports_moves_nothing: the import listing shows a mark that ends as attributes", async () => {
  let land: (found: { candidates: { source: string; title: string; cwd: string; last_activity_ms: bigint; revision: string }[]; excluded: [] }) => void = () => {};

  const { app, connected } = await connectFakeProject([workstream("ws", { name: "ws" })]);

  app.handlers["project.importDiscover"] = () => new Promise(resolve => { land = resolve; });
  render(() => <ToastHost><ConnectedProjectContext value={connected}><Rail /><ProjectSettingsView /></ConnectedProjectContext></ToastHost>);
  openProjectPage("import-work");
  const mark = await screen.findByRole("status", { name: importerCopy.importLooking });

  expect(mark.textContent).toBe(importerCopy.importLooking);
  expect(screen.getByText(importerCopy.importLooking).closest(".state-mark")).toBe(mark);
  land({ candidates: [{ source: "s1", title: "first", cwd: "", last_activity_ms: 2n, revision: "r1" }], excluded: [] });
  await screen.findByRole("checkbox", { name: /first/ });
  expect(mark.isConnected).toBe(true);
  expect(mark.getAttribute("aria-label")).toBeNull();
});
