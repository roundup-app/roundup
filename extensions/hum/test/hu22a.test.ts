import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { kindMachine, nextStep } from "../src/machine.ts";
import { HumConfig, Kind } from "../src/schema.ts";

const read = (file: string) => JSON.parse(readFileSync(new URL(`../${file}`, import.meta.url), "utf8"));

describe("HU22a", () => {
	const fix = Kind.parse(read("defaults/kinds/fix.json"));

	it("hu22a_the_next_step_is_the_one_the_kind_names", () => {
		expect(() => kindMachine(fix)).not.toThrow();
		expect(HumConfig.parse(read("defaults/hum.json")).kinds).toContain("fix");

		const steps = [
			["reproducing", "done", "confirming"],
			["reproducing", "error", "stuck"],
			["confirming", "window-passed", "building"],
			["confirming", "done", "objecting"],
			["objecting", "answered", "reproducing"],
			["building", "done", "checking"],
			["checking", "done", "proving"],
			["checking", "error", "fixing"],
			["proving", "done", "reviewing"],
			["proving", "error", "fixing"],
			["fixing", "done", "checking"],
			["reviewing", "approve", "merging"],
			["reviewing", "request-changes", "fixing"],
			["reviewing", "needs-owner", "owner-review"],
			["owner-review", "owner-approved", "merging"],
			["owner-review", "owner-rejected", "fixing"],
			["merging", "merged", "done"],
		] as const;

		expect(steps.map(([state, result]) => nextStep(fix, state, result))).toEqual(steps.map(([, , next]) => next));
		expect(nextStep(fix, "building", "approve")).toBeUndefined();
	});

	it("hu22a_no_bun_call_remains", () => {
		const bun = new RegExp(`\\b${"Bun"}\\.|["']${"bun"}:`);
		const files = ["src", "test"].flatMap((dir) => readdirSync(new URL(`../${dir}`, import.meta.url), { recursive: true, encoding: "utf8" }).map((file) => join("..", dir, file)));
		const sources = files.filter((file) => /\.(ts|js|mjs|json)$/.test(file));

		expect(sources.length).toBeGreaterThan(3);
		expect(sources.filter((file) => bun.test(readFileSync(new URL(file, import.meta.url), "utf8")))).toEqual([]);
	});
});
