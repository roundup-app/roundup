import { cleanup, fireEvent, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { SessionCommand } from "@contracts/agent/SessionCommand";
import { AGENT, openPad, openShelf, padOf } from "./padsFixture";

afterEach(cleanup);

const command = (name: string): SessionCommand => ({ name, description: `${name} does it`, argumentHint: "", aliases: [], builtin: false });

it("hu36_slash_lists_the_sessions_commands_in_each_field", async () => {
  const shelf = await openShelf([padOf("plan", AGENT, "hello world")], true);

  shelf.state.history = [{ actor: AGENT, verb: "wrote", item: "pad:plan", at: 5 }];
  shelf.app.handlers["agent.commands"] = () => ({ commands: [command("find-asset"), command("fix-regression")] });
  const field = await openPad("plan");

  field.setSelectionRange(1, 6, "forward");
  fireEvent.click(await screen.findByRole("button", { name: "Add note" }));
  const note = screen.getByLabelText<HTMLTextAreaElement>("Note", { selector: "textarea" });

  fireEvent.input(note, { target: { value: "/fi" } });
  note.setSelectionRange(3, 3);
  fireEvent.select(note);

  const list = await screen.findByRole("listbox");
  expect(within(list).getAllByRole("option").map(item => item.querySelector(".app-mention-name")?.textContent)).toEqual(["/find-asset", "/fix-regression"]);

  fireEvent.click(within(list).getByRole("option", { name: /fix-regression/ }));
  await waitFor(() => expect(note.value).toBe("/fix-regression "));
});
