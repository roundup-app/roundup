import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { expect, it } from "vitest";

it("u3010c_the_lint_fails_a_keyframe_or_transition_on_a_layout_property", () => {
  const cli = resolve(dirname(createRequire(import.meta.url).resolve("stylelint")), "../bin/stylelint.mjs");

  for (const [code, exit] of [
    ["@keyframes open { from { height: 0 } to { height: 1rem } }", 2],
    ["@keyframes open { from { stroke-dashoffset: 1 } to { stroke-dashoffset: 0 } }", 2],
    [".a { transition: opacity var(--duration-todo), margin-left var(--duration-todo) }", 2],
    [".a { transition-property: background-size }", 2],
    ["@keyframes open { from { opacity: 0; transform: translateX(0) } to { opacity: 1 } }", 0],
    [".a { height: 1rem; transition: opacity var(--duration-todo) }", 0],
  ] as const) {
    const result = spawnSync(process.execPath, [cli, "--stdin", "--stdin-filename", "/tmp/apps/desktop/src/ui/probe.css", "--config", "../../stylelint.config.mjs"], { input: code, encoding: "utf8" });
    expect(result.status, result.stderr + result.stdout).toBe(exit);

    if (exit === 2) expect(result.stdout + result.stderr).toContain("roundup/compositor-only-motion");
  }
});
