import { cleanup, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { RequestedApp as App } from "../testing/requestedApp";
import { fakeEmulators } from "../terminal/paneHarness";
import { seedApp } from "../testing/seeds";
import { openProjectPage, projectMenu } from "../testing/menuProbe";
import { showShelfTab } from "../testing/shelfTabs";

afterEach(() => { cleanup(); localStorage.clear(); });

const counts = (calls: readonly { method: string }[]) => {
  const byMethod = new Map<string, number>();

  for (const { method } of calls) byMethod.set(method, (byMethod.get(method) ?? 0) + 1);

  return byMethod;
};

const quiet = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));

it("cs8908e_bench_open_and_closed_call_the_same_methods", async () => {
  const { app } = seedApp("tree-40", 0);
  render(() => <App app={app} reducedMotion={() => true} clock={() => 0} createEmulator={fakeEmulators().factory} />);
  openProjectPage("view:workstreams", projectMenu.path);
  await screen.findByLabelText("Rail", { selector: '[role="tree"]' });
  await quiet(300);

  const closedFrom = app.calls.length;
  await quiet(300);
  const closed = counts(app.calls.slice(closedFrom));

  const openFrom = app.calls.length;
  showShelfTab("Todos");
  await waitFor(() => expect(document.querySelector(".shelf .todos-tab")).not.toBeNull());
  await quiet(300);
  const open = counts(app.calls.slice(openFrom));

  for (const method of new Set([...closed.keys(), ...open.keys()])) {
    expect(Math.abs((open.get(method) ?? 0) - (closed.get(method) ?? 0)), method).toBeLessThanOrEqual(1);
  }
});
