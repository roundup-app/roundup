import { describe, expect, it } from "vitest";
import { fakeDollar } from "./dollar.ts";
import { hostOf } from "../src/index.ts";

type Spawned = { engine?: string; model?: string };

type Roles = { role: string; engine: string | null; model: string | null }[];

const claude = { id: "claude-code", models: [{ id: "haiku" }, { id: "sonnet" }] };

const agy = { id: "agy", models: [{ id: "gemini-4-neon-high" }] };

const engines = [claude, agy];

const setup = (roles: () => Roles, offer = engines) => {
	const spawned: Spawned[] = [];

	const $ = fakeDollar({
		project: { get: async () => ({ worktrees: { on: true, check: null }, models: { roles: roles() } }) },
		models: { list: async () => ({ engines: offer }) },
		agents: { spawn: async (p) => (spawned.push(p), { id: "a" }), land: async () => ({}) },
	});

	// SAFETY: hostOf reads only `show` from `on`, which these tests never call.
	const host = hostOf(Object.assign(() => ({}), { show: async () => undefined }) as never, $);
	const spawn = (model = "sonnet") => host.spawn({ prompt: "p", name: "n", todo: 1, worktree: { branch: "b" }, model });

	return { spawn, spawned };
};

describe("HU103", () => {
	it("hu103_a_configured_role_runs_on_the_projects_engine_and_model", async () => {
		const t = setup(() => [{ role: "subagent", engine: "agy", model: "gemini-4-neon-high" }]);
		await t.spawn();

		expect(t.spawned[0]?.engine).toBe("agy");
		expect(t.spawned[0]).not.toHaveProperty("model");
	});

	it("hu103_an_unconfigured_role_never_forces_a_claude_model", async () => {
		const none = setup(() => [], [agy, claude]);
		await none.spawn();

		expect(none.spawned[0]).not.toHaveProperty("model");
		expect(none.spawned[0]).not.toHaveProperty("engine");

		const noModel = setup(() => [{ role: "subagent", engine: "agy", model: null }]);
		await noModel.spawn();

		expect(noModel.spawned[0]).not.toHaveProperty("model");
	});

	it("hu103_a_claude_project_keeps_the_tier_models", async () => {
		const t = setup(() => [{ role: "subagent", engine: "claude-code", model: null }]);
		await t.spawn("opus");
		await t.spawn("sonnet");

		expect(t.spawned.map((p) => p.model)).toEqual([undefined, "sonnet"]);
	});

	it("hu103_a_changed_choice_applies_to_the_next_step", async () => {
		let roles: Roles = [{ role: "subagent", engine: "claude-code", model: null }];
		const t = setup(() => roles);
		await t.spawn();
		roles = [{ role: "subagent", engine: "agy", model: "gemini-4-neon-high" }];
		await t.spawn();

		expect(t.spawned.map((p) => [p.engine, p.model])).toEqual([["claude-code", "sonnet"], ["agy", undefined]]);
	});
});
