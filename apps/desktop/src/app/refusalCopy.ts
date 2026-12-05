import { refusalWords } from "./copy";

export type RefusalAction = "choose" | "land-or-discard" | "discard" | "remove-by-hand" | "retry" | "retry-when-remote-answers";

export type RefusalCopy = { text: string; action: RefusalAction; details: string | null };

const CODE = /^(worktree_missing|worktree_branch_missing|worktree_mismatched|worktree_detached|worktree_unregistered|worktree_unlanded|worktree_dirty|worktree_failed|no_worktree|remote_unreachable|removal_needs_choice)\b[:\s]*(.*)$/s;

const CODED = /^[a-z]+(_[a-z]+)+(:|\s|$)/;

const GENERIC: RefusalCopy = { text: refusalWords.generic, action: "retry", details: null };

type Rule = { text: (rest: string) => string; action: RefusalAction; keepsDetails?: true };

const count = (rest: string, word: string): number => Number(new RegExp(`\\b${word} (\\d+)`).exec(rest)?.[1] ?? 0);

const RULES = new Map<string, Rule>(Object.entries({
  worktree_unlanded: { text: rest => refusalWords.unlanded(count(rest, "dirty"), count(rest, "ahead")), action: "land-or-discard" },
  removal_needs_choice: { text: () => refusalWords.needsChoice, action: "choose" },
  worktree_dirty: { text: () => refusalWords.dirty, action: "land-or-discard" },
  worktree_missing: { text: () => refusalWords.missing, action: "discard" },
  worktree_branch_missing: { text: () => refusalWords.branchMissing, action: "remove-by-hand" },
  worktree_mismatched: { text: () => refusalWords.mismatched, action: "remove-by-hand" },
  worktree_detached: { text: () => refusalWords.detached, action: "remove-by-hand" },
  worktree_unregistered: { text: () => refusalWords.unregistered, action: "remove-by-hand" },
  worktree_failed: { text: () => refusalWords.failed, action: "retry", keepsDetails: true },
  no_worktree: { text: () => refusalWords.noWorktree, action: "retry" },
  remote_unreachable: { text: () => refusalWords.unreachable, action: "retry-when-remote-answers", keepsDetails: true },
} satisfies Record<string, Rule>));

/** G16: the one function from a Daemon refusal to App copy; a code or field list never shows, and an unknown code reads as the generic line. */
export const refusalCopy = (message: string): RefusalCopy => {
  const found = CODE.exec(message);
  const rule = RULES.get(found?.[1] ?? "");

  if (found === null || rule === undefined) return GENERIC;
  const rest = found[2] ?? "";

  return { text: rule.text(rest), action: rule.action, details: rule.keepsDetails === true && rest !== "" ? rest : null };
};

/** G16: the headline of `error`: plain words for a coded refusal, the message otherwise; git's cause stays in `failureDetails`. */
export const plainFailure = (error: Error): string => CODED.test(error.message) ? refusalCopy(error.message).text : error.message;

/** G16: git's cause for a coded refusal that keeps one, for a surface that draws it as a closed Details disclosure. */
export const failureDetails = (error: Error): string | null => CODED.test(error.message) ? refusalCopy(error.message).details : null;

/** G17: whether `error` is a refusal whose resolution is to Land or Discard the Agent's work. */
export const isUnlanded = (error: Error): boolean => CODED.test(error.message) && refusalCopy(error.message).action === "land-or-discard";

/** G5: a refusal whose answer is a choice the user has not been asked yet: land or discard the work, or confirm what the removal stops. */
export const asksChoice = (error: Error): boolean => isUnlanded(error) || (CODED.test(error.message) && refusalCopy(error.message).action === "choose");
