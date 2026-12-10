import { cleanup, fireEvent, screen, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { mountTodos, todo } from "./testHarness";

afterEach(cleanup);

it("t9432c_empty_fields_render_nothing_on_every_surface", async () => {
  await mountTodos([todo(1)]);
  const row = await screen.findByRole("button", { name: /^Idle #1 / });
  row.focus();
  fireEvent.keyDown(row, { key: "Enter", code: "Enter" });
  const drawer = await screen.findByRole("complementary", { name: "Drawer" });

  for (const surface of [row, drawer]) {
    expect(within(surface).queryByText(/metric|kill/i)).toBeNull();
    expect(within(surface).queryByRole("region", { name: /metric|kill/i })).toBeNull();
    expect(within(surface).queryByRole("textbox", { name: /metric|kill/i })).toBeNull();
  }
});
