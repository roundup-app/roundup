import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { unlandedFiles } from "../src/index.ts";

it("hu113_a_staged_rename_is_named_once_by_its_new_path", () => {
	const dir = mkdtempSync(join(tmpdir(), "hu113-"));
	const git = (...args: string[]) => execFileSync("git", args, { cwd: dir });

	git("init", "-q");
	writeFileSync(join(dir, "a.md"), "one");
	git("add", ".");
	git("-c", "user.email=a@b", "-c", "user.name=a", "commit", "-qm", "x");
	git("mv", "a.md", "c.md");
	writeFileSync(join(dir, "d.md"), "new");

	expect(unlandedFiles(dir).sort()).toEqual(["c.md", "d.md"]);
});
