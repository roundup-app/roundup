import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { agent } from "../testing/nodes";
import { mountRail } from "./railFixture";

afterEach(cleanup);

it.each([["Land", "agent.land"], ["Discard work", "agent.discard"]] as const)("g17_unlanded_toast_land_and_discard_buttons_send_their_calls: %s", async (label, method) => {
  const { app, rail } = await mountRail([agent("a", "idle", "x", { name: "helper" })]);

  rail.commandFailure.show("This Agent has 1 unsaved change. Land it to keep the work, or Discard it.", "a", "rail", null, false, null, "a");
  fireEvent.click(await screen.findByRole("button", { name: label }));

  await waitFor(() => expect(app.calls.filter(call => call.method === method)).toEqual([{ method, params: { id: "a" } }]));
  expect(rail.commandFailure.message()).toBeNull();
});
