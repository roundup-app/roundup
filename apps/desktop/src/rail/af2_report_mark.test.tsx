import { cleanup, fireEvent, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { requested, takeRequest } from "../feedback/request";
import { agent } from "../testing/nodes";
import { mountRail, rowOf } from "./railFixture";

afterEach(() => {
  cleanup();
  takeRequest();
});

const mountDrafted = () => mountRail([
  { ...agent("a", "working", "go", { name: "alpha" }), feedback_draft: true },
  agent("b", "working", "go", { name: "beta" }),
]);

it("af2_the_mark_is_a_button_that_asks_for_the_dialog_and_every_row_keeps_its_slot", async () => {
  await mountDrafted();

  const mark = await within(rowOf("alpha")).findByRole("button", { name: "Report drafted" });

  expect(within(rowOf("beta")).queryAllByRole("button", { name: "Report drafted" }).length).toBe(0);
  expect(rowOf("alpha").querySelector('[data-slot="report"]')).not.toBeNull();
  expect(rowOf("beta").querySelector('[data-slot="report"]')).not.toBeNull();
  expect(requested()).toBeNull();
  fireEvent.click(mark);
  await waitFor(() => expect(requested()?.seed).toEqual({ kind: "draft", agent: "a" }));
});
