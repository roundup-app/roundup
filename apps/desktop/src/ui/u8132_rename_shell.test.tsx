import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { copy } from "./copy";
import { clearRenameMark } from "./renameMark";
import { AGENT, openShelf, padOf, RpcError, CONFLICT } from "../pads/padsFixture";

const fail = (message: string): never => { throw new Error(message); };

afterEach(() => { cleanup(); clearRenameMark(); });

const shelfOfNotes = () => openShelf([padOf("notes", AGENT, "a")]);

const begin = async () => {
  fireEvent.dblClick(await screen.findByText("notes", { selector: ".shelf-title" }));

  return screen.findByRole("textbox", { name: "Name" });
};

const renamesOf = (shelf: Awaited<ReturnType<typeof openShelf>>) => shelf.app.calls.filter(call => call.method === "pad.rename");

const check = () => document.querySelector<HTMLButtonElement>(".rename-check");

it("u8132a_the_check_shows_for_a_changed_name_and_a_click_sends_the_one_rename", async () => {
  const shelf = await shelfOfNotes();
  const field = await begin();
  expect(check()).toBeNull();

  fireEvent.input(field, { target: { value: "" } });
  expect(check()).toBeNull();

  fireEvent.input(field, { target: { value: "   " } });
  expect(check()).toBeNull();

  fireEvent.input(field, { target: { value: "notes" } });
  expect(check()).toBeNull();

  fireEvent.input(field, { target: { value: "plan" } });
  await waitFor(() => expect(check()).not.toBeNull());
  const button = check() ?? fail("no check");
  expect(button.tabIndex).toBe(-1);
  expect(screen.getByRole("button", { name: copy.save })).toBe(button);
  expect(fireEvent.mouseDown(button)).toBe(false);

  fireEvent.click(button);
  await waitFor(() => expect(renamesOf(shelf)).toHaveLength(1));
  expect(renamesOf(shelf)[0]?.params).toMatchObject({ name: "notes", newName: "plan" });
});

it("u8132b_only_an_acknowledged_user_rename_carries_the_highlight", async () => {
  const shelf = await shelfOfNotes();
  const field = await begin();
  expect(document.querySelector("[data-renamed]")).toBeNull();

  fireEvent.input(field, { target: { value: "plan" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(renamesOf(shelf)).toHaveLength(1));
  await waitFor(() => expect(document.querySelector("[data-renamed]")).not.toBeNull());
});

it("u8132c_escape_and_a_click_away_send_nothing_and_show_the_old_name", async () => {
  const shelf = await shelfOfNotes();
  const field = await begin();
  fireEvent.input(field, { target: { value: "plan" } });
  fireEvent.keyDown(field, { key: "Escape" });
  await waitFor(() => expect(field.isConnected).toBe(false));

  expect(renamesOf(shelf)).toEqual([]);
  await screen.findByText("notes", { selector: ".shelf-title" });
  expect(document.querySelector("[data-renamed]")).toBeNull();
});

it("u8132a_enter_sends_one_rename", async () => {
  const shelf = await shelfOfNotes();
  const field = await begin();
  fireEvent.input(field, { target: { value: "plan" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(renamesOf(shelf)).toHaveLength(1));
  await waitFor(() => expect(field.isConnected).toBe(false));
  expect(renamesOf(shelf)).toHaveLength(1);
});

it("u8132b_a_refused_rename_and_a_remount_carry_no_highlight", async () => {
  const shelf = await shelfOfNotes();
  shelf.app.handlers["pad.rename"] = () => { throw new RpcError(CONFLICT, "name taken"); };

  const field = await begin();
  fireEvent.input(field, { target: { value: "plan" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(renamesOf(shelf)).toHaveLength(1));
  expect(document.querySelector("[data-renamed]")).toBeNull();

  cleanup();
  const again = await shelfOfNotes();
  expect(again.app.calls.filter(call => call.method === "pad.rename")).toEqual([]);
  expect(document.querySelector("[data-renamed]")).toBeNull();
});

it("u8132c_a_click_away_cancels_and_an_emptied_name_commits_nothing", async () => {
  const shelf = await shelfOfNotes();
  let field = await begin();
  fireEvent.input(field, { target: { value: "plan" } });
  fireEvent.blur(field);
  await waitFor(() => expect(field.isConnected).toBe(false));
  expect(renamesOf(shelf)).toEqual([]);
  await screen.findByText("notes", { selector: ".shelf-title" });

  field = await begin();
  fireEvent.input(field, { target: { value: "" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(field.isConnected).toBe(false));
  expect(renamesOf(shelf)).toEqual([]);
  expect(document.querySelector("[data-renamed]")).toBeNull();
});
