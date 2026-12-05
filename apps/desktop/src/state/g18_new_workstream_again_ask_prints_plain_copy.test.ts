import { expect, it, vi } from "vitest";
import { connectEvents } from "../app/events";
import { createFakeApp } from "../testing/fakeApp";
import { createRailState } from "./rail";
import { copy } from "./copy";

const CODE_LEAK = /worktree_|no_worktree|remote_unreachable|\bdirty \d|\bahead \d/;

it("g18_new_workstream_again_ask_prints_plain_copy", async () => {
  const app = createFakeApp();
  app.handlers["rail.tree"] = () => [];
  app.handlers["terminal.list"] = () => [];
  app.handlers["rail.createWorkstream"] = () => { throw new Error("worktree_unlanded: dirty 1, ahead 0"); };

  const rail = createRailState(app, await connectEvents(app));
  await rail.settled();

  await rail.createWorkstream();
  void rail.createWorkstream();
  await vi.waitFor(() => expect(app.questions).toHaveLength(1));

  const ask = app.questions.find(question => question.title === copy.newWorkstreamTitle);

  expect(ask?.message.startsWith(copy.terminalOutcomeUnknown)).toBe(true);
  expect(ask?.message).not.toMatch(CODE_LEAK);
});
