import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { isUnlanded, plainFailure } from "../app/refusalCopy";
import { sentFailure } from "../todos/EditableText";

const CODE_LEAK = /worktree_|no_worktree|remote_unreachable|\bdirty \d|\bahead \d/;

const refusal = new Error("worktree_unlanded: dirty 1, ahead 0");

it("g17_every_failure_path_prints_plain_copy: a refused send shows G16's copy", () => {
  expect(sentFailure({ kind: "refused", error: refusal })).not.toMatch(CODE_LEAK);
  expect(plainFailure(refusal)).not.toMatch(CODE_LEAK);
  expect(isUnlanded(refusal)).toBe(true);
  expect(isUnlanded(new Error("boom"))).toBe(false);
});

const PATHS = [
  "todos/bodySaver.ts", "todos/NewWorkstream.tsx", "todos/TodoHeader.tsx", "todos/TodoMeta.tsx", "todos/EditableText.tsx",
  "fork/ForkList.tsx", "fork/ForkSheet.tsx", "bubbles/tab.tsx", "bubbles/close.tsx", "ui/NameField.tsx", "ui/contextMenu.ts", "window/nativeOpen.tsx", "rail/menu/model.ts",
];

it("g17_no_raw_error_message_print", () => {
  for (const path of PATHS) expect(readFileSync(`${process.cwd()}/src/${path}`, "utf8"), path).not.toMatch(/\b(error|thrown)\.message\b/);
});
