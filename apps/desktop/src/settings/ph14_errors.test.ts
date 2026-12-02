import { readdirSync, readFileSync } from "node:fs";
import { expect, it } from "vitest";

it("ph14_settings_handlers_pass_their_error_on", () => {
  const dropped = readdirSync(import.meta.dirname)
    .filter(file => /\.tsx?$/.test(file) && !file.includes(".test."))
    .flatMap(file => {
      const source = readFileSync(`${import.meta.dirname}/${file}`, "utf8");

      return [...source.matchAll(/catch\s*\{|\.catch\(\s*\(\s*(?::\s*\w+\[\]\s*)?\)\s*(?::\s*[\w[\]]+\s*)?=>|catch\s*\(\s*_/g)].map(match => `${file}: ${match[0]}`);
    });

  expect(dropped).toEqual([]);
});
