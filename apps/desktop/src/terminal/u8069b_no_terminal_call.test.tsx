import { cleanup, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { RailNode } from "@contracts/agent/RailNode";
import { mountCentre } from "../testing/centreFixture";
import { mountPane } from "./paneHarness";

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
});
