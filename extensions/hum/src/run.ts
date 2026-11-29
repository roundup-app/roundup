import type { Panel } from "../../../contracts/generated/extension/Panel";
import { nextStep } from "./machine.ts";
import { type CapEntry, runCapAsk, runCapReached, runsSinceAnswer } from "./run-cap.ts";
import { panelOf, type Wait } from "./panel.ts";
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
	readonly send: (agent: string, body: string) => Promise<void>;
	/** HU28: draws the panel of the open questions. */
	readonly show?: (panel: Panel) => Promise<void>;
	readonly has: (agent: string) => Promise<boolean>;
	readonly openPr: (change: ReadyChange) => Promise<{ readonly number: number }>;
	readonly armAutoMerge: (number: number) => Promise<void>;
};

/** A pushed branch and its summary, which a CI step is ready to land (HU27). */
export type ReadyChange = { readonly branch: string; readonly base: string; readonly title: string; readonly body: string };

/** What the user answered a question with (HU4): a written text, or the label of a choice. */
export type Answer = { readonly text?: string; readonly choice?: string };

/** The kinds by name, and each role's prompt by the name a step's `invoke.src` gives. */
export type Library = { readonly kinds: Readonly<Record<string, Kind>>; readonly roles: Readonly<Record<string, string>> };

type Run = { readonly kind: Kind; state: string; agent?: string; waiting?: string; readonly log: CapEntry[] };

const KIND_LINE = /^Kind:\s*(\S+)\s*$/m;

/** The kind a Todo's text names with a `Kind: <name>` line. */
const declaredKind = (text: string): string | undefined => KIND_LINE.exec(text)?.[1];

const interactionOf = (kind: Kind, state: string) => {
	const node = kind.machine.states[state];

	return node?.invoke === undefined ? node?.meta?.interaction : undefined;
};

const branchOf = (todo: number): string => `hum/${todo}`;

/**
 * hum's runs of the Todos it owns. Each call is an event (`owned`, `ended`); hum sets no timer,
 * so a Todo past the Todos-at-once setting waits in `queue` until an event frees a place.
 */
export const createRuns = (host: Host, library: Library) => {
	const runs = new Map<number, Run>();
	const queue: number[] = [];
	const open = new Map<number, Wait>();
	let starting = 0;

	const redraw = async (): Promise<void> => {
		await host.show?.(panelOf([...open.values()]));
	};

	const ask = async (id: number, run: Run | undefined, text: string, choices: readonly string[], cap?: Wait["cap"]): Promise<void> => {
		const todo = await host.todo(id);
		const steps = run === undefined ? [] : Object.keys(run.kind.machine.states);

		open.set(id, { todo: id, title: todo.title, text, choices, steps, at: Math.max(0, steps.indexOf(run?.state ?? "")), step: run?.state ?? "", cap });
		await host.ask({ id, text, choices });
		await redraw();
	};

	const close = async (id: number): Promise<void> => {
		if (open.delete(id)) await redraw();
	};

	const promptOf = async (todo: TodoText, role: string): Promise<string> => {
		const pads = await Promise.all(todo.refs.map(async (ref) => `## ${ref}\n${await host.pad(ref)}`));

		return [library.roles[role] ?? `Step: ${role}`, `# ${todo.title}\n${todo.body}`, ...pads].join("\n\n");
	};

	const startStep = async (id: number, run: Run, answer?: string): Promise<void> => {
		const todo = await host.todo(id);
		const prompt = await promptOf(todo, run.kind.machine.states[run.state]?.invoke?.src ?? run.state);
		const agent = await host.spawn({ prompt: answer === undefined ? prompt : `${prompt}\n\n## The user's answer\n${answer}`, name: `${todo.title} · ${run.state}`.slice(0, 42), todo: id, worktree: { branch: branchOf(id) } });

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
				await ask(id, undefined, "Which kind of work is this?", Object.keys(library.kinds));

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

	const advance = async (id: number, run: Run, next: string | undefined, agent?: string, answer?: string): Promise<void> => {
		if (next === undefined) return finish(id);

		const interaction = interactionOf(run.kind, next);

		if (interaction !== undefined) {
			run.state = next;
			run.waiting = agent;
			await ask(id, run, interaction.label, interaction.choices?.map((c) => c.label) ?? []);

			return;
		}

		if (run.kind.machine.states[next]?.invoke === undefined) return finish(id);

		run.state = next;

		const { runCap } = await host.settings();

		if (runCapReached(run.log, runCap)) {
			const { question, choices } = runCapAsk(runCap);

			await ask(id, run, question, choices, { runs: runsSinceAnswer(run.log) });

			return finish(id);
		}

		await startStep(id, run, answer);
	};

	return {
		/** A CI step pushed its branch and could not open the pull request (HU27): roundup opens it through the user's `gh`, and arms auto-merge once it is open. */
		ready: async (change: ReadyChange): Promise<void> => {
			const { number } = await host.openPr(change);

			await host.armAutoMerge(number);
		},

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
			const waiting = run.agent;

			run.agent = undefined;

			return advance(id, run, next, waiting);
		},

		/** The user answered the question hum asked on the Todo (HU5): a still living waiting Agent gets it as a Message, a new step gets it in its prompt where roundup ended the Agent, and the machine takes its answer event. */
		answered: async (id: number, answer: Answer): Promise<void> => {
			const run = runs.get(id);
			const interaction = run && interactionOf(run.kind, run.state);

			await close(id);

			if (run === undefined || interaction === undefined) return;

			const event = answer.choice === undefined ? interaction.textEvent : interaction.choices?.find((c) => c.label === answer.choice)?.event.type;
			const next = event === undefined ? undefined : nextStep(run.kind, run.state, event, { touched: () => [], talks: true });

			if (next === undefined) return;

			const said = answer.choice ?? answer.text ?? "";
			const living = run.waiting !== undefined && (await host.has(run.waiting));

			if (living && run.waiting !== undefined) await host.send(run.waiting, said);

			run.waiting = undefined;
			run.log.push("answered");

			return advance(id, run, next, undefined, living ? undefined : said);
		},

		/** The user or an Agent took the Todo back, or its lease lapsed (HU4): roundup stopped the Agents, and hum drops the Todo's run and starts nothing more for it. */
		dropped: async (id: number): Promise<void> => {
			const at = queue.indexOf(id);

			if (at >= 0) queue.splice(at, 1);

			await close(id);

			if (runs.has(id)) await finish(id);
		},
	};
};
