import { readdirSync, readFileSync } from "node:fs";
import { basename } from "node:path";
import { type Answer, createRuns, type Host, type Library, type ReadyChange, type StepSpawn, type TodoText } from "./run.ts";
import type { Panel } from "../../../contracts/generated/extension/Panel";
import { Kind } from "./schema.ts";

const defaults = (path: string) => new URL(`../defaults/${path}`, import.meta.url);

const loadLibrary = (): Library => {
	const files = (dir: string) => readdirSync(defaults(dir)).map((name) => [basename(name).replace(/\.[^.]+$/, ""), readFileSync(new URL(`${dir}/${name}`, defaults("")), "utf8")] as const);

	return {
		kinds: Object.fromEntries(files("kinds").map(([name, text]) => [name, Kind.parse(JSON.parse(text))])),
		roles: Object.fromEntries(files("roles")),
	};
};

/** The calls of `$` hum makes. */
type Dollar = {
	readonly todos: {
		get(p: { id: number }): Promise<TodoText>;
		ask(p: { id: number; text: string; choices: readonly string[] }): Promise<object>;
	};
	readonly messages: { send(p: { to: string; kind: "note"; body: string }): Promise<object> };
	readonly pads: { read(p: { name: string }): Promise<{ text: string }> };
	readonly agents: { spawn(p: StepSpawn & { cwd: string }): Promise<{ id: string }> };
	readonly rail: { tree(): Promise<readonly { id: string; kind: string }[]> };
	readonly settings: { get(): Promise<{ todosAtOnce: number; runCap: number }> };
	readonly github: {
		prCreate(p: { head: string; base: string; title: string; body: string }): Promise<{ number: number }>;
		branchRules(p: { branch: string }): Promise<{ requiresPr: boolean }>;
		prAutoMerge(p: { number: number }): Promise<object>;
	};
};

/** The `todo` frame (HU4) hum reads. */
type TodoFrame = { readonly id: number; readonly event: string; readonly answer?: Answer; readonly ready?: ReadyChange };

type Hello = { readonly granted: readonly string[] };

/** The `agent` frame (HU4b) hum reads. */
type AgentFrame = { readonly event: string; readonly agent: string; readonly result: "done" | "error" };

type On = {
	show(panel: Panel): Promise<void>;
	(event: "todo", hook: (dollar: Dollar, frame: TodoFrame) => Promise<void>): object;
	(event: "agent", hook: (dollar: Dollar, frame: AgentFrame) => Promise<void>): object;
};

const hostOf = (on: On, $: Dollar): Host => ({
	todo: (id) => $.todos.get({ id }),
	pad: async (ref) => (await $.pads.read({ name: ref })).text,
	settings: () => $.settings.get(),
	spawn: (params) => $.agents.spawn({ cwd: process.cwd(), ...params }),
	show: async (panel) => {
		await on.show(panel);
	},
	ask: async (params) => {
		await $.todos.ask(params);
	},
	openPr: async (change) => {
		return $.github.prCreate({ head: change.branch, base: change.base, title: change.title, body: change.body });
	},
	armAutoMerge: async (number) => {
		await $.github.prAutoMerge({ number });
	},
	send: async (agent, body) => {
		await $.messages.send({ to: agent, kind: "note", body });
	},
	has: async (agent) => (await $.rail.tree()).some((node) => node.kind === "agent" && node.id === agent),
});

export function register(on: On, _hello: Hello | null, $: Dollar): void {
	const runs = createRuns(hostOf(on, $), loadLibrary());

	on("todo", async (_dollar, frame) => {
		if (frame.event === "owned") await runs.owned(frame.id);
		else if (frame.event === "ready" && frame.ready !== undefined) await runs.ready(frame.ready);
		else if (frame.event === "answered" && frame.answer !== undefined) await runs.answered(frame.id, frame.answer);
		else if (frame.event === "taken" || frame.event === "lapsed") await runs.dropped(frame.id);
	});

	on("agent", async (_dollar, frame) => {
		if (frame.event === "ended") await runs.ended(frame.agent, frame.result);
	});
}
