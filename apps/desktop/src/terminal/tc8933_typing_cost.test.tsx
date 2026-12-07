import { flush } from "solid-js";
import { cleanup } from "@solidjs/testing-library";
import { afterEach, expect, it, vi } from "vitest";
import * as xterm from "@xterm/xterm";
import { createXtermEmulators } from "./emulator";
import { callsTo, mountPane } from "./paneHarness";
import { info, terminal } from "../testing/nodes";

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const need = <T,>(value: T | undefined): T => {
  if (value === undefined) throw new Error("missing");

  return value;
};

const blurActive = (): void => {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
};

const ciAgent = (id: string) => terminal(id, { place: { type: "github-ci", repo: "o/r", run: "1", branch: "b" } });

const spyOnLayout = () => {
  const reads: { mock: { calls: unknown[] } }[] = [
    vi.spyOn(window, "getComputedStyle"),
    vi.spyOn(Element.prototype, "getBoundingClientRect"),
  ];

  for (const name of ["clientWidth", "clientHeight", "clientTop", "clientLeft", "offsetWidth", "offsetHeight", "offsetTop", "offsetLeft"] as const) {
    const get = vi.fn(() => 0);

    Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get });
    reads.push(get);
  }

  return () => reads.reduce((sum, spy) => sum + spy.mock.calls.length, 0);
};

it("tc8933a_a_key_reads_no_layout_and_keeps_the_focus_gate", async () => {
  const { app, connected, emulators } = await mountPane([terminal("a"), terminal("b")], [info("t-a"), info("t-b")]);

  connected.rail.select("a");
  flush();
  const shown = need(emulators.get("t-a"));

  shown.focus();
  const layoutReads = spyOnLayout();

  for (let key = 0; key < 100; key++) shown.type(Uint8Array.of(97));
  expect(layoutReads()).toBe(0);
  expect(callsTo(app, "terminal.write").length).toBeGreaterThan(0);

  const before = callsTo(app, "terminal.write").length;

  blurActive();
  shown.type(Uint8Array.of(98));
  expect(callsTo(app, "terminal.write").length).toBe(before);
});

it("tc8933b_the_read_only_mark_and_gate_read_no_layout", async () => {
  const { app, connected, emulators, container } = await mountPane([ciAgent("ci"), terminal("b")], [info("t-ci"), info("t-b")]);
  const layoutReads = spyOnLayout();

  connected.rail.select("ci");
  flush();
  expect(container.querySelector(".pane-read-only")).not.toBeNull();
  need(emulators.get("t-ci")).focus();
  need(emulators.get("t-ci")).type(Uint8Array.of(97));
  blurActive();
  connected.rail.select("b");
  flush();
  expect(container.querySelector(".pane-read-only")).toBeNull();
  need(emulators.get("t-b")).focus();
  need(emulators.get("t-b")).type(Uint8Array.of(97));
  expect(callsTo(app, "terminal.write")).toEqual([{ id: "t-b", data: "YQ==" }]);
  expect(layoutReads()).toBe(0);
});

it("tc8933c_an_ascii_line_gets_no_joiner_ranges", () => {
  const spy = vi.spyOn(xterm, "Terminal");
  const emulator = createXtermEmulators(undefined, () => ({ activate() {}, dispose() {}, onContextLoss() { return { dispose() {} }; } }))("t-join");
  const real = need(spy.mock.instances[0]);

  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {} }));
  const registered = vi.spyOn(real, "registerCharacterJoiner");

  try {
    emulator.show(document.body.appendChild(document.createElement("div")), false);
    const join = need(registered.mock.calls.at(-1))[0];
    const first = join("plain ascii line");

    expect(first).toEqual([]);
    expect(join("another one")).toBe(first);
    expect(join("abc عامل xyz")).toEqual([[4, 8]]);
  } finally {
    emulator.dispose();
  }
});
