import { execFile } from "node:child_process";
import { runCheck } from "./checks.ts";

/** What one process printed and whether it succeeded. */
type Ran = { readonly ok: boolean; readonly out: string };

/** The change a step ends with: its branch in the clone, the base it lands on and its own summary, which quotes no Todo thread. */
export type Change = {
	readonly branch: string;
	readonly base: string;
	readonly title: string;
	readonly body: string;
	/** The Project's check command (`project.setWorktrees {check}`), which passes before the change lands. */
	readonly check?: string;
};

/** What the runner reads and calls to land; a test stands in a fake for the pull request parts. */
export type Runner = {
	readonly git: (args: readonly string[]) => Promise<Ran>;
	readonly check: (command: string) => Promise<boolean>;
	/** The base's rule (`github.branchRules`) needs a pull request. */
	readonly requiresPr: boolean;
	/** The job's token starts checks (a GitHub App token), so a pull request it opens runs them. */
	readonly tokenStartsChecks: boolean;
	/** The job's token can merge past the repo's rules; false for an App token that the owner must approve. */
	readonly tokenCanMerge: boolean;
	readonly openPr: (change: Change) => Promise<{ readonly number: number }>;
	readonly armAutoMerge: (number: number) => Promise<void>;
};

/** What a step reports after it tried to land (HU12b applies each once). */
export type LandReport =
	| { readonly type: "landed" }
	| { readonly type: "opened"; readonly number: number }
	| { readonly type: "ready"; readonly branch: string; readonly base: string; readonly title: string; readonly body: string }
	| { readonly type: "question"; readonly text: string; readonly choices: readonly string[] }
	| { readonly type: "failed"; readonly why: "conflict" | "check" | "push"; readonly detail: string };

const failed = (why: "conflict" | "check" | "push", detail: string): LandReport => ({ type: "failed", why, detail });

/**
 * Rebases the branch on the base, runs the checks, then lands by the repo's rules (HU27): a fast-forward
 * push where the base takes one, a pull request the runner opens only with a token that starts checks,
 * else `ready` for roundup to open on the Mac. An App token that cannot merge opens the PR and asks the owner.
 */
export const landFromRunner = async (runner: Runner, change: Change): Promise<LandReport> => {
	const fetched = await runner.git(["fetch", "origin", change.base]);

	if (!fetched.ok) return failed("push", "the base was not fetched");

	if (!(await runner.git(["rebase", `origin/${change.base}`])).ok) {
		await runner.git(["rebase", "--abort"]);

		return failed("conflict", `the branch does not rebase on ${change.base}`);
	}

	if (change.check !== undefined && !(await runner.check(change.check))) return failed("check", change.check);

	if (!runner.requiresPr) {
		const pushed = await runner.git(["push", "origin", `HEAD:refs/heads/${change.base}`]);

		return pushed.ok ? { type: "landed" } : failed("push", "the base is not a fast-forward of the branch");
	}

	const pushed = await runner.git(["push", "--force-with-lease", "origin", `HEAD:refs/heads/${change.branch}`]);

	if (!pushed.ok) return failed("push", `${change.branch} was not pushed`);

	if (!runner.tokenStartsChecks) return { type: "ready", branch: change.branch, base: change.base, title: change.title, body: change.body };

	const { number } = await runner.openPr(change);

	if (runner.tokenCanMerge) {
		await runner.armAutoMerge(number);

		return { type: "opened", number };
	}

	return { type: "question", text: `Pull request #${number} needs your approval to merge: the CI token cannot merge it.`, choices: ["Approved"] };
};

const run = (file: string, args: readonly string[], cwd: string): Promise<Ran> =>
	new Promise((resolve) => {
		execFile(file, [...args], { cwd }, (error, stdout, stderr) => resolve({ ok: error === null, out: `${stdout}${stderr}` }));
	});

/** The git and the shell of the clone at `cwd`: the parts of a runner that touch no GitHub. */
export const cloneTools = (cwd: string): Pick<Runner, "git" | "check"> => ({
	git: (args) => run("git", args, cwd),
	check: async (command) => (await runCheck(command, cwd)).ok,
});
