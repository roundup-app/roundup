import { chromium } from "playwright";
import { preview } from "vite";
import { readFileSync } from "node:fs";
const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: process.env.OUT || "/tmp/prof/m" }, preview: { port: 0, host: "127.0.0.1" } });
const origin = server.resolvedUrls.local[0];
const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1512, height: 950 } });
await ctx.addInitScript(() => { localStorage.clear(); });
const N = +(process.env.N || 6);
const self = new Map(); let total = 0;
for (let i = 0; i < N; i++) {
  const page = await ctx.newPage();
  await page.goto(new URL("harness.html?seed=tree-40&view=workstreams&items=1&tabs=1", origin).href);
  await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
  await page.evaluate(() => document.querySelector("#shelf-tab-todos")?.click());
  await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });
  if (i > 0) await browser.startTracing(page, { path: "/tmp/prof/trace.json", categories: ["disabled-by-default-v8.cpu_profiler", "devtools.timeline", "v8", "blink.user_timing", "disabled-by-default-devtools.timeline.invalidationTracking"] });
  const ms = await page.evaluate(() => new Promise((resolve, reject) => {
    const el = document.querySelector('.todo-row[data-todo="1"]'); const start = performance.now();performance.mark("click-start");
    const w = new MutationObserver(() => { const f = document.querySelector(".todo-detail"); if (f) { f.getBoundingClientRect(); performance.mark("click-end"); w.disconnect(); resolve(performance.now() - start); } });
    w.observe(document, { childList: true, subtree: true, attributes: true });
    el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 }));
  }));
  console.log("ms", ms.toFixed(1));
  if (i > 0) {
    await new Promise(r => setTimeout(r, 300));
    await browser.stopTracing();
  }
  await page.close();
  if (i === N - 1) break;
}
await browser.close(); await server.close();
