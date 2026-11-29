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

	if (runs !== undefined) children.push(`${id}-history`);

	elements[id] = { kind: "wait-row", icon: runs === undefined ? "message-circle-question" : "gauge", title: each.text, children };
	elements[`${id}-head`] = { kind: "decision-head", question: each.text, reason: `#${each.todo} ${each.title}` };

	if (runs !== undefined) {
		elements[`${id}-track`] = { kind: "step-track", steps: [...each.steps], at: each.at, passed: [], tone: "amber", label: `${each.step} · run cap` };
		elements[`${id}-cap`] = { kind: "fact-row", icon: "gauge", label: "Run cap", glyph: "none", value: "reached", mono: false, note: `${runs} runs · Project setting`, tone: "amber" };
		elements[`${id}-runs`] = { kind: "fact-row", icon: "history", label: "Runs", glyph: "none", value: String(runs), mono: false, note: "since your last answer" };
		elements[`${id}-history`] = { kind: "history-fold", summary: `${runs} runs · no pull request`, outcomes: [], recent: [], earlier: 0 };
	}

	elements[`${id}-actions`] = { kind: "action-bar", default: buttons[0]?.[0] ?? "", children: buttons.map(([key]) => key) };

	for (const [key, button] of buttons) elements[key] = button;
};

/** HU28: each open question is a wait; its choices answer it, and a note goes through the Ask bar. */
export const panelOf = (waits: readonly Wait[]): Panel => {
	const elements: Panel["elements"] = { root: { kind: "stack", children: waits.map((each) => `wait-${each.todo}`) } };

	for (const each of waits) addWait(elements, each);

	return { root: "root", elements };
};
