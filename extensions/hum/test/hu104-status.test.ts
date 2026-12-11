import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { unlandedFiles } from "../src/index.ts";

it("hu104_a_stray_edit_names_its_whole_path", () => {
	const dir = mkdtempSync(join(tmpdir(), "hu104-"));
	const git = (...args: string[]) => execFileSync("git", args, { cwd: dir });

	git("init", "-q");
	writeFileSync(join(dir, "a.md"), "one");
	git("add", ".");
	git("-c", "user.email=a@b", "-c", "user.name=a", "commit", "-qm", "x");
	writeFileSync(join(dir, "a.md"), "two");
	writeFileSync(join(dir, "b.md"), "new");

	expect(unlandedFiles(dir).sort()).toEqual(["a.md", "b.md"]);
});
