import { cleanup, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { RailNode } from "@contracts/agent/RailNode";
import { mountCentre } from "../testing/centreFixture";
import { connectFakeProject, mountPane } from "./paneHarness";
import { restoreScrollback } from "./scrollback";
import { createWatches } from "./watch";
import type { Emulator } from "./emulator";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

const mode: RailNode = { id: "ext:/hum", name: "hum", parent: null, order: 0, kind: "extension", state: "running", health: null, panel: true };

describe("U8069b", () => {
  it("u8069b_selecting_an_extension_node_sends_no_terminal_call_and_shows_no_failure", async () => {
    const { app } = await mountCentre([mode], { select: mode.id, prepare: (fake) => { fake.handlers["panel.read"] = () => ({ dir: "/hum", render: "r", panel: { root: "r", elements: { r: { kind: "stack", children: [] } } } }); } });

    await new Promise((resolve) => setTimeout(resolve, 50));

    expect(app.calls.filter((call) => call.method.startsWith("terminal.") && !["terminal.list", "terminal.scheme"].includes(call.method))).toEqual([]);
    expect(app.outputSubscriptions).toEqual([]);
    expect(screen.queryByText(/Terminal output stopped/)).toBeNull();
  });

  it("u8069b_a_terminal_call_without_an_id_is_refused_and_logs_the_missing_id", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const { app, screens } = await mountPane([]);

    screens().resize("", { cols: 80, rows: 24 });

    expect(app.calls.filter((call) => call.method === "terminal.resize")).toEqual([]);
    expect(logged.mock.calls.map(([line]) => line)).toEqual(["terminal.resize: missing terminal id"]);
  });

  it("u8069b_catch_up_and_output_calls_without_an_id_are_refused_and_log_the_missing_id", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    const { app, connected } = await connectFakeProject([]);

    // SAFETY: the guard returns before the emulator is touched, so no Emulator member is read.
    const restored = await restoreScrollback(connected, "", "inc", {} as Emulator, true, 0, () => true, () => {});
    const watched = await createWatches({ connected, exited: () => false, streaming: () => false, shownTo: new Map(), disposed: () => false }).subscribe("", () => {}, () => true);

    expect([restored, watched]).toEqual([null, null]);
    expect(app.calls.filter((call) => call.method === "terminal.catchUp")).toEqual([]);
    expect(app.outputSubscriptions).toEqual([]);
    expect(logged.mock.calls.map(([line]) => line)).toEqual(["terminal.catchUp: missing terminal id", "terminal.output: missing terminal id"]);
  });
});
