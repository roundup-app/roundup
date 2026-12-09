import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { build, preview } from "vite";
import { it } from "vitest";
import { chromePath } from "../testing/chromePage";

it("prof", async () => {
  const dist = join(await mkdtemp(join(tmpdir(), "z-")), "h");
  await build({ configFile: join(process.cwd(), "vite.config.ts"), root: process.cwd(), logLevel: "silent", build: { outDir: dist, emptyOutDir: true, minify: false, rolldownOptions: { input: { harness: join(process.cwd(), "/harness.html") } } } });
  const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: dist }, preview: { port: 0, host: "127.0.0.1" } });
  const o = server.resolvedUrls?.local[0] ?? "";
  const b = await chromium.launch({ executablePath: chromePath()! });
  const ctx = await b.newContext({ viewport: { width: 1512, height: 950 } });
  if (process.env.NOSCROLL) await ctx.addInitScript(() => { (window as any).__noScroll = true; });
  await ctx.addInitScript(() => {
    localStorage.clear();
    new MutationObserver((_records, watch) => {
      if (!document.querySelector(".rail-row")) return;
      (window as any).__firstRailRow = performance.now();
      watch.disconnect();
    }).observe(document, { childList: true, subtree: true });
  });
  const run = async (prof: boolean): Promise<any> => {
    const page = await ctx.newPage();
    await page.goto(`${o}harness.html?seed=tree-40&view=workstreams&items=1&tabs=1`);
    await page.waitForSelector(".rail-row"); await page.waitForLoadState("networkidle"); await page.waitForSelector("#shelf-tab-pads");
    console.log("PROF pre", await page.evaluate(() => (window as any).__firstRailRow));
    await page.screenshot({ path: "/tmp/m/s0.png" });
    await page.waitForSelector('.todo-row[data-todo="1"]', { state: "attached" });

    let cdp: any;
    if (prof) { cdp = await ctx.newCDPSession(page); await cdp.send("Profiler.enable"); await cdp.send("Profiler.setSamplingInterval", { interval: 100 }); await cdp.send("Profiler.start"); }
    const t = await page.evaluate(() => new Promise(res => { const spin = (n: number) => { const e = performance.now() + n; while (performance.now() < e); }; function MARKSTART() { spin(3); } function MARKEND() { spin(3); } MARKSTART(); const s = performance.now(); const w = new MutationObserver(() => { if (document.querySelector(".todo-detail")) { document.querySelector(".todo-detail").getBoundingClientRect(); const tt = performance.now() - s; MARKEND(); res(tt); w.disconnect(); } }); w.observe(document, { childList: true, subtree: true }); document.querySelector('.todo-row[data-todo="1"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, detail: 2 })); }));
    let profile: any; if (prof) profile = (await cdp.send("Profiler.stop")).profile;
    await page.close();
    return { t, profile };
  };
  const ts: number[] = []; for (let i = 0; i < 2; i++) ts.push((await run(false)).t); console.log("PROF TS", ts.sort((a, b) => a - b).map(x => x.toFixed(1)).join(" "));
  const { t, profile } = await run(true); const tMs = t as number;
  console.log("PROF","t", t);
  const self = new Map(); const byId = new Map(profile.nodes.map(n => [n.id, n]));
  const dt = profile.timeDeltas; profile.samples.forEach((id, i) => { const n = byId.get(id); const k = n.callFrame.functionName + " " + n.callFrame.url.split("/").pop() + ":" + n.callFrame.lineNumber; self.set(k, (self.get(k) || 0) + dt[i] / 1000); });
  console.log("PROF",[...self].sort((a, b) => b[1] - a[1]).slice(0, 30).map(([k, v]) => v.toFixed(1) + " " + k).join("\n"));
  
  const parent = new Map<number, number>(); for (const n of profile.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
  const incl = new Map<string, number>();
  let acc = 0; let a0 = -1, a1 = -1;
  const names = (id: number) => { const r: string[] = []; let cur: number | undefined = id; while (cur !== undefined) { r.push((byId.get(cur) as any).callFrame.functionName); cur = parent.get(cur); } return r; };
  profile.samples.forEach((id: number, i: number) => { acc += dt[i]; const nm = names(id); if (a0 < 0 && nm.includes("MARKSTART")) a0 = acc; if (nm.includes("MARKEND") && a1 < 0) a1 = acc; });
  console.log("PROF window", a0, a1); acc = 0;
  profile.samples.forEach((id: number, i: number) => { acc += dt[i]; if (acc < a0 || acc > a1) return; const seen = new Set<string>(); let cur: number | undefined = id; while (cur !== undefined) { const n: any = byId.get(cur); const k = n.callFrame.functionName + " " + n.callFrame.url.split("/").pop() + ":" + n.callFrame.lineNumber; if (!seen.has(k)) { seen.add(k); incl.set(k, (incl.get(k) ?? 0) + dt[i] / 1000); } cur = parent.get(cur); } });
  const selfT = new Map<string, number>(); acc = 0;
  profile.samples.forEach((id: number, i: number) => { acc += dt[i]; if (acc < a0 || acc > a1) return; const n: any = byId.get(id); const k = n.callFrame.functionName + " " + n.callFrame.url.split("/").pop() + ":" + n.callFrame.lineNumber; selfT.set(k, (selfT.get(k) ?? 0) + dt[i] / 1000); });
  console.log("PROF SELF", [...selfT].sort((a, b) => b[1] - a[1]).slice(0, 22).map(([k, v]) => v.toFixed(1) + " " + k).join("\n"));
  const nodeT = new Map<number, number>(); acc = 0;
  profile.samples.forEach((id: number, i: number) => { acc += dt[i]; if (acc < a0 || acc > a1) return; let cur: number | undefined = id; while (cur !== undefined) { nodeT.set(cur, (nodeT.get(cur) ?? 0) + dt[i] / 1000); cur = parent.get(cur); } });
  const lines: string[] = [];
  const walk = (id: number, depth: number) => { const n: any = byId.get(id); const t = nodeT.get(id) ?? 0; if (t < 0.5) return; const cf = n.callFrame; const internal = cf.url.includes("solid-") || cf.url.includes("use-primitive") || cf.functionName === "" ; const d = internal ? depth : depth + 1; if (!internal) lines.push("  ".repeat(depth) + t.toFixed(1) + " " + cf.functionName + " " + cf.url.split("/").pop() + ":" + cf.lineNumber); for (const c of n.children ?? []) walk(c, d); };
  walk(profile.nodes[0].id, 0);
  console.log("PROF TREE", lines.join("\n"));
  console.log("PROF INCL", [...incl].sort((a, b) => b[1] - a[1]).filter(([k]) => !k.includes("solid-")).slice(0, 70).map(([k, v]) => v.toFixed(1) + " " + k).join("\n"));
  await b.close(); await server.close();
}, 600_000);
