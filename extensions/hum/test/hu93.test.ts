import { readFileSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { type Row, panelOf, type Wait } from "../src/panel.ts";
import { rowsOf } from "./panel.ts";

const KEPT = new URL("panels.json", import.meta.url);

const row = (todo: number, state: Row["state"], chip: string, over: Partial<Row> = {}): Row => ({ todo, title: `Todo ${todo}`, state, chip, ...over });

const chart = { states: [{ id: "queued", label: "queued", visits: 1 }, { id: "building", label: "building", visits: 1, open: { agent: "agent-1" } }, { id: "checking", label: "checking", visits: 1, open: { agent: "agent-2" } }], arrows: [{ from: "queued", to: "building", taken: true }, { from: "building", to: "checking", taken: true }], current: "checking" };

const track = { chart, agent: "agent-2" };

const wait = (todo: number, over: Partial<Wait> = {}): Wait => ({ todo, title: `Todo ${todo}`, text: "Which kind of work is this?", choices: ["docs", "fix"], steps: [], at: 0, step: "", cap: undefined, ...over });

const states = (visits: number[], at: number) =>
	["queued", "building", "checking", "stuck"].map((id, index) => {
		const state = { id, label: id, visits: visits[index] ?? 0 };

		return index > 0 && index <= at && id !== "stuck" ? Object.assign(state, { open: { agent: `agent-${index}` } }) : state;
	});

const arrows = (taken: boolean[]) => [["queued", "building"], ["building", "checking"], ["checking", "building"], ["checking", "stuck"]].map(([from = "", to = ""], index) => ({ from, to, taken: taken[index] ?? false }));

/** Each chart shape: running, stuck, landed, repeated and with no path. */
const charts = [
	{ states: states([1, 1, 1, 0], 2), arrows: arrows([true, true]), current: "checking" },
	{ states: states([1, 1, 1, 1], 2), arrows: arrows([true, true, false, true]), current: "stuck" },
	{ states: states([1, 1, 1, 0], 2), arrows: arrows([true, true]) },
	{ states: states([1, 2, 2, 0], 2), arrows: arrows([true, true, true]), current: "building" },
	{ states: states([0, 0, 0, 0], 0), arrows: arrows([]), current: "checking" },
];

/** Every shape of panel hum builds: the empty one, a row of each state, a question and the run cap's. */
const drawn = () => [
	panelOf([], []),
	panelOf([], [row(1, "stuck", "stuck: build ended, no step started"), row(2, "running", "building"), row(3, "queued", "queued"), row(4, "waiting", "waits on #3"), row(5, "landed", "landed")]),
	panelOf([wait(6)], [row(6, "queued", "queued")]),
	panelOf([wait(7, { text: "Run cap reached", choices: [], steps: ["building", "checking"], at: 1, step: "checking", cap: { runs: 8 } })], [row(7, "running", "checking", { kind: "docs", ...track })]),
	panelOf([], [row(8, "running", "checking", { kind: "docs", ...track }), row(9, "landed", "worktree holds unlanded changes: a.md", { kind: "docs", unlanded: ["a.md"], ...track }), row(10, "landed", "landed"), row(11, "waiting", "waits on #8")]),
	panelOf([wait(12)], [row(12, "stuck", "stuck: check failed after 3 tries", { kind: "fix" })]),
	panelOf([], [row(13, "running", "checking", { chart: charts[0] }), row(14, "stuck", "stuck: x", { chart: charts[1] }), row(15, "landed", "landed", { chart: charts[2] }), row(16, "running", "building", { chart: charts[3] }), row(17, "running", "checking", { chart: charts[4] })]),
];

describe("HU93", () => {
	it("hu93_a_row_chip_is_a_chip_element", () => {
		const panel = panelOf([], [row(249, "queued", "queued")]);
		const element = panel.elements["wait-249"];

		expect(element?.kind === "wait-row" && element.chip != null ? panel.elements[element.chip]?.kind : undefined).toBe("chip");
		expect(rowsOf(panel)).toEqual([{ title: "#249 Todo 249", chip: "queued" }]);
	});

	// The Daemon's own check runs over this file: `hu93_the_daemon_accepts_every_panel_hum_builds` in the Daemon crate. Run with UPDATE_PANELS=1 to write it.
	it("hu93_the_kept_panels_are_what_hum_builds", () => {
		if (process.env.UPDATE_PANELS === "1") writeFileSync(KEPT, `${JSON.stringify(drawn(), null, 2)}\n`);

		expect(JSON.parse(readFileSync(KEPT, "utf8"))).toEqual(drawn());
	});
});
