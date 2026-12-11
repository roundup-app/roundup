import type { Chart, Row } from "./panel.ts";
import { chartOf, type Held } from "./chart.ts";
import type { Kind } from "./schema.ts";

/** HU89: the first sentence of a refusal, cut to about twelve words. */
export const brief = (text: string): string => {
	const words = (text.split(/(?<=[.!?])\s/)[0] ?? text).replace(/\.$/, "").split(/\s+/);

	return words.length > 12 ? `${words.slice(0, 12).join(" ")}…` : words.join(" ");
};

/** HU66: the row's word for a landing whose push to the remote failed. */
export const UNPUSHED = "landed locally, not pushed";

/** What hum knows of its Todos, by the place each is in. */
type Places = {
	readonly landed: ReadonlySet<number>;
	readonly runs: ReadonlyMap<number, Held>;
	readonly parked: ReadonlyMap<number, Held>;
	readonly unmoved: ReadonlyMap<number, Held>;
	readonly waiting: ReadonlySet<number>;
	readonly ended: ReadonlyMap<number, Held>;
	readonly onCi: ReadonlyMap<number, { readonly step: string }>;
};

/** HU88: the row of an owned Todo: its state and the word that tells it. */
export const rowOf = async (id: number, at: Places, todo: (id: number) => Promise<{ title: string; blockers?: readonly number[] | undefined }>, nameOf: (kind: Kind) => string = () => ""): Promise<Row> => {
	const held = at.parked.get(id) ?? at.unmoved.get(id);
	const run = at.runs.get(id) ?? held ?? at.ended.get(id);
	const step = run?.state ?? at.onCi.get(id)?.step ?? "";
	const { title, blockers = [] } = await todo(id);
	const stuck = held !== undefined && (at.unmoved.has(id) || held.held === "stuck");
	const state = at.landed.has(id) ? "landed" : stuck ? "stuck" : at.waiting.has(id) ? "waiting" : run === undefined && !at.onCi.has(id) ? "queued" : "running";
	const by = blockers.find((blocker) => !at.landed.has(blocker)) ?? blockers[0];
	const unlanded = at.ended.get(id)?.unlanded ?? [];
	const chip = state === "landed" && unlanded.length > 0 ? `worktree holds unlanded changes: ${unlanded.join(", ")}` : state === "stuck" && held?.why === UNPUSHED ? UNPUSHED : state === "stuck" ? `stuck: ${held?.why ?? `${step} ended, no step started`}` : state === "running" ? step : state === "waiting" ? (by === undefined ? "waits" : `waits on #${by}`) : state;

	const steps = run?.kind === undefined ? [] : ["queued", ...Object.keys(run.kind.machine.states)];
	const now = steps.indexOf(run?.state ?? "");
	const agent = steps.slice(0, now + 1).findLast((name) => run?.agents?.[name] !== undefined);
	const entered = run?.taken?.at(-1)?.[1];
	const here = state === "landed" ? undefined : state === "stuck" && entered !== undefined ? entered : run?.state;
	const current = here !== undefined && here !== "queued" && run?.kind?.machine.states[here] !== undefined ? here : undefined;
	const chart = run?.kind === undefined ? undefined : chartOf(run.kind, run, current);

	const name = run?.kind === undefined ? "" : nameOf(run.kind);

	return { todo: id, title, state, chip, chart, agent: agent === undefined ? undefined : run?.agents?.[agent], kind: name === "" ? undefined : name, unlanded: state === "landed" ? unlanded : undefined };
};
