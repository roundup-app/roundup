import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { loadLibrary } from "../src/library.ts";

const made: string[] = [];

const project = (files: Record<string, string>): string => {
	const dir = mkdtempSync(join(tmpdir(), "hu110-"));

	made.push(dir);

	for (const [name, value] of Object.entries(files)) {
		mkdirSync(join(dir, name, ".."), { recursive: true });
		writeFileSync(join(dir, name), value);
	}

	return dir;
};

afterEach(() => {
	for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const CAP = `${"token"}${"Cap"}`;

const kind = JSON.parse(JSON.stringify(loadLibrary().kinds.docs));

const cli = { schemaVersion: 3, measureWindow: 5, runSlots: 2, runPlaces: [], integrations: {}, commitIdentity: {}, measuredModels: [] };

describe("HU110", () => {
	it("hu110_the_standalone_cli_keys_load_and_are_unused", () => {
		const { config, kinds } = loadLibrary(project({ ".hum/hum.json": JSON.stringify({ ...cli, ownerLogins: ["ada"] }), ".hum/kinds/extra.json": JSON.stringify({ ...kind, [CAP]: 9 }) }));

		expect(config?.ownerLogins).toEqual(["ada"]);
		expect(Object.keys(config ?? {})).not.toContain("measureWindow");
		expect(kinds.extra).toEqual(kind);
	});

	it.each([
		[".hum/hum.json", { ...cli, nope: 1 }, "nope"],
		[".hum/kinds/bad.json", { ...kind, [CAP]: 9, nope: 1 }, "nope"],
	])("hu110_an_unknown_key_still_fails_naming_it %s", (file, value, key) => {
		expect(() => loadLibrary(project({ [file]: JSON.stringify(value) }))).toThrow(new RegExp(`${file}.*${key}`));
	});
});
