import { describe, expect, it } from "vitest";
import { register } from "../src/index.ts";

type Frame = { readonly id: number; readonly event: string } | { readonly event: string; readonly agent: string; readonly result: "done" | "error" };

type Hook = (dollar: Dollar, frame: Frame) => Promise<void>;

type Dollar = Parameters<typeof register>[2];

/** Registers hum against a fake `$` whose spawns are kept, and returns the frames it can be given. */
const hum = (todosAtOnce = 2) => {
	const hooks: Record<string, Hook> = {};
	const spawns: { todo: number }[] = [];

	const $: Dollar = {
		todos: { get: async ({ id }: { id: number }) => ({ id, title: `Todo ${id}`, body: "Kind: fix", refs: ["plan"] }), ask: async () => ({}) },
		messages: { send: async () => ({}) },
		pads: { read: async () => ({ text: "pad" }) },
		agents: {
			spawn: async (params: { todo: number }) => {
				spawns.push(params);

				return { id: `agent-${spawns.length}` };
			},
		},
		settings: { get: async () => ({ todosAtOnce, runCap: 8 }) },
		messages: { send: async () => ({}) },
		rail: { tree: async () => [] },
		github: { prCreate: async () => ({ number: 0 }), branchRules: async () => ({ requiresPr: false }), prAutoMerge: async () => ({}) },
	};

	// SAFETY: the fake keeps each hook by event name, and the two events hum registers are the only ones sent.
	const on = ((event: string, hook: Hook) => {
		hooks[event] = hook;

		return {};
	}) as Parameters<typeof register>[0];

	on.show = async () => undefined;

	register(on, null, $);

	const send = (event: string, frame: Frame) => hooks[event]?.($, frame) ?? Promise.reject(new Error(`no ${event} hook`));

	return { spawns, send };
};

describe("HU24c", () => {
	it("hu24c_an_ended_step_starts_the_next_step_in_the_kinds_order", async () => {
		const { spawns, send } = hum();

		await send("todo", { id: 1, event: "owned" });
		await send("agent", { event: "ended", agent: "agent-1", result: "done" });

		expect(spawns.map((s) => s.todo)).toEqual([1, 1]);
	});

	it("hu24c_a_freed_place_starts_the_waiting_todo", async () => {
		const { spawns, send } = hum();

		for (const id of [1, 2, 3]) await send("todo", { id, event: "owned" });

		expect(spawns.map((s) => s.todo)).toEqual([1, 2]);

		await send("agent", { event: "ended", agent: "agent-1", result: "error" });

		expect(spawns.map((s) => s.todo)).toEqual([1, 2, 3]);
	});

	it("hu24c_an_unknown_agent_ending_starts_nothing", async () => {
		const { spawns, send } = hum();

		await send("todo", { id: 1, event: "owned" });
		await send("agent", { event: "ended", agent: "stranger", result: "done" });

		expect(spawns).toHaveLength(1);
	});
});
