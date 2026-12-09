import { ToastHost } from "../testing/toastHost";
import { cleanup, render, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it, vi } from "vitest";
import { DisplayClockContext } from "../state/clock";
import { ConnectedProjectContext, connectProject } from "../state/connectedProject";
import { createFakeApp } from "../testing/fakeApp";
import { agent, event, NOW } from "../testing/nodes";
import { padHandlers, todoHandlers } from "../testing/stores";
import { padRow, todoRow } from "../testing/rowPatchRig";
import { showEverything, withScopeRow } from "../testing/showEverything";
import { rowOf, settled } from "./railFixture";
import { Rail } from "./Rail";

afterEach(() => { cleanup(); localStorage.clear(); });

const work = async (rows: number) => {
  const nodes = Array.from({ length: rows }, (_, at) => agent(`a${at}`, "working", "x", { order: at }));
  const app = createFakeApp();
  app.handlers["rail.tree"] = () => withScopeRow(nodes);
  const first = todoRow(1, { creator: { kind: "agent", id: "a0", parent: null } });
  const todos = [first];
  const pads = [padRow("n")];
  Object.assign(app.handlers, padHandlers({ pads, history: [] }, () => {}), todoHandlers({ todos }, () => {}));

  const connected = await connectProject(app, { name: "p", path: "/p" }, () => true, () => NOW);
  await showEverything(connected);

  const subscribe = connected.events.subscribe;
  let subscriptions = 0;
  vi.spyOn(connected.events, "subscribe").mockImplementation((...args: Parameters<typeof subscribe>) => { subscriptions += 1;

 return subscribe(...args); });

  render(() => (
    <DisplayClockContext value={() => () => 0}><ToastHost><ConnectedProjectContext value={connected}>
      <Rail />
    </ConnectedProjectContext></ToastHost></DisplayClockContext>
  ));
  await connected.rail.settled();
  await waitFor(() => rowOf("a0"));
  await settled();

  app.emit(event({ name: "pad.changed", data: { name: "n" } }));
  app.emit(event({ name: "todo.updated", data: { ...first, title: "renamed" } }));
  await settled();

  const reads = app.calls.filter(call => /^(pad|todo)\./.test(call.method)).map(call => call.method);

  return { reads, subscriptions };
};

it("re8934c_rail_work_is_flat_from_10_to_200_rows", async () => {
  const few = await work(10);
  cleanup();
  const many = await work(200);

  expect(many).toEqual(few);
});
