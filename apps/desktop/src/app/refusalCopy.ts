export type RefusalAction = "land-or-discard" | "discard" | "remove-by-hand" | "retry" | "retry-when-remote-answers";

export type RefusalCopy = { text: string; action: RefusalAction; details: string | null };

const CODE = /^(worktree_missing|worktree_branch_missing|worktree_mismatched|worktree_detached|worktree_unregistered|worktree_unlanded|worktree_dirty|worktree_failed|no_worktree|remote_unreachable)\b[:\s]*(.*)$/s;

const CODED = /^[a-z]+(_[a-z]+)+(:|\s|$)/;

const inWords = (count: number, noun: string): string => `${count} ${noun}${count === 1 ? "" : "s"}`;

/** G5's `dirty N, ahead M` field list, in words. */
const unlandedWork = (fields: string): string => {
  const dirty = /\bdirty (\d+)/.exec(fields)?.[1];
  const ahead = /\bahead (\d+)/.exec(fields)?.[1];
  const parts = [dirty !== undefined && Number(dirty) > 0 ? `${inWords(Number(dirty), "unsaved change")}` : null, ahead !== undefined && Number(ahead) > 0 ? `${inWords(Number(ahead), "commit")} not landed` : null].filter(part => part !== null);

  return parts.length === 0 ? "unlanded changes or commits" : parts.join(" and ");
};

const GENERIC: RefusalCopy = { text: "That did not work. Retry it.", action: "retry", details: null };

/** G16: the one function from a Daemon refusal to App copy; a code or field list never shows, and an unknown code reads as the generic line. */
export const refusalCopy = (message: string): RefusalCopy => {
  const found = CODE.exec(message);

  if (found === null) return GENERIC;
  const code: string = found[1] ?? "";
  const rest = found[2] ?? "";

  switch (code) {
    case "worktree_unlanded": return { text: `This Agent has ${unlandedWork(rest)}. Land it to keep the work, or Discard it.`, action: "land-or-discard", details: null };
    case "worktree_dirty": return { text: "This Agent's worktree has unsaved changes. Land them or Discard them first.", action: "land-or-discard", details: null };
    case "worktree_missing": return { text: "This Agent's worktree folder is gone. Remove the Agent to clear it.", action: "discard", details: null };
    case "worktree_branch_missing": return { text: "This Agent's branch is gone, so its work cannot be landed. Remove it by hand.", action: "remove-by-hand", details: null };
    case "worktree_mismatched": return { text: "This Agent's worktree is on a different branch than it started on. Check it out again or remove it by hand.", action: "remove-by-hand", details: null };
    case "worktree_detached": return { text: "This Agent's worktree is not on a branch. Put it on a branch or remove it by hand.", action: "remove-by-hand", details: null };
    case "worktree_unregistered": return { text: "Git no longer lists this Agent's worktree. Remove its folder by hand.", action: "remove-by-hand", details: null };
    case "worktree_failed": return { text: "Preparing this Agent's worktree failed. Retry it.", action: "retry", details: rest === "" ? null : rest };
    case "no_worktree": return { text: "This Agent has no worktree to land. Nothing was changed.", action: "retry", details: null };
    default: return { text: "The remote did not answer. Retry when it does.", action: "retry-when-remote-answers", details: rest === "" ? null : rest };
  }
};

/** G16: the text of `error` for a path that shows one line: the plain headline, then git's cause on its own line when the refusal keeps one. */
export const plainFailure = (error: Error): string => {
  if (!CODED.test(error.message)) return error.message;
  const { text, details } = refusalCopy(error.message);

  return details === null ? text : `${text}\n${details}`;
};
