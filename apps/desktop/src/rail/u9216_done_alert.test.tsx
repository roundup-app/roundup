import { cleanup } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { appSettings } from "../settings/preferences";
import { agent } from "../testing/nodes";
import { mountToasts, status } from "../toasts/toastFixture";

const engines = ["claude-code", "codex", "opencode", "agy"];

const settle = async () => {
  await vi.advanceTimersByTimeAsync(0);
  await vi.advanceTimersToNextFrame();
};

beforeEach(() => vi.useFakeTimers());

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  localStorage.clear();
});

describe("u9216 a turn's end raises a Done Alert on every Engine", () => {
  it("u9216_a_fresh_app_has_done_alert_on", () => {
    expect(appSettings().stateAlerts.done).toEqual({ alert: true, sound: false, badge: false });
    expect(appSettings().stateAlerts.working).toEqual({ alert: false, sound: false, badge: false });
  });

  it.each(engines)("u9216_a_turn_end_on_each_engine_raises_one_done_alert_within_two_seconds (%s)", async (engine) => {
    const { app } = await mountToasts([agent("a", "working", "x", { name: "scout", engine })], { front: false });

    await vi.advanceTimersByTimeAsync(1900);
    app.emit(status("a", "idle"));
    await settle();

    expect(app.stateAlerts).toEqual([{ agent: "a", title: "scout", body: "Done", alert: true, sound: false }]);
  });

  it("u9216_idle_from_any_kind_but_working_and_a_load_raise_nothing", async () => {
    const { app } = await mountToasts([agent("a", "idle", "x", { name: "scout" }), agent("b", "blocked", "x", { name: "mason" })], { front: false });

    app.emit(status("a", "idle"));
    app.emit(status("b", "idle"));
    await settle();
    app.emit(status("b", "idle"));
    await settle();

    expect(app.stateAlerts).toEqual([]);
  });

  it("u9216_the_guards_of_u5232d_and_a_quiet_level_still_hold", async () => {
    const { app } = await mountToasts([
      agent("a", "working", "x", { name: "scout" }),
      agent("b", "working", "x", { name: "mason", alert_level: "quiet" }),
    ], { front: false });

    app.emit(status("a", "idle"));
    app.emit(status("b", "idle"));
    await settle();
    app.emit(status("a", "working"));
    await vi.advanceTimersByTimeAsync(2000);
    app.emit(status("a", "idle"));
    await settle();

    expect(app.stateAlerts.map(each => each.agent)).toEqual(["a"]);
  });
});
