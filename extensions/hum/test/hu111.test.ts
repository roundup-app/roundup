import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { watchLibrary } from "../src/library.ts";

const made: string[] = [];

const dir = (): string => {
	const made1 = mkdtempSync(join(tmpdir(), "hu111-"));

	made.push(made1);
	mkdirSync(join(made1, ".hum"));

	return made1;
};

const write = (root: string, value: string): void => writeFileSync(join(root, ".hum", "hum.json"), value);

afterEach(() => {
	for (const root of made.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe("HU111", () => {
	it("hu111_a_corrected_file_is_read_by_the_next_cycle", () => {
		const root = dir();
		const watch = watchLibrary(root);

		write(root, '{"checks":"no"}');
		expect(() => watch.read()).toThrow(/hum\.json: checks/);
		expect(() => watch.read()).toThrow(/hum\.json: checks/);

		write(root, '{"readyLabel":"go"}');
		expect(watch.read().config?.readyLabel).toBe("go");
	});

	it("hu111_an_edited_file_is_read_by_the_next_cycle", () => {
		const root = dir();
		const watch = watchLibrary(root);

		write(root, '{"readyLabel":"one"}');
		expect(watch.read().config?.readyLabel).toBe("one");

		write(root, '{"readyLabel":"two","ownerLogins":["ada"]}');
		expect(watch.read().config).toMatchObject({ readyLabel: "two", ownerLogins: ["ada"] });
	});

	it("hu111_a_file_that_turns_invalid_fails_loud_then_recovers", () => {
		const root = dir();
		const watch = watchLibrary(root);

		write(root, '{"readyLabel":"one"}');
		const good = watch.read();

		write(root, '{"readyLabel":"two","checks":"no"}');
		expect(() => watch.read()).toThrow(/hum\.json: checks/);

		write(root, '{"readyLabel":"three"}');
		expect(watch.read().config?.readyLabel).toBe("three");
		expect(good.config?.readyLabel).toBe("one");
	});

	it("hu111_an_unchanged_directory_is_not_reloaded", () => {
		const root = dir();
		const watch = watchLibrary(root);

		write(root, '{"readyLabel":"one"}');
		expect(watch.read()).toBe(watch.read());
	});
});
