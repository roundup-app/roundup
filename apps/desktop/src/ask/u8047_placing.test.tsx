import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { flush } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
import type { Ask } from "@contracts/ask/Ask";
import type { AskPart } from "@contracts/ask/AskPart";
import { event } from "../testing/nodes";
import { ask, input, mountAskBar, openAsk, press, rowTexts } from "./askFixture";
import { copy } from "./copy";

afterEach(cleanup);

const field = (): HTMLTextAreaElement => {
  const element = input();

  if (!element) throw new Error("the Ask bar is closed");

  return element;
};

const placing: AskPart = { text: "tidy the docs", placement: { kind: "unclear", question: "", candidates: [] }, state: "placing" };

const placingAsk = (id = "a1") => ask(id, 1, [placing]);

const routed = (id = "a1") => ask(id, 1, [{ text: "tidy the docs", placement: { kind: "routed", workstream: "docs" }, state: "typed" }]);

const type = (value: string) => {
  fireEvent.input(field(), { target: { value } });
  flush();
};

const calls = (app: { calls: { method: string; params: unknown }[] }, method: string) => app.calls.filter(call => call.method === method);

const withSubmission = <T extends object>(answer: T, submission: string | undefined) => {
  const result: T & { submission?: string } = { ...answer };

  if (submission !== undefined) result.submission = submission;

  return result;
};

const mountOpen = async () => {
  const mounted = await mountAskBar();

  await openAsk();
  mounted.app.handlers["ask.send"] = request => withSubmission(placingAsk(), request.submission);

  return mounted;
};

const sendPlacing = async () => {
  type("tidy the docs");
  press("Enter", {}, field());
  await waitFor(() => expect(rowTexts()).toEqual([`tidy the docs |  | ${copy.askPlacing}`]));
};

describe("u8047 Placing", () => {
  it("u8047a_an_at_named_enter_closes_and_selects_the_project_and_door", async () => {
    const { app, connected } = await mountOpen();

    type("@docs tidy");
    press("Enter", {}, field());

    await waitFor(() => expect(input()).toBeNull());
    expect(connected.rail.selected()).toBe("docs");
    expect(calls(app, "ask.send")).toHaveLength(1);
    expect(document.querySelector(".ask-row")).toBeNull();
    expect(screen.queryByText(/Placed /)).toBeNull();
  });

  it("u8047b_enter_empties_the_field_and_shows_one_placing_row", async () => {
    const { app } = await mountOpen();
    let answer!: (value: Ask) => void;

    app.handlers["ask.send"] = () => new Promise<Ask>(resolve => { answer = resolve; });
    type("tidy the docs");
    press("Enter", {}, field());

    await waitFor(() => expect(rowTexts()).toEqual([`tidy the docs |  | ${copy.askPlacing}`]));
    expect(field().value).toBe("");
    expect(screen.getByRole("button", { name: copy.askStopPlacing })).toBeTruthy();
    answer({ ...placingAsk(), submission: "x" });
    await waitFor(() => expect(calls(app, "ask.send")).toHaveLength(1));
    await waitFor(() => expect(document.querySelectorAll(".ask-row")).toHaveLength(1));
    expect(input()).not.toBeNull();
  });

  it("u8047b_the_x_stops_placing_and_restores_the_exact_text", async () => {
    const { app } = await mountOpen();

    app.handlers["ask.send"] = request => withSubmission(ask("a1", 1, [{ ...placing, text: request.text }]), request.submission);
    app.handlers["ask.pick"] = request => ({ ...placingAsk(), parts: [{ ...placing, state: "dropped" }], id: request.id });
    type("tidy\nthe docs");
    press("Enter", {}, field());
    await waitFor(() => expect(document.querySelectorAll(".ask-row")).toHaveLength(1));
    await waitFor(() => expect(screen.getByRole("button", { name: copy.askStopPlacing }).getAttribute("aria-disabled")).toBeNull());
    fireEvent.click(screen.getByRole("button", { name: copy.askStopPlacing }));

    await waitFor(() => expect(field().value).toBe("tidy\nthe docs"));
    expect(calls(app, "ask.pick")).toEqual([expect.objectContaining({ params: { id: "a1", part: 0, target: { kind: "drop" } } })]);
    expect(document.querySelector(".ask-row")).toBeNull();
    expect(document.activeElement).toBe(input());
    expect(field().selectionStart).toBe(field().value.length);
  });

  it("u8047c_esc_hides_with_no_stop_call", async () => {
    const { app } = await mountOpen();

    await sendPlacing();
    press("Escape", {}, field());
    await waitFor(() => expect(input()).toBeNull());
    expect(calls(app, "ask.pick")).toEqual([]);
  });

  it("u8047c_the_shortcut_shows_the_placing_row_again", async () => {
    await mountOpen();
    await sendPlacing();
    press("Escape", {}, field());
    await waitFor(() => expect(input()).toBeNull());
    await openAsk();
    await waitFor(() => expect(rowTexts()).toEqual([`tidy the docs |  | ${copy.askPlacing}`]));
  });

  it("u8047d_a_placed_event_shows_one_toast_whose_click_selects_the_project_and_door", async () => {
    const { app, connected } = await mountOpen();

    await sendPlacing();
    app.emit(event({ name: "ask.changed", data: { ask: routed() } }));
    app.emit(event({ name: "ask.changed", data: { ask: routed() } }));

    const toast = await screen.findByRole("button", { name: /Placed in p \/ docs/ });

    expect(screen.getAllByText(copy.askPlaced("p", "docs"))).toHaveLength(1);
    expect(connected.rail.selected()).toBeNull();
    fireEvent.click(toast);
    await waitFor(() => expect(connected.rail.selected()).toBe("docs"));
  });

  it("u8047d_the_bar_closes_when_placement_ends", async () => {
    const { app } = await mountOpen();

    await sendPlacing();
    app.emit(event({ name: "ask.changed", data: { ask: routed() } }));
    await waitFor(() => expect(input()).toBeNull());
  });

  it("u8047d_an_unclear_part_toasts_needs_your_pick", async () => {
    const { app } = await mountOpen();

    await sendPlacing();
    app.emit(event({ name: "ask.changed", data: { ask: ask("a1", 1, [{ ...placing, placement: { kind: "unclear", question: "Which?", candidates: ["docs"] }, state: "waiting" }]) } }));
    const toast = await screen.findByRole("button", { name: new RegExp(copy.askWaiting) });

    fireEvent.click(toast);
    await waitFor(() => expect(input()).not.toBeNull());
  });
});
