import picomatch from "picomatch";
import { proofFor } from "../checks.ts";
import type { HumConfig, Level, REVIEWS } from "../schema.ts";
import type { Placement } from "./risk.ts";

/** Why a change never merges on its own, whatever its level: paths no rule places, or a model call that abstained. */
export type Unclear =
	| { readonly cause: "paths"; readonly paths: readonly string[] }
	| { readonly cause: "abstained"; readonly boundary: string; readonly why: string };

/** What a placed change needs before it merges and before it ships. */
export type Route = {
	readonly level: Level;
	readonly unclear: readonly Unclear[];
	/** Nothing waits on a review: the level asks for none and nothing is unclear. */
	readonly mergesAlone: boolean;
	/** What release waits for once the change merged; undefined when it ships at once. */
	readonly proof: string | undefined;
};

/** How a change reaches its base. */
export type Landing =
	| { readonly via: "push" }
	| { readonly via: "pull-request"; readonly autoMerge: boolean }
	/** Nothing requires a pull request and the change waits for a review: its branch waits, pushed. */
	| { readonly via: "wait" };

const STRICTEST_PROOF = "the owner's word that the change is proven";

/** Who has approved a change: a review run, whichever step ran it, and the owner. */
export type Approvals = { readonly review: boolean; readonly owner: boolean };

/** How an item reached done: its checks alone, a review run's approval of the head that landed on top of them, the owner's approval, or a plan run that split it into new items. */
const DONE_BY = ["checks", "review", "owner", "split"] as const;

export type DoneBy = (typeof DONE_BY)[number];

/** The review verdict that lets a change merge. */
const REVIEW_APPROVAL = "approve";

/** Whether a review run's verdict approves the change that ends at `head`: one on another head approves nothing. */
export const doesApprove = (verdict: { readonly head: string; readonly event: string } | undefined, head: string): boolean => verdict?.head === head && verdict.event === REVIEW_APPROVAL;

/** The approvals that clear a change, the owner's first; each is the way the change it clears reaches done. */
const APPROVALS_OWNER_FIRST = ["owner", "review"] as const satisfies readonly (keyof Approvals & DoneBy)[];

/** How a cleared change reaches done: by the first approval it holds, else by its checks alone. */
const clearedBy = (approvals: Approvals): DoneBy => APPROVALS_OWNER_FIRST.find((approval) => approvals[approval]) ?? "checks";

/** How a change reaches done if it merges as landing finds it: as its approvals clear it, else by the person who merges it while it waits. */
export const reachesDoneBy = (approvals: Approvals, cleared: boolean): DoneBy => (cleared ? clearedBy(approvals) : "owner");

/** What clears a clear change without the owner, by its level's review. The owner's approval clears any change. */
const CLEARED_BY = {
	none: () => true,
	agent: (approvals) => approvals.review,
	owner: () => false,
} as const satisfies Record<(typeof REVIEWS)[number], (approvals: Approvals) => boolean>;

const NO_APPROVALS: Approvals = { review: false, owner: false };

/** Merge by level: low merges on green, medium waits for a fresh agent review, high and critical for that review and the owner's; an unclear change never merges on its own. */
export const routeOf = (
	placement: Placement,
	paths: HumConfig["paths"],
	kind: string,
	touched: readonly string[],
	abstentions: readonly Unclear[] = [],
): Route => {
	const { level } = placement;
	const unclear: Unclear[] = [...(placement.unclear.length > 0 ? [{ cause: "paths", paths: placement.unclear } as const] : []), ...abstentions];

	const proofs = paths
		.filter(
			(rule) =>
				rule.level === level.name &&
				touched.some((path) => picomatch(rule.glob, { dot: true })(path)),
		)
		.flatMap((rule) => proofFor(rule, kind) ?? []);

	return {
		level,
		unclear,
		mergesAlone: isCleared({ level, unclear }, NO_APPROVALS),
		proof:
			level.release === "after-proof"
				? proofs.join("; ") || STRICTEST_PROOF
				: undefined,
	};
};

/** A route merges once nothing waits: on its own, once a fresh review approved a clear change at an agent-reviewed level, or once the owner approved it. */
export const isCleared = (route: Pick<Route, "level" | "unclear">, approvals: Approvals): boolean =>
	approvals.owner || (route.unclear.length === 0 && CLEARED_BY[route.level.review](approvals));

/** Where a pull request is required, by the target branch's rules or by the owner's alwaysPullRequest, every change lands through one, merging itself only when cleared; elsewhere a cleared change is pushed. */
export const landingOf = (
	{ requiresPullRequest, cleared }: { readonly requiresPullRequest: boolean; readonly cleared: boolean },
): Landing => {
	if (requiresPullRequest) return { via: "pull-request", autoMerge: cleared };

	return cleared ? { via: "push" } : { via: "wait" };
};
