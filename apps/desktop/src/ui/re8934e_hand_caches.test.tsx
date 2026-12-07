import { cleanup, render, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { markRenamed, RenameMark } from "./RenameShell";

afterEach(cleanup);

it("re8934e_a_removed_key_leaves_no_cache_entry", async () => {
  const first = render(() => <RenameMark object="gone" />);
  markRenamed("gone");
  await waitFor(() => expect(document.querySelector("[data-renamed]")).not.toBeNull());
  await new Promise(resolve => setTimeout(resolve, 10));
  first.unmount();

  render(() => <RenameMark object="gone" />);
  await new Promise(resolve => setTimeout(resolve, 10));
  expect(document.querySelector("[data-renamed]")).toBeNull();
});
