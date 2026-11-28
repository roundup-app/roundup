import { flush } from "solid-js";
import { afterEach, expect, it } from "vitest";
import { clearRenameMark, renamedObject } from "./renameMark";
import { markUserRename } from "./RenameShell";

afterEach(clearRenameMark);

it("u8132e_reduced_motion_shows_no_scale_and_no_highlight", () => {
  markUserRename("pad:a", true);
  flush();
  expect(renamedObject()).toBeNull();

  markUserRename("pad:a", false);
  flush();
  expect(renamedObject()).toBe("pad:a");
});
