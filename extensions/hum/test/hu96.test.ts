import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { loadLibrary } from "../src/library.ts";

const made: string[] = [];

const project = (files: Record<string, string>): string => {
	const dir = mkdtempSync(join(tmpdir(), "hu96-"));

	made.push(dir);

	for (const [name, text] of Object.entries(files)) {
		mkdirSync(join(dir, name, ".."), { recursive: true });
		writeFileSync(join(dir, name), text);
	}

	return dir;
};

afterEach(() => {
	for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const bundled = loadLibrary();

const bundledConfig = bundled.config;

if (bundledConfig === undefined) throw new Error("the bundled library holds a config");

const kind = JSON.parse(JSON.stringify(bundled.kinds.docs));

describe("HU96", () => {
	it("hu96_a_repo_hum_json_layers_over_the_defaults", () => {
		const dir = project({ ".hum/hum.json": JSON.stringify({ ownerLogins: ["ada"], paths: [{ glob: "ui/**", level: "low" }], kindLabels: { bug: "fix" }, checks: ["just ok"] }) });
		const config = loadLibrary(dir).config;

		expect(config).toMatchObject({ paths: [{ glob: "ui/**", level: "low" }], kindLabels: { bug: "fix" }, checks: ["just ok"] });
		expect(config?.levels).toEqual(bundledConfig.levels);
		expect(config?.maxFixRuns).toBe(bundledConfig.maxFixRuns);
	});

	it("hu96_a_repo_kind_adds_or_replaces_a_bundled_kind", () => {
		const dir = project({ ".hum/kinds/extra.json": JSON.stringify(kind), ".hum/kinds/docs.json": JSON.stringify({ ...kind, tiers: [] }) });
		const { kinds } = loadLibrary(dir);

		expect(Object.keys(kinds).sort()).toEqual([...Object.keys(bundled.kinds), "extra"].sort());
		expect(kinds.docs).not.toEqual(bundled.kinds.docs);
	});

	it("hu96_a_repo_role_file_replaces_the_bundled_one", () => {
		const { roles } = loadLibrary(project({ ".hum/roles/build.md": "mine" }));

		expect(roles.build).toBe("mine");
		expect(roles.plan).toBe(bundled.roles.plan);
	});

	it("hu96_no_repo_hum_dir_loads_the_defaults", () => {
		expect(loadLibrary(project({}))).toEqual(bundled);
	});

	it.each([
		[".hum/hum.json", JSON.stringify({ checks: "no" }), "checks"],
		[".hum/kinds/bad.json", JSON.stringify({ ...kind, tiers: "x" }), "tiers"],
		[".hum/hum.json", "{not json", "Expected"],
	])("hu96_an_invalid_repo_file_fails_loud_naming_the_file %s", (file, text, field) => {
		expect(() => loadLibrary(project({ [file]: text }))).toThrow(new RegExp(`${file}: ${field}`));
	});
});
