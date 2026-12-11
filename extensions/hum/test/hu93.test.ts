import { readFileSync, writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { type Row, panelOf, type Wait } from "../src/panel.ts";
import { rowsOf } from "./panel.ts";

const KEPT = new URL("panels.json", import.meta.url);

const row = (todo: number, state: Row["state"], chip: string, over: Partial<Row> = {}): Row => ({ todo, title: `Todo ${todo}`, state, chip, ...over });

const track = { steps: ["queued", "building", "checking"], at: 2, agents: { building: "agent-1", checking: "agent-2" } };

const wait = (todo: number, over: Partial<Wait> = {}): Wait => ({ todo, title: `Todo ${todo}`, text: "Which kind of work is this?", choices: ["docs", "fix"], steps: [], at: 0, step: "", cap: undefined, ...over });

/** Every shape of panel hum builds: the empty one, a row of each state, a question and the run cap's. */
const drawn = () => [
	panelOf([], []),
	panelOf([], [row(1, "stuck", "stuck: build ended, no step started"), row(2, "running", "building"), row(3, "queued", "queued"), row(4, "waiting", "waits on #3"), row(5, "landed", "landed")]),
	panelOf([wait(6)], [row(6, "queued", "queued")]),
	panelOf([wait(7, { text: "Run cap reached", choices: [], steps: ["building", "checking"], at: 1, step: "checking", cap: { runs: 8 } })], [row(7, "running", "checking", { kind: "docs", track })]),
	panelOf([], [row(8, "running", "checking", { kind: "docs", track }), row(9, "landed", "worktree holds unlanded changes: a.md", { kind: "docs", unlanded: ["a.md"], track }), row(10, "landed", "landed"), row(11, "waiting", "waits on #8")]),
	panelOf([wait(12)], [row(12, "stuck", "stuck: check failed after 3 tries", { kind: "fix" })]),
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
