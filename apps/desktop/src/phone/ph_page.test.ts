// @vitest-environment jsdom
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";

type Row = { id: string; name: string; label: string; waited_ms: number };

type Listing = {
  projects: { project: string; waiting: Row[]; working: number }[];
  last_answer: null | { name: string; at: number };
};

type Model = {
  state: { view: string; ended: string; answered: boolean };
  listing(next: Listing): void;
  open(id: string): void;
  sent(path: string, body: { name: string } | { text: string }): void;
  ended(message: string): void;
  groups(): { project: string; rows: Row[] }[];
  empty(): boolean;
  working(): { project: string; count: number }[];
  markLabel(): string;
  connection(up: boolean): void;
};

type Input = { key(name: string): boolean; text(text: string): boolean };

const page = resolve(
  process.cwd(),
  "../../crates",
  ["ru", "pd"].join(""),
  "page",
);

// SAFETY: state.js exports createState with this shape; ph3 and ph6 below call it.
const { createState, createOutput } = (await import(/* @vite-ignore */ `${page}/state.js`)) as {
  createState(): Model;
  createOutput(write: (bytes: Uint8Array) => void): { begin(): void; attach(id: string): void; leave(): void; feed(id: string, bytes: Uint8Array): void };
};

// SAFETY: input.js exports createInput and keyRow with these shapes; ph5 below calls them.
const { createInput, keyRow } = (await import(
  /* @vite-ignore */ `${page}/input.js`
)) as {
  createInput(
    send: (path: string, body: { name: string } | { text: string }) => void,
    connected: () => boolean,
  ): Input;
  keyRow(document: Document, input: Input): HTMLElement;
};

// SAFETY: draft.js exports createDraft with this shape; ph7 below calls it.
const { createDraft } = (await import(
  /* @vite-ignore */ `${page}/draft.js`
)) as {
  createDraft(): {
    set(p: string): void;
    pick(p: string): void;
    prompt(): string;
    send(
      start: (project: string, prompt: string) => Promise<void>,
    ): Promise<boolean>;
  };
};

const row = (id: string, waited_ms: number): Row => ({
  id,
  name: id,
  label: "Needs you",
  waited_ms,
});

describe("the Phone page", () => {
  it("ph4_output_that_arrives_before_the_open_reply_is_drawn", () => {
    const drawn: number[][] = [];
    const output = createOutput(bytes => drawn.push([...bytes]));
    output.begin();
    output.feed("t1", Uint8Array.of(1));
    output.feed("other", Uint8Array.of(9));
    output.attach("t1");
    output.feed("t1", Uint8Array.of(2));
    output.feed("other", Uint8Array.of(9));
    expect(drawn).toEqual([[1], [2]]);
    output.leave();
    output.feed("t1", Uint8Array.of(3));
    expect(drawn).toEqual([[1], [2]]);
  });

  it("ph3_lists_needs_you_by_project_longest_wait_first", () => {
    const model = createState();
    model.listing({
      projects: [
        {
          project: "Home",
          waiting: [row("a", 1000), row("b", 9000)],
          working: 0,
        },
      ],
      last_answer: null,
    });
    expect(model.groups().flatMap((g) => g.rows.map((r) => r.id))).toEqual([
      "b",
      "a",
    ]);
  });

  it("ph3_the_empty_view_counts_working_agents_without_hidden_nodes", () => {
    const model = createState();
    model.listing({
      projects: [
        { project: "Home", waiting: [], working: 2 },
        { project: "Idle", waiting: [], working: 0 },
      ],
      last_answer: null,
    });
    expect(model.empty()).toBe(true);
    expect(model.working()).toEqual([{ project: "Home", count: 2 }]);
  });

  it("ph6_after_an_answer_mark_done_becomes_next", () => {
    const model = createState();
    model.open("a");
    expect(model.markLabel()).toBe("Mark done");
    model.sent("/api/key", { name: "Down" });
    model.sent("/api/key", { name: "Tab" });
    expect(model.markLabel()).toBe("Mark done");
    model.sent("/api/key", { name: "Enter" });
    expect(model.markLabel()).toBe("Next");
    model.open("b");
    model.sent("/api/write", { text: "1" });
    expect(model.markLabel()).toBe("Next");
  });

  it("ph5_keys_take_no_focus_and_nothing_queues_while_reconnecting", () => {
    const send = vi.fn();
    let up = true;
    const input = createInput(send, () => up);
    const row = keyRow(document, input);
    document.body.append(row);
    const buttons = [...row.querySelectorAll("button")];
    expect(buttons.length).toBe(8);

    for (const button of buttons) {
      const down = new MouseEvent("mousedown", {
        bubbles: true,
        cancelable: true,
      });

      button.dispatchEvent(down);
      expect(down.defaultPrevented).toBe(true);
      expect(button.tabIndex).toBe(-1);
    }

    const [esc, tab] = buttons;
    esc?.click();
    expect(send).toHaveBeenCalledWith("/api/key", { name: "Esc" });
    up = false;
    tab?.click();
    input.text("hello");
    up = true;
    input.text("again");
    expect(send).toHaveBeenCalledTimes(2);
    expect(send).toHaveBeenLastCalledWith("/api/write", { text: "again" });
  });

  it("ph5_each_key_sends_its_bytes_on_a_touch_tap_and_a_click_once", () => {
    const send = vi.fn();

    const row = keyRow(
      document,
      createInput(send, () => true),
    );

    document.body.append(row);

    const enter = row.querySelector<HTMLButtonElement>(
      'button[aria-label="Enter"]',
    );

    // iOS Safari: a prevented touchstart cancels the click, so a touch tap sends on touchend alone.
    const start = new Event("touchstart", { bubbles: true, cancelable: true });
    enter?.dispatchEvent(start);
    expect(start.defaultPrevented).toBe(true);
    enter?.dispatchEvent(
      new Event("touchend", { bubbles: true, cancelable: true }),
    );
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith("/api/key", { name: "Enter" });

    send.mockClear();
    enter?.click();
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("ph7_a_draft_survives_closing_the_sheet", async () => {
    const draft = createDraft();
    draft.pick("Home");
    draft.set("fix the build");
    expect(draft.prompt()).toBe("fix the build");
    const failing = vi.fn().mockRejectedValue(new Error("down"));
    await expect(draft.send(failing)).rejects.toThrow();
    expect(draft.prompt()).toBe("fix the build");
    const start = vi.fn().mockResolvedValue(undefined);
    await draft.send(start);
    expect(start).toHaveBeenCalledWith("Home", "fix the build");
    expect(draft.prompt()).toBe("");
  });
});
