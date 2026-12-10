import type { Element } from "../../../contracts/generated/extension/Element";
import type { Panel } from "../../../contracts/generated/extension/Panel";

/** An open question of hum on a Todo, and for a run-cap question the runs it counts. */
export type Wait = {
	readonly todo: number;
	readonly title: string;
	readonly text: string;
	readonly choices: readonly string[];
	readonly steps: readonly string[];
	readonly at: number;
	readonly step: string;
	readonly cap: { readonly runs: number } | undefined;
};

const answer = (todo: number, choice: string): Element => ({ kind: "button", label: choice, action: { name: "answer", args: {}, answer: { todo, choice } } });

const quiet = (todo: number): Element => ({ kind: "button", label: "Write a note", icon: "square-pen", action: { name: "ask", args: {}, ask: { item: String(todo) } } });

const stop = (todo: number): Element => ({ kind: "button", label: "Stop", icon: "square-stop", action: { name: "answer", args: {}, answer: { todo, choice: "Stop" } } });

const addWait = (elements: Panel["elements"], each: Wait): void => {
	const id = `wait-${each.todo}`;
	const runs = each.cap?.runs;
	const choices = each.choices.map((choice) => answer(each.todo, choice));
	const buttons: [string, Element][] = [];

	if (runs === undefined) {
		choices.forEach((button, index) => buttons.push([`${id}-choice-${index}`, button]));
		buttons.push([`${id}-note`, quiet(each.todo)]);
	} else {
		buttons.push([`${id}-continue`, answer(each.todo, "Continue")], [`${id}-stop`, stop(each.todo)]);
	}

	const children = [`${id}-head`];

	if (runs !== undefined) children.push(`${id}-track`, `${id}-cap`, `${id}-runs`);

	children.push(`${id}-actions`);

	elements[id] = { kind: "wait-row", icon: runs === undefined ? "message-circle-question" : "gauge", title: each.text, children };
	elements[`${id}-head`] = { kind: "decision-head", question: each.text, reason: `#${each.todo} ${each.title}` };

	if (runs !== undefined) {
		elements[`${id}-track`] = { kind: "step-track", steps: [...each.steps], at: each.at, passed: [], actions: [], tone: "amber", label: "run cap" };
		elements[`${id}-cap`] = { kind: "fact-row", icon: "gauge", label: "Run cap", glyph: "none", value: "reached", mono: false, note: "Project setting", tone: "amber" };
		elements[`${id}-runs`] = { kind: "fact-row", icon: "history", label: "Runs", glyph: "none", value: String(runs), mono: false, note: "since your last answer" };
	}

	elements[`${id}-actions`] = { kind: "action-bar", default: buttons[0]?.[0] ?? "", children: buttons.map(([key]) => key) };

	for (const [key, button] of buttons) elements[key] = button;
};

/** HU88: a Todo hum owns, its state and the word that tells it. */
export type Row = {
	readonly todo: number;
	readonly title: string;
	readonly state: "stuck" | "running" | "queued" | "waiting" | "landed";
	readonly chip: string;
	readonly track?: Track | undefined;
};

/** HU105: the states of a Todo's kind in order, where the run is, and the Agent each state started. */
export type Track = { readonly steps: readonly string[]; readonly at: number; readonly agents: Readonly<Record<string, string>> };

const ORDER: readonly Row["state"][] = ["stuck", "running", "queued", "waiting", "landed"];

/** HU88–HU90: the head, each open question above the rows (HU28), and one row for each Todo hum owns. */
export const panelOf = (waits: readonly Wait[], rows: readonly Row[]): Panel => {
	if (rows.length === 0 && waits.length === 0) return { root: "root", elements: { root: { kind: "stack", children: ["empty"] }, empty: { kind: "text", text: "hum builds the Todos you give it, one step at a time." } } };

	const sorted = rows.toSorted((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || a.todo - b.todo);
	const landed = rows.filter((row) => row.state === "landed").length;
	const children = ["head", ...(waits.length === 0 ? [] : ["needs", ...waits.map((each) => `wait-${each.todo}`)]), ...sorted.map((row) => `row-${row.todo}`)];
	const elements: Panel["elements"] = { root: { kind: "stack", children }, head: { kind: "heading", text: `hum · ${landed} of ${rows.length} landed` } };

	if (waits.length > 0) elements.needs = { kind: "heading", text: "NEEDS YOU" };

	for (const each of waits) addWait(elements, each);

	for (const row of sorted) {
		const track = row.track;

		elements[`row-${row.todo}`] = { kind: "row", title: `#${row.todo} ${row.title}`, chip: `row-${row.todo}-chip`, children: track === undefined ? [] : [`row-${row.todo}-track`] };

		if (track !== undefined) {
			const reached = (index: number): string | undefined => (index <= track.at ? track.agents[track.steps[index] ?? ""] : undefined);

			const actions = track.steps.map((_, index) => {
				const agent = reached(index);

				return agent === undefined ? null : { name: "open", args: {}, open: { agent } };
			});

			elements[`row-${row.todo}-track`] = { kind: "step-track", steps: [...track.steps], at: track.at, passed: track.steps.flatMap((_, index) => (index < track.at ? [index] : [])), actions, label: "steps" };
		}

		elements[`row-${row.todo}-chip`] = { kind: "chip", text: row.chip, tone: row.state === "stuck" ? "fault" : row.state === "waiting" ? "waiting" : "neutral" };
	}

	return { root: "root", elements };
};
