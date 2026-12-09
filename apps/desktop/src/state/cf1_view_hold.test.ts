import { afterEach, expect, it, vi } from "vitest";
import { firstScreenDrawn, holdThenCut, mountDeferred, unmountDeferred, viewOpening } from "./viewHold";

afterEach(() => { Reflect.deleteProperty(document, "startViewTransition"); vi.useRealTimers(); });

const transitions = () => {
  const settled: Promise<void>[] = [];

  Object.defineProperty(document, "startViewTransition", { configurable: true, value: (update: () => Promise<void>) => {
    settled.push(update());

    return { skipTransition: () => {} };
  } });

  return settled;
};

it("cf1a_the_hold_cuts_when_the_first_screen_draws_or_at_150_ms", async () => {
  vi.useFakeTimers();

  const settled = transitions();
  const applied = vi.fn();
  let done = false;

  holdThenCut(applied);
  void settled[0]?.then(() => { done = true; });
  await vi.advanceTimersByTimeAsync(0);
  expect(applied).toHaveBeenCalledOnce();
  await vi.advanceTimersByTimeAsync(149);
  expect(done).toBe(false);
  firstScreenDrawn();
  await vi.advanceTimersByTimeAsync(0);
  expect(done).toBe(true);

  let capped = false;

  holdThenCut(() => {});
  void settled[1]?.then(() => { capped = true; });
  await vi.advanceTimersByTimeAsync(0);
  await vi.advanceTimersByTimeAsync(0);
  await vi.advanceTimersByTimeAsync(148);
  expect(capped).toBe(false);
  await vi.advanceTimersByTimeAsync(5);
  expect(capped).toBe(true);
});

it("cf1e_a_close_cuts_without_waiting_for_a_view", async () => {
  const settled = transitions();

  holdThenCut(() => {}, false);
  await expect(settled[0]).resolves.toBeUndefined();
});

it("cf1e_a_close_runs_its_after_step_in_a_task_after_the_cut", async () => {
  const order: string[] = [];

  holdThenCut(() => order.push("apply"), false, () => order.push("after"));
  expect(order).toEqual(["apply", "after"]);

  const settled = transitions();

  order.length = 0;
  holdThenCut(() => order.push("apply"), false, () => order.push("after"));
  expect(order).toEqual([]);
  await settled[0];
  expect(order).toEqual(["apply"]);
  await new Promise(resolve => setTimeout(resolve));
  expect(order).toEqual(["apply", "after"]);
});

it("r9119c_the_open_marks_its_hold_so_a_covered_terminal_mounts_after_the_cut", async () => {
  vi.useFakeTimers();

  const settled = transitions();

  holdThenCut(() => {});
  await vi.advanceTimersByTimeAsync(1);
  expect(viewOpening()).toBe(true);
  firstScreenDrawn();
  await vi.advanceTimersByTimeAsync(0);
  await settled[0];
  expect(viewOpening()).toBe(false);

  holdThenCut(() => {}, false);
  expect(viewOpening()).toBe(false);
  await vi.advanceTimersByTimeAsync(10);
});

it("cf1f_a_throw_in_apply_leaves_the_screen_live", async () => {
  const settled = transitions();
  const error = vi.fn();

  vi.stubGlobal("reportError", error);
  const boom = new Error("boom");

  holdThenCut(() => { throw boom; });
  await settled[0];
  expect(error).toHaveBeenCalledWith(boom);
  expect(viewOpening()).toBe(false);
  expect(mountDeferred()).toBe(false);
  expect(unmountDeferred()).toBe(false);
  vi.unstubAllGlobals();

  const applied = vi.fn();

  holdThenCut(applied);
  await settled[1];
  expect(applied).toHaveBeenCalledOnce();
});
