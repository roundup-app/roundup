import { fireEvent, screen, waitFor, within } from "@solidjs/testing-library";
import { expect, it } from "vitest";
import { copy } from "./copy";
import { closeButton, counted, landed, lensGroup, moduleRow, region, setUpView, showing, there } from "./viewHarness";
import { take } from "./noteHarness";

setUpView();

// U8333b: the list starts with its lens tabs; the diff starts with one row.

const FILES = [counted("crates/a/src/x.rs", 3, 1), counted("crates/a/src/y.rs", 2, 0), counted("crates/b/src/z.rs", 4, 2)];

const head = () => there(region().querySelector<HTMLElement>(".module-head"));

const pathRows = () => region().querySelectorAll(".diff-header");

it("u8333b_the_list_starts_with_its_tabs_and_the_viewed_toggle_ends_that_row", async () => {
  await landed(() => ({ files: FILES }));
  await showing("crates/a/src/x.rs");

  const side = there(region().querySelector<HTMLElement>(".changes-side"));
  const bar = there(side.querySelector<HTMLElement>(".changes-bar"));

  expect(side.firstElementChild).toBe(bar);
  expect(bar.contains(lensGroup().getByRole("radio", { name: /^Modules \d+$/ }))).toBe(true);
  expect(within(bar).queryByRole("button", { name: copy.showViewed })).toBeNull();

  fireEvent.keyDown(region(), { key: "v" });
  const toggle = await within(bar).findByRole("button", { name: copy.showViewed });

  expect(bar.contains(toggle)).toBe(true);
  expect(there(bar.querySelector<HTMLElement>("[role=radiogroup]")).compareDocumentPosition(toggle) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(toggle.getAttribute("aria-pressed")).toBe("false");
  expect(region().querySelector('[data-key="m:crates/a"]')).toBeNull();
  fireEvent.click(toggle);
  await waitFor(() => expect(region().querySelector('[data-key="m:crates/a"]')).not.toBeNull());
});

it("u8333b_the_first_row_holds_path_counts_viewed_note_and_close", async () => {
  await landed(() => ({ files: FILES }));
  take(moduleRow("crates/b"));
  await showing("crates/b/src/z.rs");

  const row = within(head());

  expect(head().textContent).toMatch(/\+4.*-2/);
  row.getByRole("button", { name: copy.viewed });
  row.getByRole("button", { name: /^Note on / });
  expect(screen.getAllByRole("button", { name: copy.closeChanges })).toHaveLength(1);
  expect(closeButton()).toBeTruthy();
});

it("u8333b_a_path_row_per_file_shows_only_for_an_item_of_two_files", async () => {
  await landed(() => ({ files: FILES }));
  take(moduleRow("crates/a"));
  await showing("crates/a/src/x.rs");
  await waitFor(() => expect(pathRows().length).toBe(2));
  take(moduleRow("crates/b"));
  await showing("crates/b/src/z.rs");
  await waitFor(() => expect(pathRows().length).toBe(0));
});
