import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it, vi } from "vitest";
import { RequestedApp as App } from "../testing/requestedApp";
import { createFakeApp } from "../testing/fakeApp";
import { ConnectedProjectContext, type ConnectedProject } from "../state/connectedProject";
import { TargetText } from "../terminal/TargetText";
import type { NativeOpen } from "../app/seam";
import "./nativeOpen";

afterEach(() => { cleanup(); localStorage.clear(); sessionStorage.clear(); vi.restoreAllMocks(); });

const item = (kind: string, id: string, name: string, operation: string, restorable = true) => ({ kind, id, name, operation, restorable });

it("scl8683_clicking_a_restore_link_opens_the_restore_and_restores_on_the_action", async () => {
  const app = createFakeApp();
  app.add("/project");
  app.handlers["rail.tree"] = () => [];
  app.handlers["terminal.list"] = () => [];
  // SAFETY: the fake handler returns a restore LinkContent, which the typed map cannot express per method.
  app.handlers["link.read"] = () => ({
    kind: "restore",
    id: "clear-1",
    project: "p1",
    items: [
      item("agent", "a1", "one", "clear-1-agents"),
      item("todo", "3", "Todo 3", "clear-1-todos"),
      item("pad", "notes", "notes", "clear-1-pad-0"),
      item("pad", "old", "old", "clear-1-pad-1", false),
    ],
  }) as never;

  for (const method of ["rail.restore", "todo.restore", "pad.restore"] as const) {
    // SAFETY: each restore method answers with an empty object the test never reads.
    app.handlers[method] = () => ({}) as never;
  }

  let receive: ((request: NativeOpen) => void) | undefined;
  app.onNativeOpen = listener => {
    receive = listener;

    return () => {};
  };

  let connected!: ConnectedProject;
  render(() => <App app={app} reducedMotion={() => true} clock={() => 0} prepareIdle={open => { connected = open; }} />);
  await waitFor(() => expect(connected).toBeDefined());
  await waitFor(() => expect(receive).toBeDefined());
  render(() => <ConnectedProjectContext value={connected}><TargetText objectLinks text="roundup://restore/clear-1" base="/project" /></ConnectedProjectContext>);

  fireEvent.click(await screen.findByRole("link"));
  const restore = await screen.findByRole("button", { name: /^Restore \d+ items?$/ });
  const restoring = () => app.calls.filter(call => call.method.endsWith(".restore"));
  expect(restoring()).toEqual([]);

  fireEvent.click(restore);
  await waitFor(() => expect(restoring().map(call => [call.method, call.params])).toEqual([
    ["rail.restore", { project: "p1", operation: "clear-1-agents" }],
    ["todo.restore", { operation: "clear-1-todos" }],
    ["pad.restore", { project: "p1", operation: "clear-1-pad-0" }],
  ]));
});
