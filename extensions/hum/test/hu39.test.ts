import { describe, expect, it } from "vitest";
import { ghRunner, landStep, reportOf } from "../src/ci-land.ts";
import type { Runner } from "../src/land.ts";

type Rules = readonly { readonly type: string; readonly parameters?: { readonly required_approving_review_count: number } }[];

type Permissions = { readonly admin?: boolean; readonly push?: boolean; readonly maintain?: boolean };

const fakeGh = (rules: Rules, permissions: Permissions) => async (args: readonly string[]) => {
	const out = args[1]?.endsWith("/rules/branches/main") ? rules : args[0] === "api" ? { permissions } : undefined;

	return { ok: true, out: JSON.stringify(out) };
};

describe("HU39", () => {
	it("hu39_the_gh_adapter_reads_the_rule_and_the_tokens_powers", async () => {
		const app = { GH_TOKEN: "ghs_app", GITHUB_TOKEN: "ghs_workflow" };
		const guarded = await ghRunner(fakeGh([{ type: "pull_request" }], { push: true, maintain: true }), app, ".", "o/r", "main");

		expect([guarded.requiresPr, guarded.tokenStartsChecks, guarded.tokenCanMerge]).toEqual([true, true, true]);

		const plain = await ghRunner(fakeGh([], { push: true }), { GH_TOKEN: "ghs_w", GITHUB_TOKEN: "ghs_w" }, ".", "o/r", "main");

		expect([plain.requiresPr, plain.tokenStartsChecks, plain.tokenCanMerge]).toEqual([false, false, true]);

		const merges = async (rules: Rules, permissions: Permissions) => (await ghRunner(fakeGh(rules, permissions), app, ".", "o/r", "main")).tokenCanMerge;
		const approving = [{ type: "pull_request", parameters: { required_approving_review_count: 1 } }];

		expect(await merges(approving, { push: true, maintain: true })).toBe(false);
		expect(await merges(approving, { admin: true, push: true })).toBe(true);
		expect(await merges([{ type: "pull_request", parameters: { required_approving_review_count: 0 } }], { push: true })).toBe(true);
		expect(await merges([], {})).toBe(false);
	});

	it("hu39_each_land_report_becomes_its_outbox_report", () => {
		expect(reportOf({ type: "landed" })).toEqual({ type: "landed" });
		expect(reportOf({ type: "opened", number: 3 })).toBeUndefined();
		expect(reportOf({ type: "ready", branch: "b", base: "main", title: "t", body: "x" })).toEqual({ type: "ready", branch: "b", base: "main", title: "t", body: "x" });
		expect(reportOf({ type: "question", text: "q", choices: ["Approved"] })).toEqual({ type: "question", text: "q", choices: ["Approved"] });
	});

	it("hu39_a_failed_landing_is_asked_as_a_question", () => {
		for (const why of ["conflict", "check", "push"] as const) {
			expect(reportOf({ type: "failed", why, detail: "d" })).toEqual({ type: "question", text: `Landing failed (${why}): d`, choices: [] });
		}
	});

	it("hu39_a_step_with_no_change_does_not_land", async () => {
		let calls = 0;

		const count = async () => {
			calls += 1;

			return { ok: true, out: "" };
		};

		const runner: Runner = { git: count, check: async () => (await count()).ok, requiresPr: true, tokenStartsChecks: true, tokenCanMerge: true, openPr: async () => ((calls += 1), { number: 1 }), armAutoMerge: async () => void (calls += 1) };

		expect(await landStep(runner, undefined)).toEqual([]);
		expect(calls).toBe(0);
	});
});
