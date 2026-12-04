import { refusalWords } from "./copy";

export type RefusalAction = "land-or-discard" | "discard" | "remove-by-hand" | "retry" | "retry-when-remote-answers";

export type RefusalCopy = { text: string; action: RefusalAction; details: string | null };

const CODE = /^(worktree_missing|worktree_branch_missing|worktree_mismatched|worktree_detached|worktree_unregistered|worktree_unlanded|worktree_dirty|worktree_failed|no_worktree|remote_unreachable)\b[:\s]*(.*)$/s;

const CODED = /^[a-z]+(_[a-z]+)+(:|\s|$)/;

const GENERIC: RefusalCopy = { text: refusalWords.generic, action: "retry", details: null };

/** G16: the one function from a Daemon refusal to App copy; a code or field list never shows, and an unknown code reads as the generic line. */
export const refusalCopy = (message: string): RefusalCopy => {
  const found = CODE.exec(message);

  if (found === null) return GENERIC;
  const code: string = found[1] ?? "";
  const rest = found[2] ?? "";

  switch (code) {
    case "worktree_unlanded": return { text: refusalWords.unlanded(Number(/\bdirty (\d+)/.exec(rest)?.[1] ?? 0), Number(/\bahead (\d+)/.exec(rest)?.[1] ?? 0)), action: "land-or-discard", details: null };
    case "worktree_dirty": return { text: refusalWords.dirty, action: "land-or-discard", details: null };
    case "worktree_missing": return { text: refusalWords.missing, action: "discard", details: null };
    case "worktree_branch_missing": return { text: refusalWords.branchMissing, action: "remove-by-hand", details: null };
    case "worktree_mismatched": return { text: refusalWords.mismatched, action: "remove-by-hand", details: null };
    case "worktree_detached": return { text: refusalWords.detached, action: "remove-by-hand", details: null };
    case "worktree_unregistered": return { text: refusalWords.unregistered, action: "remove-by-hand", details: null };
    case "worktree_failed": return { text: refusalWords.failed, action: "retry", details: rest === "" ? null : rest };
    case "no_worktree": return { text: refusalWords.noWorktree, action: "retry", details: null };
    default: return { text: refusalWords.unreachable, action: "retry-when-remote-answers", details: rest === "" ? null : rest };
  }
};

/** G16: the headline of `error`: plain words for a coded refusal, the message otherwise; git's cause stays in `failureDetails`. */
export const plainFailure = (error: Error): string => CODED.test(error.message) ? refusalCopy(error.message).text : error.message;

/** G16: git's cause for a coded refusal that keeps one, for a surface that draws it as a closed Details disclosure. */
export const failureDetails = (error: Error): string | null => CODED.test(error.message) ? refusalCopy(error.message).details : null;
