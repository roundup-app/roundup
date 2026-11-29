import { cleanup, fireEvent, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { Actor } from "@contracts/Actor";
import type { Comment } from "@contracts/todo/Comment";
import type { RailNode } from "@contracts/agent/RailNode";
import type { SessionCommand } from "@contracts/agent/SessionCommand";
import { agent } from "../testing/nodes";
import { mountTodos, todo, todoCallsTo } from "./testHarness";

afterEach(cleanup);

const panel = () => screen.getByRole("complementary", { name: "Drawer" });

const HUM: Actor = { kind: "ext", id: "ext:hum", parent: null };

const USER_ACTOR: Actor = { kind: "user", id: "you", parent: null };

const HUM_NODE: RailNode = { id: "ext:hum", name: "hum", parent: null, order: 5, kind: "extension", state: "running", health: null, panel: true };

const STEP: RailNode = { ...agent("step", "working", "busy", { name: "step" }), worktree: { path: "/w", branch: "hum/1", base: "main", adopted: false } };

const command = (name: string): SessionCommand => ({ name, description: `${name} does it`, argumentHint: "", aliases: [], builtin: false });

const question = (open: boolean): Comment => ({ id: 1, author: HUM, body: "Merge this change?", created_at: 60_000, read: true, question: { open, choices: [], facts: [] } });

const mount = async (open: boolean) => {
  const m = await mountTodos([todo(1, { owner: USER_ACTOR })], true, [HUM_NODE, STEP]);

  m.app.handlers["agent.commands"] = () => ({ commands: [command("find-asset"), command("fix-regression")] });
  m.app.handlers["todo.answer"] = () => ({ ...question(false), id: 2, author: USER_ACTOR, body: "ok", question: null });
  m.store.comments?.set(1, [question(open)]);
  const row = await screen.findByRole("button", { name: /^Idle #1 / });
  row.focus();
  fireEvent.keyDown(row, { key: "Enter", code: "Enter" });

  return { m, field: await within(panel()).findByRole<HTMLTextAreaElement>("textbox", { name: "Write a comment" }) };
};

const type = (field: HTMLTextAreaElement, text: string) => { field.focus(); fireEvent.input(field, { target: { value: text } }); field.setSelectionRange(text.length, text.length); fireEvent.select(field); };

it("hu36_slash_lists_the_sessions_commands_in_each_field", async () => {
  const { field } = await mount(true);

  type(field, "/fi");
  const list = await screen.findByRole("listbox");
  expect(within(list).getAllByRole("option").map(item => item.querySelector(".app-mention-name")?.textContent)).toEqual(["/find-asset", "/fix-regression"]);
});

it("hu36_slash_lists_nothing_while_no_question_is_open", async () => {
  const { field } = await mount(false);

  type(field, "/fi");
  await waitFor(() => expect(field.value).toBe("/fi"));
  expect(screen.queryByRole("listbox")).toBeNull();
});

it("hu36_picking_a_row_inserts_its_name", async () => {
  const { m, field } = await mount(true);

  type(field, "/fi");
  fireEvent.click(await screen.findByRole("option", { name: /fix-regression/ }));
  await waitFor(() => expect(field.value).toBe("/fix-regression "));

  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(todoCallsTo(m.app, "todo.answer").map(call => call.params)).toEqual([{ id: 1, text: "/fix-regression " }]));
});
