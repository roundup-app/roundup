import { expect, it } from "vitest";
import { createFakeApp } from "../testing/fakeApp";
import { connectProject } from "./connectedProject";

it("r8935a_independent_start_steps_are_in_flight_together", async () => {
  const app = createFakeApp();
  const before = app.handlers["daemon.ping"];

  if (!before) throw new Error("the fake App answers daemon.ping");

  const gate = Promise.withResolvers<void>();

  app.handlers["daemon.ping"] = async params => {
    await gate.promise;

    return before(params);
  };

  const connecting = connectProject(app, { path: "/p", name: "p" }, () => false, () => 0);

  await new Promise(resolve => setTimeout(resolve, 20));
  expect(app.calls.map(call => call.method)).toEqual(["daemon.ping", "terminal.scheme"]);
  gate.resolve();
  await connecting;
});
