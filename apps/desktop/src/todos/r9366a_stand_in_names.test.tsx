import { cleanup, fireEvent, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it, vi } from "vitest";
import { stubDialogLayout } from "../shelf/bulkQuestionHarness";
import { mountTodos, todo } from "./testHarness";

afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

stubDialogLayout();

it("r9366a_each_stand_in_is_replaced_by_a_trigger_of_the_same_name", async () => {
  await mountTodos([todo(1), todo(2, { blockers: [3] }), todo(3)]);
  const row = await screen.findByRole("button", { name: "Idle #1 todo 1" });
  const frames = new Map<number, FrameRequestCallback>();
  let next = 0;
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => { frames.set(++next, callback);

 return next; });
  vi.stubGlobal("cancelAnimationFrame", (id: number) => { frames.delete(id); });
  row.focus();
  fireEvent.keyDown(row, { key: "Enter", code: "Enter" });

  const panel = await screen.findByRole("complementary", { name: "Drawer" });
  const named = () => within(panel).queryAllByRole("button", { hidden: true }).filter(button => button.getAttribute("aria-hidden") === "true");
  await waitFor(() => expect(named().length).toBe(4));
  const names = named().map(button => button.getAttribute("aria-label") ?? "");

  expect(names).toEqual(expect.arrayContaining(["More actions", "Priority"]));

  for (const callback of [...frames.values()]) callback(0);
  await waitFor(() => expect(named()).toEqual([]));

  for (const name of names) expect(within(panel).getAllByRole("button", { name })).toHaveLength(1);
});
