import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import type { AskPart } from "@contracts/ask/AskPart";
import { event } from "../testing/nodes";
import { ask, input, mountAskBar, openAsk, rowTexts } from "./askFixture";
import { copy } from "./copy";

afterEach(cleanup);

const part = (state: AskPart["state"], reason?: string): AskPart => ({ text: "later", placement: { kind: "routed", workstream: "docs" }, state, ...(reason ? { reason } : {}) });

describe("u504 a queued Ask part", () => {
  it("u504_a_queued_ask_row_shows_queued_with_its_cause_and_stop", async () => {
    const { app } = await mountAskBar([ask("a1", 1, [part("queued")])]);

    app.handlers["ask.pick"] = () => ask("a1", 1, [part("dropped")]);
    await openAsk();
    await waitFor(() => expect(rowTexts()).toEqual([`later | docs | ${copy.askQueued}${copy.askQueuedCause("docs")}`]));
    expect(screen.queryByText(copy.askPlacing)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: copy.askStopQueued }));
    await waitFor(() => expect(app.calls.filter(call => call.method === "ask.pick")).toEqual([expect.objectContaining({ params: { id: "a1", part: 0, target: { kind: "drop" } } })]));
  });

  it("u504_the_asks_row_follows_placing_queued_failed", async () => {
    const { app } = await mountAskBar();

    await openAsk();
    app.emit(event({ name: "ask.changed", data: { ask: ask("a1", 1, [part("placing")]) } }));
    await waitFor(() => expect(rowTexts()).toEqual([`later | docs | ${copy.askPlacing}`]));
    app.emit(event({ name: "ask.changed", data: { ask: ask("a1", 1, [part("queued")]) } }));
    await waitFor(() => expect(input()).toBeNull());
    await openAsk();
    await waitFor(() => expect(rowTexts()).toEqual([`later | docs | ${copy.askQueued}${copy.askQueuedCause("docs")}`]));
    app.emit(event({ name: "ask.changed", data: { ask: ask("a1", 1, [part("failed", "docs is still working; it did not take this in 5 minutes")]) } }));
    await waitFor(() => expect(rowTexts()).toEqual([`later | docs | ${copy.askFailed}`]));
    expect(screen.getByText("docs is still working; it did not take this in 5 minutes")).toBeTruthy();
    expect(document.querySelectorAll(".ask-row")).toHaveLength(1);
  });
});
