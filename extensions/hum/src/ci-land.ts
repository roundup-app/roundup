import { execFile } from "node:child_process";
import { z } from "zod";
import { type Change, cloneTools, type LandReport, landFromRunner, type Runner } from "./land.ts";

/** What `gh` printed and whether it succeeded. */
type Gh = (args: readonly string[]) => Promise<{ readonly ok: boolean; readonly out: string }>;

/** One report the runner puts in its outbox (HU11b): the `landed`, `ready` and `question` kinds of `CiKind`. */
export type LandLine =
	| { readonly type: "landed" }
	| { readonly type: "ready"; readonly branch: string; readonly base: string; readonly title: string; readonly body: string }
	| { readonly type: "question"; readonly text: string; readonly choices: readonly string[] };

export const gh: Gh = (args) =>
	new Promise((resolve) => {
		execFile("gh", [...args], (error, stdout, stderr) => resolve({ ok: error === null, out: error === null ? stdout : `${stdout}${stderr}` }));
	});

const Rules = z.array(z.object({ type: z.string() }));

const Repository = z.object({ permissions: z.object({ admin: z.boolean().optional(), maintain: z.boolean().optional() }) });

const parsed = <T>(schema: z.ZodType<T>, text: string): T | undefined => {
	try {
		const result = schema.safeParse(JSON.parse(text));

		return result.success ? result.data : undefined;
	} catch {
		return undefined;
	}
};

/** An App installation token is `ghs_…` and differs from the workflow's own `GITHUB_TOKEN`, which starts no checks. */
const startsChecks = (env: NodeJS.ProcessEnv): boolean => {
	const token = env.GH_TOKEN ?? "";

	return token.startsWith("ghs_") && token !== env.GITHUB_TOKEN;
};

/**
 * The runner for the clone at `cwd`: the base's rules, the token's powers and the pull request calls all
 * read through `gh api` and `gh pr`, and the repository is `repo` (`owner/name`).
 */
export const ghRunner = async (run: Gh, env: NodeJS.ProcessEnv, cwd: string, repo: string, base: string): Promise<Runner> => {
	const rules = parsed(Rules, (await run(["api", `repos/${repo}/rules/branches/${base}`])).out) ?? [];
	const power = parsed(Repository, (await run(["api", `repos/${repo}`])).out)?.permissions;

	return {
		...cloneTools(cwd),
		requiresPr: rules.some((rule) => rule.type === "pull_request"),
		tokenStartsChecks: startsChecks(env),
		tokenCanMerge: power?.admin === true || power?.maintain === true,
		openPr: async (change) => {
			const made = await run(["pr", "create", "--repo", repo, "--head", change.branch, "--base", change.base, "--title", change.title, "--body", change.body]);
			const number = Number(/\/pull\/(\d+)/.exec(made.out)?.[1]);

			if (!made.ok || !Number.isInteger(number)) throw new Error("the pull request was not opened");

			return { number };
		},
		armAutoMerge: async (number) => {
			await run(["pr", "merge", String(number), "--repo", repo, "--auto", "--merge"]);
		},
	};
};

/** The outbox report for what landing ended with; `opened` writes none, since auto-merge lands it (HU39). */
export const reportOf = (report: LandReport): LandLine | undefined => {
	switch (report.type) {
		case "landed":
			return { type: "landed" };
		case "opened":
			return undefined;
		case "ready":
			return { type: "ready", branch: report.branch, base: report.base, title: report.title, body: report.body };
		case "question":
			return { type: "question", text: report.text, choices: report.choices };
		case "failed":
			return { type: "question", text: `Landing failed (${report.why}): ${report.detail}`, choices: [] };
	}
};

/** Ends a CI step: a step with no change calls nothing; otherwise the report lines for the outbox, as JSON, one per line. */
export const landStep = async (runner: Runner | undefined, change: Change | undefined): Promise<readonly string[]> => {
	if (runner === undefined || change === undefined) return [];

	const line = reportOf(await landFromRunner(runner, change));

	return line === undefined ? [] : [JSON.stringify(line)];
};
