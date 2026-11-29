import { nextStep } from "./machine.ts";
import { type CapEntry, runCapAsk, runCapReached } from "./run-cap.ts";
import type { Kind } from "./schema.ts";

/** A Todo as hum reads it: its text and the Pads it links. */
export type TodoText = { readonly id: number; readonly title: string; readonly body: string; readonly refs: readonly string[] };

/** What a step Agent starts with: the Todo it works for places it under hum's Mode (EP13), and the branch gives it a Worktree (HU8). */
export type StepSpawn = { readonly prompt: string; readonly name: string; readonly todo: number; readonly worktree: { readonly branch: string } };

/** What hum calls on roundup, so a test stands in a fake host for `$`. */
export type Host = {
	readonly todo: (id: number) => Promise<TodoText>;
	readonly pad: (ref: string) => Promise<string>;
	readonly settings: () => Promise<{ readonly todosAtOnce: number; readonly runCap: number }>;
	readonly spawn: (params: StepSpawn) => Promise<{ readonly id: string }>;
	readonly ask: (params: { readonly id: number; readonly text: string; readonly choices: readonly string[] }) => Promise<void>;
};

/** The kinds by name, and each role's prompt by the name a step's `invoke.src` gives. */
export type Library = { readonly kinds: Readonly<Record<string, Kind>>; readonly roles: Readonly<Record<string, string>> };

type Run = { readonly kind: Kind; state: string; agent?: string; readonly log: CapEntry[] };

const KIND_LINE = /^Kind:\s*(\S+)\s*$/m;

/** The kind a Todo's text names with a `Kind: <name>` line. */
const declaredKind = (text: string): string | undefined => KIND_LINE.exec(text)?.[1];

const branchOf = (todo: number): string => `hum/${todo}`;

/**
 * hum's runs of the Todos it owns. Each call is an event (`owned`, `ended`); hum sets no timer,
 * so a Todo past the Todos-at-once setting waits in `queue` until an event frees a place.
 */
export const createRuns = (host: Host, library: Library) => {
	const runs = new Map<number, Run>();
	const queue: number[] = [];
	let starting = 0;

	const promptOf = async (todo: TodoText, role: string): Promise<string> => {
		const pads = await Promise.all(todo.refs.map(async (ref) => `## ${ref}\n${await host.pad(ref)}`));

		return [library.roles[role] ?? `Step: ${role}`, `# ${todo.title}\n${todo.body}`, ...pads].join("\n\n");
	};

	const startStep = async (id: number, run: Run): Promise<void> => {
		const todo = await host.todo(id);
		const agent = await host.spawn({ prompt: await promptOf(todo, run.kind.machine.states[run.state]?.invoke?.src ?? run.state), name: `${todo.title} · ${run.state}`.slice(0, 42), todo: id, worktree: { branch: branchOf(id) } });

		run.agent = agent.id;
		run.log.push("run");
	};

	const settle = async (): Promise<void> => {
		const { todosAtOnce } = await host.settings();

		while (queue.length > 0 && runs.size + starting < todosAtOnce) {
			const id = queue[0];

			if (id === undefined) break;

			queue.shift();
			const todo = await host.todo(id);
			const named = declaredKind(`${todo.title}\n${todo.body}`);
			const kind = named === undefined ? undefined : library.kinds[named];

			if (kind === undefined) {
				await host.ask({ id, text: "Which kind of work is this?", choices: Object.keys(library.kinds) });

				continue;
			}

			const run: Run = { kind, state: kind.machine.initial, log: [] };

			runs.set(id, run);
			starting += 1;

			try {
				await startStep(id, run);
			} finally {
				starting -= 1;
			}
		}
	};

	const finish = async (id: number): Promise<void> => {
		runs.delete(id);
		await settle();
	};

	return {
		/** hum became the Todo's owner (HU4): it starts the kind's first step, or waits its turn. */
		owned: async (id: number): Promise<void> => {
			queue.push(id);
			await settle();
		},

		/** A step's Agent ended with `result`: hum gives it to the kind's machine and starts the next step. */
		ended: async (agent: string, result: "done" | "error"): Promise<void> => {
			const found = [...runs].find(([, run]) => run.agent === agent);

			if (found === undefined) return;

			const [id, run] = found;
			const next = nextStep(run.kind, run.state, result, { touched: () => [], talks: true });

			run.agent = undefined;

			if (next === undefined || run.kind.machine.states[next]?.invoke === undefined) return finish(id);

			run.state = next;

			const { runCap } = await host.settings();

			if (runCapReached(run.log, runCap)) {
				const { question, choices } = runCapAsk(runCap);

				await host.ask({ id, text: question, choices });

				return finish(id);
			}

			await startStep(id, run);
		},
	};
};
