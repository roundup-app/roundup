import { chromium } from "playwright";
const b = await chromium.launch({ executablePath: "/usr/bin/chromium" });
const ctx = await b.newContext({ viewport: { width: 1512, height: 950 } });
await ctx.addInitScript(() => localStorage.clear());
const run = async (prof) => {
  const page = await ctx.newPage();
  await page.goto("http://127.0.0.1:4599/harness.html?seed=tree-40&view=workstreams&items=1&tabs=1");
  await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
  await page.evaluate(() => document.querySelector("#shelf-tab-todos")?.click());
  await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });
  let cdp;
  if (prof) { cdp = await ctx.newCDPSession(page); await cdp.send("Profiler.enable"); await cdp.send("Profiler.setSamplingInterval", { interval: 100 }); await cdp.send("Profiler.start"); }
  const t = await page.evaluate(() => new Promise(res => { const s = performance.now(); const w = new MutationObserver(() => { if (document.querySelector(".todo-detail")) { document.querySelector(".todo-detail").getBoundingClientRect(); res(performance.now() - s); w.disconnect(); } }); w.observe(document, { childList: true, subtree: true }); document.querySelector('.todo-row[data-todo="1"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 })); }));
  let profile; if (prof) profile = (await cdp.send("Profiler.stop")).profile;
  await page.close();
  return { t, profile };
};
await run(false);
const { t, profile } = await run(true);
console.log("t", t);
const self = new Map(); const byId = new Map(profile.nodes.map(n => [n.id, n]));
const dt = profile.timeDeltas; profile.samples.forEach((id, i) => { const n = byId.get(id); const k = n.callFrame.functionName + " " + n.callFrame.url.split("/").pop() + ":" + n.callFrame.lineNumber; self.set(k, (self.get(k) || 0) + dt[i] / 1000); });
console.log([...self].sort((a, b) => b[1] - a[1]).slice(0, 30).map(([k, v]) => v.toFixed(1) + " " + k).join("\n"));
await b.close();
