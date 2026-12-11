import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { Panel } from "../../../contracts/generated/extension/Panel";
import { createRuns, type Host, type StepSpawn } from "../src/run.ts";
import { Kind } from "../src/schema.ts";

const docs = JSON.parse(readFileSync(new URL("../defaults/kinds/docs.json", import.meta.url), "utf8"));

docs.machine.states.building.invoke.onDone = { target: "fixing" };

docs.machine.states.fixing.invoke.onDone = { target: "fixing" };

const setup = () => {
	const spawns: StepSpawn[] = [];
	const hidden: string[] = [];
	const panels: Panel[] = [];
	let n = 0;

	const host: Host = {
		todo: async (id) => ({ id, title: `Todo ${id}`, body: "Kind: docs", refs: [] }),
		pad: async () => "",
		comments: async () => [],
		settings: async () => ({ todosAtOnce: 2, runCap: 99 }),
		spawn: async (params) => (spawns.push(params), { id: `agent-${++n}` }),
		hide: async (agent) => void hidden.push(agent),
		ask: async () => undefined,
		send: async () => undefined,
		show: async (panel) => void panels.push(panel),
		complete: async () => undefined,
		handToUser: async () => undefined,
		openPr: async () => ({ number: 1 }),
		armAutoMerge: async () => undefined,
		has: async () => true,
	};

	return { spawns, hidden, panels, runs: createRuns(host, { kinds: { docs: Kind.parse(docs) }, roles: {} }) };
};

const tracks = (panel: Panel | undefined) => Object.values(panel?.elements ?? {}).flatMap((element) => (element.kind === "step-track" && element.label === "steps" ? [element] : []));

describe("HU104", () => {
	it("hu104_a_state_change_adds_no_rail_row", async () => {
		const { spawns, runs } = setup();

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		expect(spawns.length).toBeGreaterThan(1);
		expect(new Set(spawns.map((spawn) => spawn.name))).toEqual(new Set(["#106 Todo 106"]));
	});

	it("hu104_the_row_follows_the_current_step_agent", async () => {
		const { hidden, runs } = setup();

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		expect(hidden).toEqual(["agent-1"]);
	});
});

describe("HU104 unlanded changes", () => {
	it("hu104_a_completed_todo_names_unlanded_worktree_files", async () => {
		const done = structuredClone(docs);

		done.machine.states.building.invoke.onDone = { target: "done" };

		const panels: Panel[] = [];
		let n = 0;

		const runs = createRuns(
			{
				todo: async (id) => ({ id, title: `Todo ${id}`, body: "Kind: docs", refs: [] }),
				pad: async () => "",
				comments: async () => [],
				settings: async () => ({ todosAtOnce: 2, runCap: 99 }),
				spawn: async () => ({ id: `agent-${++n}` }),
				ask: async () => undefined,
				send: async () => undefined,
				show: async (panel) => void panels.push(panel),
				complete: async () => undefined,
				handToUser: async () => undefined,
				openPr: async () => ({ number: 1 }),
				armAutoMerge: async () => undefined,
				has: async () => true,
				unlanded: async (branch) => (branch === "hum/106" ? ["docs/a.md", "docs/b.md"] : []),
			},
			{ kinds: { docs: Kind.parse(done) }, roles: {} },
		);

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		const chips = Object.values(panels.at(-1)?.elements ?? {}).flatMap((element) => (element.kind === "chip" ? [element.text] : []));

		expect(chips).toEqual(["worktree holds unlanded changes: docs/a.md, docs/b.md"]);
	});
});

describe("HU105", () => {
	it("hu105_a_todo_row_holds_a_step_track_with_the_active_state", async () => {
		const { panels, runs } = setup();

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		const [track] = tracks(panels.at(-1));

		expect(track?.steps.slice(0, 4)).toEqual(["queued", "building", "checking", "fixing"]);
		expect(track?.at).toBe(3);
		expect(track?.passed).toEqual([0, 1, 2]);
	});

	it("hu105_a_click_on_a_reached_state_opens_that_steps_agent", async () => {
		const { panels, runs } = setup();

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		const [track] = tracks(panels.at(-1));

		expect(track?.actions?.[1]?.open?.agent).toBe("agent-1");
		expect(track?.actions?.[3]?.open?.agent).toBe("agent-2");
	});

	it("hu105_an_unreached_state_has_no_action", async () => {
		const { panels, runs } = setup();

		await runs.owned(106);

		const [track] = tracks(panels.at(-1));

		expect(track?.actions?.slice(2).every((action) => action === null)).toBe(true);
	});

	it("hu105_a_state_without_an_agent_has_no_action", async () => {
		const { panels, runs } = setup();

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		const [track] = tracks(panels.at(-1));

		expect(track?.actions?.[2]).toBeNull();
	});

	it("hu105_the_track_starts_at_queued", async () => {
		const { panels, runs } = setup();

		await runs.owned(106);

		const [track] = tracks(panels.at(-1));

		expect(track?.steps[0]).toBe("queued");
		expect(track?.actions?.[0]).toBeNull();
	});

	it("hu105_a_landed_or_stopped_row_keeps_its_track", async () => {
		const done = structuredClone(docs);

		done.machine.states.building.invoke.onDone = { target: "done" };

		const panels: Panel[] = [];
		let n = 0;

		const runs = createRuns(
			{
				todo: async (id) => ({ id, title: `Todo ${id}`, body: "Kind: docs", refs: [] }),
				pad: async () => "",
				comments: async () => [],
				settings: async () => ({ todosAtOnce: 2, runCap: 99 }),
				spawn: async () => ({ id: `agent-${++n}` }),
				ask: async () => undefined,
				send: async () => undefined,
				show: async (panel) => void panels.push(panel),
				complete: async () => undefined,
				handToUser: async () => undefined,
				openPr: async () => ({ number: 1 }),
				armAutoMerge: async () => undefined,
				has: async () => true,
			},
			{ kinds: { docs: Kind.parse(done) }, roles: {} },
		);

		await runs.owned(106);
		await runs.ended("agent-1", "done");

		const [track] = tracks(panels.at(-1));

		expect(track?.steps.slice(0, 2)).toEqual(["queued", "building"]);
		expect(track?.at).toBe(1);
		expect(track?.passed).toEqual([0]);
		expect(track?.actions?.[1]?.open?.agent).toBe("agent-1");
	});
});
