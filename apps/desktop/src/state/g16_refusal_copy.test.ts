import { expect, it } from "vitest";
import { failureDetails, plainFailure, refusalCopy } from "../app/refusalCopy";

const CODE_LEAK = /worktree_|no_worktree|remote_unreachable|\bdirty \d|\bahead \d/;

it.each([
  ["worktree_missing: /tmp/w", "retry"],
  ["worktree_branch_missing: roundup/agent-1", "retry"],
  ["worktree_mismatched: expected a, found b", "retry"],
  ["worktree_detached: /tmp/w", "retry"],
  ["worktree_unregistered: /tmp/w", "retry"],
  ["worktree_failed: git exploded", "retry"],
  ["no_worktree", "retry"],
  ["remote_unreachable: fatal: could not resolve host", "retry-when-remote-answers"],
] as const)("g16_each_worktree_refusal_maps_to_plain_copy_with_its_action %s", (message, action) => {
  const found = refusalCopy(message);

  expect(found.text).not.toMatch(CODE_LEAK);
  expect(found.action).toBe(action);
  expect(plainFailure(new Error(message))).toBe(found.text);
});

it("g16_remote_unreachable_keeps_git_cause_in_details", () => {
  expect(refusalCopy("remote_unreachable: fatal: no route").details).toBe("fatal: no route");
});

it("g16_the_headline_is_one_line_and_git_cause_is_its_own_field", () => {
  const error = new Error("remote_unreachable: fatal: no route");

  expect(plainFailure(error)).toBe("The remote did not answer. Retry when it does.");
  expect(failureDetails(error)).toBe("fatal: no route");
});

it("g16_unknown_code_falls_back_to_retry", () => {
  expect(plainFailure(new Error("worktree_exotic: x"))).toBe("That did not work. Retry it.");
  expect(plainFailure(new Error("Cannot remove: stop the process and retry"))).toBe("Cannot remove: stop the process and retry");
});
