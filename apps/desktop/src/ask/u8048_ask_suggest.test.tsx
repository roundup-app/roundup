import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { flush } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
import type { Ask } from "@contracts/ask/Ask";
import { ask, input as maybeInput, mountAskBar, openAsk, press } from "./askFixture";
import { copy } from "./copy";

afterEach(cleanup);

const input = () => {
  const el = maybeInput();

  if (!el) throw new Error("ask field is not open");

  return el;
};

const earlier = (id: string, at: number, text: string): Ask => ask(id, at, [{ text, placement: { kind: "unclear", question: "", candidates: [] }, state: "dropped" }]);

const open = async (asks: Ask[] = [], guess: (() => { text: string | null }) | null = () => ({ text: null })) => {
  const mounted = await mountAskBar(asks);

  if (guess) mounted.app.handlers["ask.guess"] = guess;
  await openAsk();
  await waitFor(() => expect(mounted.connected.asks.loadState()).toBe("ready"));

  return mounted;
};

const type = (text: string) => {
  fireEvent.input(input(), { target: { value: text } });
  flush();
};

const ghostText = () => document.querySelector(".ask-ghost")?.textContent ?? null;

const tabMark = () => document.querySelector(".ask-tab-mark");

const sent = (app: { calls: { method: string; params: unknown }[] }) => app.calls.filter(call => call.method === "ask.send");

const guesses = (app: { calls: { method: string }[] }) => app.calls.filter(call => call.method === "ask.guess").length;

describe("u8048a earlier Asks complete the typed start", () => {
  it("u8048a_the_start_of_an_earlier_ask_shows_its_rest", async () => {
    const full = "fix the login bug in the Rail spec";
    await open([earlier("a", 1, full)]);
    type("Fix the lo");
    await waitFor(() => expect(ghostText()).toBe(full.slice("Fix the lo".length)));
  });

  it("u8048a_the_newest_match_wins", async () => {
    const newest = "fix the logout path";
    await open([earlier("old", 1, "fix the login bug"), earlier("new", 2, newest)]);
    type("fix the lo");
    await waitFor(() => expect(ghostText()).toBe(newest.slice("fix the lo".length)));
  });

  it("u8048a_no_ghost_for_a_token_or_a_caret_before_the_end", async () => {
    const full = "fix the login bug";
    await open([earlier("a", 1, full), earlier("b", 2, "tell @lead hi")]);
    type("fix the login bug");
    expect(ghostText()).toBeNull();
    type("tell @le");
    expect(ghostText()).toBeNull();
    type("fix the");
    await waitFor(() => expect(ghostText()).toBe(full.slice("fix the".length)));
    input().setSelectionRange(2, 2);
    fireEvent.keyUp(input());
    await waitFor(() => expect(ghostText()).toBeNull());
  });

  it("u8048a_enter_sends_only_the_typed_text", async () => {
    const { app } = await open([earlier("a", 1, "fix the login bug")]);
    input().focus();
    type("fix the lo");
    await waitFor(() => expect(ghostText()).not.toBeNull());
    press("Enter", {}, input());
    await waitFor(() => expect(sent(app)).toHaveLength(1));
    expect(sent(app)[0]?.params).toEqual({ text: "fix the lo" });
  });
});

describe("u8048b the empty field shows a guess", () => {
  it("u8048b_the_guess_replaces_the_placeholder", async () => {
    await open([], () => ({ text: "Review PR 8026's header sketch" }));
    await waitFor(() => expect(input().placeholder).toBe("Review PR 8026's header sketch"));
    expect(tabMark()?.textContent).toBe(copy.askTabKey);
  });

  it("u8048b_a_failed_guess_shows_the_placeholder", async () => {
    await open([], () => { throw new Error("no claude"); });
    await waitFor(() => expect(input()).not.toBeNull());
    expect(input().placeholder).toBe(copy.askBarPlaceholder);
    expect(tabMark()).toBeNull();
  });

  it("u8048b_typing_drops_the_guess", async () => {
    await open([], () => ({ text: "Review PR 8026's header sketch" }));
    await waitFor(() => expect(tabMark()).not.toBeNull());
    type("a");
    expect(tabMark()).toBeNull();
    type("");
    expect(input().placeholder).toBe(copy.askBarPlaceholder);
  });

  it("u8048b_enter_on_a_guess_sends_nothing", async () => {
    const { app } = await open([], () => ({ text: "Review PR 8026's header sketch" }));
    await waitFor(() => expect(tabMark()).not.toBeNull());
    input().focus();
    press("Enter", {}, input());
    await new Promise(resolve => setTimeout(resolve, 50));
    expect(sent(app)).toHaveLength(0);
  });

  it("u8048b_one_guess_call_per_open_with_an_empty_field", async () => {
    const { app } = await open([]);
    await waitFor(() => expect(guesses(app)).toBe(1));
    press("/", { metaKey: true }, input());
    await waitFor(() => expect(input()).toBeNull());
    await openAsk();
    await waitFor(() => expect(guesses(app)).toBe(2));
  });

  it("u8048b_no_guess_call_while_typing_or_with_a_draft", async () => {
    const { app } = await open([]);
    await waitFor(() => expect(guesses(app)).toBe(1));
    type("a");
    type("ab");
    expect(guesses(app)).toBe(1);
    press("/", { metaKey: true }, input());
    await waitFor(() => expect(input()).toBeNull());
    await openAsk();
    expect(input().value).toBe("ab");
    await new Promise(resolve => setTimeout(resolve, 50));
    expect(guesses(app)).toBe(1);
  });
});

describe("u8048c Tab takes the ghost", () => {
  it("u8048c_tab_takes_the_ghost", async () => {
    const { app } = await open([earlier("a", 1, "fix the login bug")]);
    input().focus();
    type("fix the lo");
    await waitFor(() => expect(ghostText()).not.toBeNull());
    const event = press("Tab", {}, input());
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => expect(input().value).toBe("fix the login bug"));
    expect(input().selectionStart).toBe("fix the login bug".length);
    expect(ghostText()).toBeNull();
    expect(sent(app)).toHaveLength(0);
  });

  it("u8048c_tab_takes_the_guess", async () => {
    await open([], () => ({ text: "Review PR 8026's header sketch" }));
    await waitFor(() => expect(tabMark()).not.toBeNull());
    input().focus();
    press("Tab", {}, input());
    await waitFor(() => expect(input().value).toBe("Review PR 8026's header sketch"));
    expect(tabMark()).toBeNull();
  });

  it("u8048c_tab_with_a_list_open_picks_the_row", async () => {
    await open([earlier("a", 1, "tell @lead hi")]);
    input().focus();
    type("tell @le");
    await screen.findByRole("listbox");
    press("Tab", {}, input());
    await waitFor(() => expect(input().value).toBe("tell @lead "));
  });
});
