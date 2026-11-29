import { cleanup, fireEvent, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent } from "../testing/nodes";
import { copy } from "./copy";
import { mountRail, railCallsTo, rowOf } from "./railFixture";

afterEach(cleanup);

const place = { type: "github-ci", repo: "acme/app", run: "555", branch: "hum/todo" } as const;

it("hu33_with_the_switch_off_the_row_has_no_button", async () => {
  await mountRail([agent("c", "working", "busy", { place })]);
  expect(within(rowOf("c")).queryByRole("button", { name: copy.continueHereAgent("c") })).toBeNull();
});

it("hu33_the_button_asks_the_daemon_to_continue_the_agent_here", async () => {
  const { app } = await mountRail([agent("c", "working", "busy", { place, can_continue_here: true })]);
  fireEvent.click(rowOf("c"));
  app.handlers["agent.continueHere"] = () => agent("n", "working", "busy");
  fireEvent.click(within(rowOf("c")).getByRole("button", { name: copy.continueHereAgent("c") }));
  await waitFor(() => expect(railCallsTo(app, "agent.continueHere")).toEqual([{ id: "c" }]));
});
