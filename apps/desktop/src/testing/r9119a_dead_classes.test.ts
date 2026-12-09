import { globSync, readFileSync } from "node:fs";
import postcss from "postcss";
import { expect, test } from "vitest";
import { deadClassRules, setCommand } from "./deadClasses";

const run = async (css: string, from: string, build: boolean) => {
  setCommand(build ? "build" : "serve");

  return (await postcss([deadClassRules().postcss]).process(css, { from })).css;
};

const css = ".rail-nowhere-ever { a: b } .rail-nowhere-ever:has(.y) { c: d } .milkdown-thing { e: f }";

test("r9119a_dead_classes drops rules naming an App class no source spells, in the production build only", async () => {
  const built = await run(css, "/app/src/x.css", true);

  expect(built).not.toContain("rail-nowhere-ever");
  expect(built).toContain(".milkdown-thing");
  expect(await run(css, "/app/src/x.css", false)).toBe(css);
  expect(await run(css, "/app/node_modules/pkg/x.css", true)).toBe(css);
});

test("r9119a_dead_classes keeps :is() arguments that are live and rules naming a class Milkdown emits", async () => {
  const built = await run(".line :is(.ink-count, .folded-agents-nowhere) { a: b } :is(.app-dialog, .app-nowhere-ever) { c: d } .top-bar-inner { e: f } :not(.rail-nowhere-ever) { g: h }", "/app/src/x.css", true);

  expect(built).toContain(".line :is(.ink-count)");
  expect(built).toContain(":is(.app-dialog)");
  expect(built).toContain(".top-bar-inner");
  expect(built).toContain(":not(.rail-nowhere-ever)");
});

test("r9119a_dead_classes drops no class from the real sheets that Crepe emits at runtime", async () => {
  const crepe = globSync("node_modules/@milkdown/crepe/lib/**/*.js").map(file => readFileSync(file, "utf8")).join("\n");
  const names = (sheet: string) => new Set([...sheet.matchAll(/(?<![\w-])\.(-?[a-zA-Z_][\w-]*)/g)].map(found => found[1] ?? ""));

  for (const file of globSync("src/**/*.css")) {
    const source = readFileSync(file, "utf8");
    const before = names(source);
    const after = names(await run(source, `/app/${file}`, true));

    for (const name of before) if (!after.has(name)) expect(crepe, `${file} lost .${name}`).not.toContain(name);
  }
});
