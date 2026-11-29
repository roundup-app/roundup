import { cleanup } from "@solidjs/testing-library";
import { flush } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import { callsTo, mountPane, subscribed } from "./paneHarness";
import { info, terminal } from "../testing/nodes";

afterEach(cleanup);

const lock = (container: HTMLElement) => container.querySelector(".pane-read-only");

const ciAgent = (id: string) => terminal(id, { place: { type: "github-ci", repo: "o/r", run: "1", branch: "b" } });

describe("hu18 a CI Agent's Terminal", () => {
  it("hu18_the_pane_shows_the_ci_terminal_read_only", async () => {
    const { app, connected, emulators, container } = await mountPane([ciAgent("a"), terminal("b")], [info("t-a"), info("t-b")]);

    connected.rail.select("a");
    flush();
    await subscribed(app, "t-a");
    expect(lock(container)).not.toBeNull();

    emulators.get("t-a")?.type(Uint8Array.of(65));
    connected.rail.select("b");
    flush();
    expect(lock(container)).toBeNull();
    emulators.get("t-b")?.type(Uint8Array.of(66));

    await vi.waitFor(() => expect(callsTo(app, "terminal.write")).toEqual([{ id: "t-b", data: "Qg==" }]));
    expect(callsTo(app, "terminal.resize").filter(call => JSON.stringify(call).includes("t-a"))).toEqual([]);
  });

  it("hu18_each_chunk_draws_within_15_s_of_its_stamp", async () => {
    const { app, connected, emulators } = await mountPane([ciAgent("a")], [info("t-a")]);

    connected.rail.select("a");
    flush();
    await subscribed(app, "t-a");

    const start = performance.now();

    app.emitOutput("t-a", "screen");
    await vi.waitFor(() => expect(new TextDecoder().decode(emulators.get("t-a")?.written[0])).toBe("screen"));
    expect(performance.now() - start).toBeLessThan(15_000);
  });
});
