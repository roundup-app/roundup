import { chromium } from "playwright";
import { preview } from "vite";
const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: "/tmp/prof/m" }, preview: { port: 0, host: "127.0.0.1" } });
const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1512, height: 950 } });
await ctx.addInitScript(() => { localStorage.clear(); });
const page = await ctx.newPage();
await page.goto(new URL("harness.html?seed=tree-40&view=workstreams&items=1&tabs=1", server.resolvedUrls.local[0]).href);
await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
await page.evaluate(() => document.querySelector("#shelf-tab-todos")?.click());
await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });
console.log(await page.evaluate(() => new Promise(resolve => {
  const el = document.querySelector('.todo-row[data-todo="1"]');
  const before = document.getElementsByTagName("*").length;
  const w = new MutationObserver(() => { const f = document.querySelector(".todo-detail"); if (f) { w.disconnect(); const d = f.closest(".drawer"); resolve({ before, after: document.getElementsByTagName("*").length, detail: f.getElementsByTagName("*").length, drawer: d?.getElementsByTagName("*").length, drawerAttrs: d && [...d.attributes].map(a => a.name + "=" + a.value).join(" "), win: document.querySelector(".window")?.getAttributeNames().map(n => n + "=" + document.querySelector(".window").getAttribute(n)).join(" ") }); } });
  w.observe(document, { childList: true, subtree: true });
  el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 }));
})));
await browser.close(); await server.close();
