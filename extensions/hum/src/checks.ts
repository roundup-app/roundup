import type { PathRule } from "./schema.ts";

const ALL_KINDS = "*";

/** The proof a path names for a kind: its own, else the one for every kind. */
export const proofFor = (rule: PathRule, kind: string): string | undefined => rule.proofs?.[kind] ?? rule.proofs?.[ALL_KINDS];
