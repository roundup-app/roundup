import type { Chart } from "./panel.ts";
import type { Kind } from "./schema.ts";

export type Held = {
	readonly unlanded?: readonly string[] | undefined;
	readonly state: string;
	readonly held?: "stuck" | "cap" | undefined;
	readonly why?: string | undefined;
	readonly kind?: Kind;
	readonly agents?: Readonly<Record<string, string>> | undefined;
	readonly visits?: Readonly<Record<string, number>> | undefined;
	readonly taken?: readonly (readonly [string, string])[] | undefined;
	readonly entered?: string | undefined;
};

type Node = Kind["machine"]["states"][string];

type Path = { visits?: Record<string, number> | undefined; taken?: [string, string][] | undefined; entered?: string | undefined };

/** HU117: the run enters `states` one after the other from `from`: each is counted, each arrow taken is kept once, and the last state is `entered`; `queued` is counted at the first. */
export const enter = (run: Path, from: string, states: readonly string[]): void => {
	const visits = (run.visits ??= {});
	const taken = (run.taken ??= []);
	let before = from;

	if (from === "queued") visits.queued = (visits.queued ?? 0) + 1;

	for (const state of states) {
		visits[state] = (visits[state] ?? 0) + 1;

		if (!taken.some(([a, b]) => a === before && b === state)) taken.push([before, state]);
		before = state;
	}

	run.entered = before;
};

/** The states a node moves to, whichever way it moves. */
const targetsOf = (node: Node): string[] => {
	const targets: string[] = [];

	for (const moves of [node.invoke?.onDone, node.invoke?.onError, ...Object.values(node.on ?? {}), node.always, ...Object.values(node.after ?? {}), node.onTimeout]) {
		for (const move of moves ?? []) if (move.target !== undefined) targets.push(move.target);
	}

	if (node.meta?.skip !== undefined) targets.push(node.meta.skip.target);

	return targets;
};

/** The exits of a kind: the states tagged `stuck` and the targets of a `run-cap` event. */
const exitsOf = (nodes: Kind["machine"]["states"]): Set<string> => {
	const exits = new Set<string>();

	for (const [name, node] of Object.entries(nodes)) {
		if (node.tags?.includes("stuck")) exits.add(name);

		for (const move of node.on?.["run-cap"] ?? []) if (move.target !== undefined) exits.add(move.target);
	}

	return exits;
};

/** HU117: the kind drawn whole from the run's own record. A state or arrow the kind no longer has is left out, and an exit only once the run has entered it. */
export const chartOf = (kind: Kind, run: Held, current: string | undefined): Chart => {
	const nodes = kind.machine.states;
	const visits = run.visits ?? {};
	const exits = exitsOf(nodes);
	const shown = (name: string): boolean => name === "queued" || (name in nodes && (!exits.has(name) || (visits[name] ?? 0) > 0 || name === current));
	const was = (from: string, to: string): boolean => run.taken?.some(([a, b]) => a === from && b === to) ?? false;
	const arrows: Chart["arrows"] = [];

	for (const [from, to] of [["queued", kind.machine.initial], ...Object.entries(nodes).flatMap(([name, node]) => targetsOf(node).map((target) => [name, target]))] as const) {
		if (shown(from) && shown(to) && !arrows.some((arrow) => arrow.from === from && arrow.to === to)) arrows.push({ from, to, taken: was(from, to) });
	}

	const states: Chart["states"] = [];

	for (const id of ["queued", ...Object.keys(nodes)]) {
		if (!shown(id)) continue;

		const agent = run.agents?.[id];
		const state: Chart["states"][number] = { id, label: id, visits: visits[id] ?? 0 };

		if (agent !== undefined && ((visits[id] ?? 0) > 0 || id === current)) state.open = { agent };

		states.push(state);
	}

	const chart: Chart = { states, arrows };

	if (current !== undefined) chart.current = current;

	return chart;
};
