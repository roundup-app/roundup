import { globSync, readFileSync } from "node:fs";
import type { Plugin as PostcssPlugin } from "postcss";
import type { ConfigEnv, Plugin, UserConfig } from "vite";

let production = false;

let sources: string | undefined;

// Libraries emit classes the sources never spell (milkdown, ProseMirror, xterm, OverlayScrollbars), so only the App's own prefixes can be judged dead.
const owned = /^(?:rail|shelf|todo|row|folded|storage|note|triage|top-bar|pad|ink|app|bubble|drawer)-/;

const live = (name: string) => {
  if (!owned.test(name)) return true;

  sources ??= globSync("src/**/*.{ts,tsx}", { exclude: file => /\.test\.tsx?$/.test(file) || file.startsWith("src/testing/") }).concat("index.html").map(file => readFileSync(file, "utf8")).join("\n");

  if (sources.includes(name)) return true;

  const dash = name.lastIndexOf("-");

  return dash > 0 && sources.includes(`${name.slice(0, dash + 1)}\${`);
};

/** R9119a: a rule whose selector needs a class no source file names can never match, yet every open's style recalculation tests it. Only the production build drops them, since dev HMR adds classes after the sheet loads. */
export const setCommand = (command: string) => { production = command === "build"; };

export const deadClassRules = () => ({
  vite: { name: "roundup-dead-class-rules", config: (_config: UserConfig, env: ConfigEnv) => { setCommand(env.command); } } satisfies Plugin,
  postcss: {
    postcssPlugin: "roundup-dead-class-rules",
    Once(root) {
      const file = root.source?.input.file ?? "";

      if (!production || file.includes("/node_modules/") || !file.includes("/src/")) return;

      root.walkRules(rule => {
        if (rule.parent?.type === "atrule" && rule.parent.name.endsWith("keyframes")) return;

        const kept = rule.selectors.filter(selector => [...selector.matchAll(/(?<![\w-])\.(-?[a-zA-Z_][\w-]*)/g)].every(found => live(found[1] ?? "")));

        if (kept.length === 0) rule.remove();
        else if (kept.length < rule.selectors.length) rule.selectors = kept;
      });
      root.walkAtRules(at => { if (at.nodes?.length === 0) at.remove(); });
    },
  } satisfies PostcssPlugin,
});
