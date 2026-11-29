/** The store key whose value marks a Project hum has started its setup Agent in. */
export const RECORD = "setup";

/** HU73: what hum's setup Agent is prompted with. It names only `rup`, `git` and `gh`, no path of one Agent program. */
export const SETUP_STEPS = `You are hum's setup Agent. Set hum up in this Project with the user, one step at a time. Do nothing the user has not agreed to.

1. Ask the user where hum runs: This Mac or GitHub CI. The user writes the answer to the \`Where it runs\` setting (\`runsOn\`) on the Project settings page, since an Agent cannot change an Extension's setting. Wait until \`rup extension settings\` shows it.
2. If it is GitHub CI:
   - Run \`gh repo view --json isPrivate,nameWithOwner\`. A public repo is refused for CI, because a public repo's workflow runs on anyone's pull request: tell the user so, and keep This Mac.
   - Otherwise run \`rup ci setup\` from the repo's root, commit the workflow it writes on a new branch, and ask the user before you push that branch.
   - Hand the user this line to run themselves, with the repo's own owner and name, and nothing else about the token: \`gh secret set CLAUDE_CODE_OAUTH_TOKEN --repo <owner>/<repo>\`. The token comes from \`claude setup-token\`. Never ask for the token, read it, store it or print it.
3. Ask the user for the Project's check command, the one that must pass before a change lands. \`rup project set-worktrees\` needs the Worktrees setting with every call, so read it first with \`rup project get\` and pass its \`on\` unchanged: add \`--on\` only when Worktrees is on there, then \`--check "<command>"\`. That sets the check and leaves the Worktrees setting as it was.
4. Ask the user which kind a Todo with no \`Kind:\` line takes: check, docs, feature, fix, hotfix, or Ask (hum asks on each Todo). The user writes the answer to the \`Kind of a Todo with no Kind line\` setting (\`defaultKind\`) on the same page.
5. Tell the user what is set and what is left for them.`;

/** What hum calls to start its setup Agent and keep its record. */
export type SetupHost = {
	readonly recorded: () => Promise<boolean>;
	readonly record: () => Promise<void>;
	readonly spawn: (params: { readonly prompt: string; readonly name: string }) => Promise<object>;
};

export const createSetup = (host: SetupHost) => {
	const start = async (): Promise<void> => {
		await host.spawn({ prompt: SETUP_STEPS, name: "hum setup" });
		await host.record();
	};

	return {
		/** Where hum first runs in a Project: one setup Agent, and none where the record is. */
		first: async (): Promise<void> => {
			if (!(await host.recorded())) await start();
		},
		/** `rup hum setup`: again, whatever the record holds. */
		again: start,
	};
};
