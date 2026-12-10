import { cleanup, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { AskBar } from "../ask/AskBar";
import { ConnectedProjectContext } from "../state/connectedProject";
import { agent, USER } from "../testing/nodes";
import { ToastHost } from "../testing/toastHost";
import { mountTodos, todo } from "../todos/testHarness";

afterEach(cleanup);

const open = async (todos: ReturnType<typeof todo>[]) => {
  const m = await mountTodos(todos, true, [agent("a", "needs-you", "asks", { name: "alpha", order: 0 })]);
  render(() => <ToastHost><ConnectedProjectContext value={m.connected}><AskBar /></ConnectedProjectContext></ToastHost>);
  m.connected.showView(null);
  m.connected.showView("attention");
  await screen.findByRole("region", { name: "Needs you" });

  return m;
};

it("u9430_user_todos_follow_the_agents_in_needs_you", async () => {
  await open([
    todo(1, { title: "Pick the logo", handling: "user" }),
    todo(2, { title: "Run the sweep", handling: "sandbox" }),
    todo(3, { title: "Done call", handling: "user", done: true }),
    todo(4, { title: "Agent has it", handling: "user", owner: { kind: "agent", id: "a", parent: null } }),
    todo(5, { title: "Plain" }),
    todo(6, { title: "Name the app", handling: "user", owner: USER }),
  ]);
  const region = screen.getByRole("region", { name: "Needs you" });
  await waitFor(() => expect(within(region).getByRole("button", { name: /Pick the logo/ })).toBeTruthy());
  const order = [/alpha/, /Pick the logo/, /Name the app/].map(name => within(region).getByRole("button", { name }));
  const follows = (before: HTMLElement | undefined, after: HTMLElement | undefined) => Boolean(before && after && before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING);

  expect(follows(order[0], order[1])).toBe(true);
  expect(follows(order[1], order[2])).toBe(true);

  for (const hidden of ["Run the sweep", "Done call", "Agent has it", "Plain"]) expect(within(region).queryByRole("button", { name: new RegExp(hidden) })).toBeNull();
});

it("u9430_without_user_todos_nothing_is_added", async () => {
  await open([todo(1, { title: "Run it", handling: "unattended" })]);
  const region = screen.getByRole("region", { name: "Needs you" });
  expect(within(region).queryByRole("button", { name: /Run it/ })).toBeNull();
});
