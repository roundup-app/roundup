import { expect, it } from "vitest";
import { plainFailure, refusalCopy } from "../app/refusalCopy";

const CODE_LEAK = /worktree_|no_worktree|remote_unreachable|\bdirty \d|\bahead \d/;

it.each([
  ["worktree_missing: /tmp/w", "discard"],
  ["worktree_branch_missing: roundup/agent-1", "remove-by-hand"],
  ["worktree_mismatched: expected a, found b", "remove-by-hand"],
  ["worktree_detached: /tmp/w", "remove-by-hand"],
  ["worktree_unregistered: /tmp/w", "remove-by-hand"],
  ["worktree_unlanded: dirty 1, ahead 0", "land-or-discard"],
  ["worktree_dirty: dirty 2", "land-or-discard"],
  ["worktree_failed: git exploded", "retry"],
  ["no_worktree", "retry"],
  ["remote_unreachable: fatal: could not resolve host", "retry-when-remote-answers"],
] as const)("g16_each_worktree_refusal_maps_to_plain_copy_with_its_action %s", (message, action) => {
  const found = refusalCopy(message);

  expect(found.text).not.toMatch(CODE_LEAK);
  expect(found.action).toBe(action);
  expect(plainFailure(new Error(message))).toBe(found.details === null ? found.text : `${found.text}\n${found.details}`);
});

it("g16_unlanded_counts_read_in_words_and_offer_land_or_discard", () => {
  expect(refusalCopy("worktree_unlanded: dirty 1, ahead 2").text).toBe("This Agent has 1 unsaved change and 2 commits not landed. Land it to keep the work, or Discard it.");
});

it("g16_remote_unreachable_keeps_git_cause_in_details", () => {
  expect(refusalCopy("remote_unreachable: fatal: no route").details).toBe("fatal: no route");
});

it("g16_the_headline_comes_first_and_git_cause_follows_on_its_own_line", () => {
  const [headline, cause] = plainFailure(new Error("remote_unreachable: fatal: no route")).split("\n");

  expect(headline).toBe("The remote did not answer. Retry when it does.");
  expect(cause).toBe("fatal: no route");
});

it("g16_unknown_code_falls_back_to_retry", () => {
  expect(plainFailure(new Error("worktree_exotic: x"))).toBe("That did not work. Retry it.");
  expect(plainFailure(new Error("Cannot remove: stop the process and retry"))).toBe("Cannot remove: stop the process and retry");
});
