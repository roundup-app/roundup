import { chromium } from "playwright";
import { preview } from "vite";
import { execSync } from "node:child_process";
const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: "/tmp/prof/dist" }, preview: { port: 0, host: "127.0.0.1" } });
const origin = server.resolvedUrls.local[0];
const exe = process.env.CHROME || "/usr/bin/chromium";
const browser = await chromium.launch({ executablePath: exe });
const ctx = await browser.newContext({ viewport: { width: 1512, height: 950 } });
await ctx.addInitScript(() => { localStorage.clear(); });
const N = +(process.env.N || 6);
const self = new Map();
for (let i = 0; i < N; i++) {
  const page = await ctx.newPage();
  await page.goto(new URL("harness.html?seed=tree-40&view=workstreams&items=1&tabs=1", origin).href);
  await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
  await page.evaluate(() => document.querySelector("#shelf-tab-todos")?.click());
  console.log("loaded");
  const cdp = await ctx.newCDPSession(page);
  await cdp.send("Profiler.enable"); await cdp.send("Profiler.setSamplingInterval", { interval: 100 });
  await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });
  await page.waitForFunction(() => document.querySelector('.todo-row[data-todo="1"]'));
  console.log("row ok");
  console.log("starting"); await cdp.send("Profiler.start"); console.log("started");
  if (process.env.NOPROF) {}
  const ms = await page.evaluate(() => new Promise(async resolve => {
    let el; while (!(el = document.querySelector('.todo-row[data-todo="1"]'))) await new Promise(r => setTimeout(r, 0)); const start = performance.now();
    const w = new MutationObserver(() => { const f = document.querySelector(".todo-detail"); if (f) { f.getBoundingClientRect(); w.disconnect(); resolve(performance.now() - start); } });
    w.observe(document, { childList: true, subtree: true, attributes: true });
    el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 })); setTimeout(() => resolve(-1), 3000);
  }));
  const { profile } = await cdp.send("Profiler.stop");
  console.log("ms", ms.toFixed(1), await page.evaluate(() => document.body.innerText.slice(0,200)));
  if (i === 0) continue;
  const byId = new Map(profile.nodes.map(n => [n.id, n]));
  const dt = profile.timeDeltas; 
  profile.samples.forEach((id, k) => { const n = byId.get(id); const key = `${n.callFrame.functionName || "(anon)"} ${n.callFrame.url.split("/").pop()}:${n.callFrame.lineNumber}`; self.set(key, (self.get(key) || 0) + dt[k] / 1000 / (N - 1)); });
  await page.close();
}
console.log([...self.entries()].sort((a, b) => b[1] - a[1]).slice(0, 40).map(([k, v]) => v.toFixed(2) + " " + k).join("\n"));
await browser.close(); await server.close();
