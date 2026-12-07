import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createRoot } from "solid-js";
import { createScreens } from "./screens";
import { connectFakeProject, fakeEmulators } from "./paneHarness";
import { removeLeftoverScrollback, restoreScrollback } from "./scrollback";
import { storageIdle, useBrowserStorage } from "../state/storage";
import { toBase64 } from "./base64";
import { info, node } from "../testing/nodes";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame"] });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("u8896a_output_into_a_full_terminal_writes_no_scrollback_record", async () => {
  const { app, connected } = await connectFakeProject([node("a")], [info("t-a")]);
  const { factory } = fakeEmulators();
  const serialize = vi.fn(() => ({ cols: 80, rows: 24, data: "x\n".repeat(10_000) }));
  const screens = createRoot(() => createScreens(connected, id => ({ ...factory(id), serialize })));
  const set = vi.spyOn(Storage.prototype, "setItem");
  const get = vi.spyOn(Storage.prototype, "getItem");
  const scrollbackReads = () => get.mock.calls.filter(([key]) => key.startsWith("roundup:terminal-scrollback")).length;

  screens.show("t-a", document.createElement("div"));
  await vi.advanceTimersByTimeAsync(50);

  for (let chunk = 0; chunk < 100; chunk++) app.emitOutput("t-a", "y".repeat(1024));

  await vi.advanceTimersByTimeAsync(5000);
  screens.dispose();

  expect([set.mock.calls.filter(([key]) => key.startsWith("roundup:terminal-scrollback")).length, scrollbackReads(), serialize.mock.calls.length]).toEqual([0, 0, 0]);
  connected.stopTerminalScheme();
});

it("u8896b_a_reopened_terminal_restores_from_snapshot_and_catch_up_alone", async () => {
  const { app, connected } = await connectFakeProject([node("a")], [info("t-a")]);
  const written: string[] = [];
  const get = vi.spyOn(Storage.prototype, "getItem");
  const scrollbackReads = () => get.mock.calls.filter(([key]) => key.startsWith("roundup:terminal-scrollback")).length;

  app.handlers["terminal.catchUp"] = () => ({ kind: "contiguous", id: "t-a", incarnation: "inc", from: 5, after: 9, data: toBase64(new TextEncoder().encode("tail")) });

  // SAFETY: only `write` is read on a contiguous answer.
  const emulator = { write: (bytes: Uint8Array) => written.push(new TextDecoder().decode(bytes)) } as never;
  const after = await restoreScrollback(connected, "t-a", "inc", emulator, true, 5, () => true);

  expect([after, written, scrollbackReads()]).toEqual([9, ["tail"], 0]);
  expect(await restoreScrollback(connected, "t-a", "inc", emulator, false, 5, () => true)).toBeNull();
  connected.stopTerminalScheme();
});

it("u8896c_startup_removes_leftover_scrollback_keys_and_no_other_key", async () => {
  vi.useRealTimers();
  const store = new Map<string, string>();

  for (let index = 0; index < 599; index++) store.set(`roundup:terminal-scrollback:/p:inc-${index}`, "{}");
  store.set("roundup:other", "{}");
  store.set("unrelated", "{}");

  const remove = vi.fn((key: string) => store.delete(key));

  useBrowserStorage({
    get length() { return store.size; },
    key: index => [...store.keys()][index] ?? null,
    getItem: key => store.get(key) ?? null,
    setItem: (key, value) => void store.set(key, value),
    removeItem: remove,
    clear: () => store.clear(),
  });

  expect(await removeLeftoverScrollback()).toBeNull();
  await storageIdle();
  expect([...store.keys()]).toEqual(["roundup:other", "unrelated"]);
  expect(remove).toHaveBeenCalledTimes(599);
});
