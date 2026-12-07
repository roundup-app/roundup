import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const css = readFileSync(join(__dirname, "popup-motion.css"), "utf8");

const rules = css.split("}").filter(rule => rule.includes("[data-starting-style]"));

it("u3010b_every_popup_has_a_starting_style_rule", () => {
  for (const selector of [".app-menu", ".app-popover", ".app-select-list", ".app-combobox-list"]) expect(rules.some(rule => rule.includes(selector)), selector).toBe(true);
});

it("u3010b_each_popup_stylesheet_shares_the_rule", () => {
  for (const file of ["Menu", "Popover", "Select", "Combobox"]) expect(readFileSync(join(__dirname, `${file}.css`), "utf8")).toContain('@import "./popup-motion.css"');
});
