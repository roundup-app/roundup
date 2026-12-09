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
