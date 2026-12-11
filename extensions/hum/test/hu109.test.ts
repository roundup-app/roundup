import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { createRuns, type Host, type Library, type StepSpawn } from "../src/run.ts";
import type { Saved } from "../src/saved.ts";
import { Kind } from "../src/schema.ts";

const library: Library = { kinds: { fix: Kind.parse(JSON.parse(readFileSync(new URL("../defaults/kinds/fix.json", import.meta.url), "utf8"))) }, roles: {} };

const saved = (last: string): Saved => ({ run: { kind: "fix", state: "confirming", talks: true, log: ["run"], fixRuns: [], last } });

const world = (latest: string, last: string) => {
	const spawns: StepSpawn[] = [];
	const kept = new Map<number, Saved>();

	const host: Host = {
		todo: async (id) => ({ id, title: `Todo ${id}`, body: "Kind: fix", refs: [] }),
		pad: async () => "",
		comments: async () => [],
		settings: async () => ({ todosAtOnce: 3, runCap: 8 }),
		spawn: async (params) => {
			spawns.push(params);

			return { id: `new-${spawns.length}` };
		},
		ask: async () => undefined,
		send: async () => undefined,
		has: async () => true,
		complete: async () => undefined,
		handToUser: async () => undefined,
		openPr: async () => ({ number: 0 }),
		armAutoMerge: async () => {},
		owned: async () => [7],
		started: async () => latest,
		load: async (id) => kept.get(id),
		save: async (id, record) => {
			if (record === undefined) kept.delete(id);
			else kept.set(id, JSON.parse(JSON.stringify(record)));
		},
	};

	return { spawns, kept, run: () => createRuns(host, library), seed: () => kept.set(7, saved(last)) };
};

describe("HU109", () => {
	it("hu109_a_restarted_hum_does_not_adopt_the_previous_steps_agent", async () => {
		const w = world("old", "old");

		w.seed();
		await w.run().restore();

		expect(w.spawns).toHaveLength(1);
		expect(w.kept.get(7)?.run).toMatchObject({ agent: "new-1", log: ["run", "run"] });
	});

	it("hu109_a_started_agent_that_has_not_ended_is_still_adopted", async () => {
		const w = world("live", "old");

		w.seed();
		await w.run().restore();

		expect(w.spawns).toHaveLength(0);
		expect(w.kept.get(7)?.run).toMatchObject({ agent: "live", last: "live" });
	});
});
