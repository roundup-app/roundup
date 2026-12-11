import { ToastHost } from "../testing/toastHost";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { Actor } from "@contracts/Actor";
import type { Comment } from "@contracts/todo/Comment";
import { agent } from "../testing/nodes";
import { mountTodos, todo, todoCallsTo } from "../todos/testHarness";
import { ConnectedProjectContext } from "../state/connectedProject";
import { Inbox } from "./Inbox";
import { copy } from "./copy";

afterEach(cleanup);

const panel = () => screen.getByRole("region", { name: "Needs you" });

const AGENT: Actor = { kind: "agent", id: "a", parent: null };

const line = (id: number, body: string, read = false): Comment => ({ id, author: AGENT, body, created_at: id, read });

it("u3742_an_unread_agent_comment_is_a_needs_you_row_until_opened", async () => {
  const m = await mountTodos([todo(1, { title: "Ship" }), todo(2)], true, [agent("a", "idle", "Idle", { name: "builder" })]);
  const comment = line(1, "which branch?");
  m.store.comments!.set(1, [comment]);
  render(() => <ToastHost><ConnectedProjectContext value={m.connected}><Inbox /></ConnectedProjectContext></ToastHost>);
  const row = await within(panel()).findByRole("button", { name: /builder.*Ship/ });
  expect(row.textContent).toContain(comment.body);
  // The row is read from `todo.unread`, makes no Message call and sets no Rail Kind.
  expect(todoCallsTo(m.app, "todo.unread").length).toBeGreaterThan(0);
  expect(m.app.calls.some((call) => call.method.startsWith("message.") && call.method !== "message.reconcileWork")).toBe(false);

  // A comment that arrives while the Inbox is open joins it; a deleted Todo's leaves it.
  m.store.comments!.set(2, [line(2, "blocked on CI")]);
  m.app.emit({ actor: AGENT, name: "todo.commented", data: { id: 2 } });
  await within(panel()).findByRole("button", { name: /builder.*todo 2/ });
  await m.app.rpc("todo.delete", { operation: crypto.randomUUID(), ids: [2] });
  m.app.emit({ actor: AGENT, name: "todo.deleted", data: { id: 2 } });
  await waitFor(() => expect(within(panel()).queryByRole("button", { name: /todo 2/ })).toBeNull());

  // Activating the row opens the Todo's Drawer, which marks it read, and the row leaves the Inbox.
  fireEvent.click(within(panel()).getByRole("button", { name: /builder.*Ship/ }));
  await screen.findByRole("region", { name: "Activity" });
  await waitFor(() => expect(todoCallsTo(m.app, "todo.markCommentsRead").map((call) => call.params)).toEqual([{ id: 1 }]));
  m.app.emit({ actor: AGENT, name: "todo.commentsRead", data: { id: 1 } });
  m.connected.drawer.close();
  await within(panel()).findByText("Nothing needs you");
  expect(within(panel()).queryByRole("button", { name: /commented/ })).toBeNull();
});

it("u3742_a_todo_s_comments_are_one_row_in_plain_words_until_it_is_done", async () => {
  // Owner, 2026-12-11: 260 `248 on proof: … <!-- hum-claim …` rows, one per comment, from an Agent gone weeks ago.
  const GONE: Actor = { kind: "agent", id: "248", parent: null };
  const claim = (id: number): Comment => ({ id, author: GONE, body: `<!-- hum-claim {"holder":"mac","at":${id}} --> claimed by mac`, created_at: id, read: false });
  const m = await mountTodos([todo(1, { title: "Ship" })], true, [agent("a", "idle", "Idle", { name: "builder" })]);
  m.store.comments!.set(1, [claim(1), claim(2), claim(3)]);
  render(() => <ToastHost><ConnectedProjectContext value={m.connected}><Inbox /></ConnectedProjectContext></ToastHost>);

  const row = await within(panel()).findByRole("button", { name: /Ship/ });
  expect(within(panel()).getAllByRole("button", { name: /Ship/ })).toHaveLength(1);
  expect(panel().querySelector(".inbox-count")?.textContent).toBe(copy.needYou(1));
  expect(row.textContent).toContain(copy.inboxRow(copy.anAgent, "Ship"));
  expect(row.textContent).toContain(copy.inboxThreadLine(3, "claimed by mac"));
  expect(row.textContent).not.toMatch(/<|248/);

  // Finishing the Todo takes its comments out of Needs you.
  const done = await m.app.rpc("todo.complete", { id: 1 });
  m.app.emit({ actor: { kind: "user", id: "you", parent: null }, name: "todo.updated", data: done });
  await within(panel()).findByText("Nothing needs you");
});
