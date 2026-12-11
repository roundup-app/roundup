import { cleanup, fireEvent, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { RailNode } from "@contracts/agent/RailNode";
import type { CurrentPanel } from "@contracts/extension/CurrentPanel";
import { mountCentre } from "../testing/centreFixture";
import { agent } from "../testing/nodes";

afterEach(cleanup);

const extension: RailNode = { id: "ext:/hum", name: "hum", parent: null, order: 0, kind: "extension", state: "running", health: null, panel: true };

const shown: CurrentPanel = {
  dir: "/hum", render: "r1",
  panel: { root: "root", elements: {
    root: { kind: "stack", children: ["lead", "line", "a", "b"] },
    lead: { kind: "heading", text: "Nothing needs you.", tone: "text" },
    line: { kind: "sentence", parts: [{ text: "Running " }, { text: "#2", link: "b" }, { text: " at checking" }] },
    a: { kind: "wait-row", icon: "circle-check", title: "#1 Landed one", chip: "a-chip", tone: "pass", children: ["a-bar"] },
    b: { kind: "wait-row", icon: "loader-circle", title: "#2 Running two", chip: "b-chip", tone: "neutral", children: ["b-bar"] },
    "a-chip": { kind: "chip", text: "landed", tone: "neutral" },
    "b-chip": { kind: "chip", text: "checking", tone: "neutral" },
    "a-bar": { kind: "action-bar", default: "a-open", children: ["a-open", "a-note"] },
    "a-open": { kind: "button", label: "Open Agent", action: { name: "open", args: {}, open: { agent: "a1" } } },
    "a-note": { kind: "button", label: "Write a note", icon: "square-pen", action: { name: "ask", args: {}, ask: { item: "1" } } },
    "b-bar": { kind: "action-bar", default: "b-note", children: ["b-note"] },
    "b-note": { kind: "button", label: "Write a note", icon: "square-pen", action: { name: "ask", args: {}, ask: { item: "2" } } },
  } },
};

const mount = () => mountCentre([extension, agent("a1", "idle", "", { parent: null })], { select: extension.id, prepare: app => { app.handlers["panel.read"] = () => shown; app.handlers["panel.click"] = () => null; } });

const panel = (): HTMLElement => {
  const found = document.querySelector<HTMLElement>(".extension-panel");

  if (!found) throw new Error("no panel");

  return found;
};

const clicks = (app: { calls: { method: string }[] }) => app.calls.filter(call => call.method === "panel.click");

it("u8082_a_link_chooses_its_row_and_sends_no_click", async () => {
  const { app } = await mount();

  await screen.findByText("Nothing needs you.");
  expect(screen.getByRole("option", { name: /#1/ }).getAttribute("aria-selected")).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "#2" }));
  await waitFor(() => expect(screen.getByRole("option", { name: /#2/ }).getAttribute("aria-selected")).toBe("true"));
  expect(clicks(app)).toHaveLength(0);
});

it("u8082_a_button_open_action_opens_the_agent_view_and_sends_no_click", async () => {
  const { app, connected } = await mount();

  fireEvent.click(await screen.findByRole("button", { name: "Open Agent" }));
  expect(connected.rail.selected()).toBe("a1");
  expect(clicks(app)).toHaveLength(0);
});

it("u8082_enter_on_a_row_with_no_default_does_nothing", async () => {
  const { app, connected } = await mount();

  await screen.findByText("Nothing needs you.");
  fireEvent.click(screen.getByRole("button", { name: "#2" }));
  panel().focus();
  fireEvent.keyDown(panel(), { key: "Enter", code: "Enter" });
  expect(connected.rail.selected()).not.toBe("a1");
  expect(clicks(app)).toHaveLength(0);
  fireEvent.keyDown(panel(), { key: "ArrowUp", code: "ArrowUp" });
  await waitFor(() => expect(screen.getByRole("option", { name: /#1/ }).getAttribute("aria-selected")).toBe("true"));
  fireEvent.keyDown(panel(), { key: "Enter", code: "Enter" });
  await waitFor(() => expect(connected.rail.selected()).toBe("a1"));
  expect(clicks(app)).toHaveLength(0);
});

it("u8082_the_row_draws_its_chip_text", async () => {
  await mount();

  await screen.findByText("landed");
  expect([...document.querySelectorAll(".panel-wait .panel-chip")].map(chip => chip.textContent)).toEqual(["landed", "checking"]);
});
