import { chromium } from "playwright";
import { build, preview } from "vite";
import { join } from "node:path";
const out = process.argv[2] || "/tmp/prof/m";
if (!process.env.SKIPBUILD) await build({ configFile: join(process.cwd(), "vite.config.ts"), root: process.cwd(), logLevel: "silent", build: { outDir: out, emptyOutDir: true, rolldownOptions: { input: { harness: join(process.cwd(), "harness.html") } } } });
const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: out }, preview: { port: 0, host: "127.0.0.1" } });
const origin = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1512, height: 950 } });
await ctx.addInitScript(() => { localStorage.clear(); });
const N = +(process.env.N || 25); const xs = [];
for (let i = 0; i < N + 1; i++) {
  const page = await ctx.newPage();
  await page.goto(new URL("harness.html?seed=tree-40&view=workstreams&items=1&tabs=1", origin).href);
  await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
  await page.evaluate(() => document.querySelector("#shelf-tab-todos")?.click());
  await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });
  if (process.env.HAS0) { console.log(await page.evaluate((pat) => { let n = 0; const re = new RegExp(pat); const walk = (rules) => { for (let i = rules.length - 1; i >= 0; i--) { const r = rules[i]; if (r.cssRules && !(r instanceof CSSStyleRule && 0)) { walk(r.cssRules); } if (re.test(r.selectorText || "")) { r.parentRule ? r.parentRule.deleteRule(i) : 0; } } }; for (const sh of document.styleSheets) { try { const rules = sh.cssRules; for (let i = rules.length - 1; i >= 0; i--) { const r = rules[i]; if (r.cssRules) walk(r.cssRules); if (re.test(r.selectorText || "")) { sh.deleteRule(i); n++; } } } catch {} } return n; }, process.env.HAS0)); await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))); }
  const ms = await page.evaluate(() => new Promise((resolve, reject) => {
    const el = document.querySelector('.todo-row[data-todo="1"]'); const start = performance.now();
    const w = new MutationObserver(() => { const f = document.querySelector(".todo-detail"); if (f) { f.getBoundingClientRect(); w.disconnect(); resolve(performance.now() - start); } });
    w.observe(document, { childList: true, subtree: true, attributes: true });
    el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 }));
  }));
  if (i > 0) xs.push(ms);
  await page.close();
}
xs.sort((a, b) => a - b);
console.log("median", xs[Math.floor(xs.length / 2)].toFixed(1), "p95", xs[Math.ceil(xs.length * 0.95) - 1].toFixed(1), "min", xs[0].toFixed(1));
await browser.close(); await server.close();
