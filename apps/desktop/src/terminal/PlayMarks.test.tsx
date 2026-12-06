import { cleanup, screen, waitFor } from "@solidjs/testing-library";
import { flush } from "solid-js";
import { afterEach, expect, it, vi } from "vitest";
import { node, info, event } from "../testing/nodes";
import { callsTo, mountPane } from "./paneHarness";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const FIRST = "cargo build";

const SECOND = "cargo test";

it("oc8788e_a_terminal_frame_asks_nothing_and_an_event_updates_the_marks", async () => {
  const mounted = await mountPane([node("a")], [info("t-a")]);

  mounted.app.handlers["agent.printedCommands"] = () => ({ commands: [FIRST] });
  mounted.connected.rail.select("a");
  flush();

  const emulator = await vi.waitFor(() => {
    const found = mounted.emulators.get("t-a");

    expect(found?.onFrame).toBeDefined();

    // SAFETY: the expectation above fails the poll until the emulator exists.
    return found as NonNullable<typeof found>;
  });

  emulator.screenLines = [FIRST, SECOND];
  await waitFor(() => { emulator.frame(); flush(); expect(screen.queryAllByRole("button", { name: `Run ${FIRST}` })).toHaveLength(1); });

  const asked = callsTo(mounted.app, "agent.printedCommands").length;

  const now = Date.now();

  vi.spyOn(Date, "now").mockReturnValue(now + 60_000);

  for (let frame = 0; frame < 5; frame += 1) emulator.frame();
  expect(callsTo(mounted.app, "agent.printedCommands")).toHaveLength(asked);
  expect(screen.queryAllByRole("button", { name: `Run ${SECOND}` })).toHaveLength(0);

  mounted.app.emit(event({ name: "agent.printedCommands", data: { id: "a", commands: [FIRST, SECOND] } }));
  await waitFor(() => { emulator.frame(); flush(); expect(screen.queryAllByRole("button", { name: `Run ${SECOND}` })).toHaveLength(1); });
  expect(callsTo(mounted.app, "agent.printedCommands")).toHaveLength(asked);
});
