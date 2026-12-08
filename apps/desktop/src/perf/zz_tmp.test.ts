import { chromium } from "playwright";
import { build, preview } from "vite";
import { it } from "vitest";
import { join } from "node:path";
import { chromePath } from "../testing/chromePage";
import { measureStart } from "./startRun";
it("tmp", async () => {
  await build({ configFile: join(process.cwd(), "vite.config.ts"), root: process.cwd(), logLevel: "silent", build: { outDir: "/tmp/hh", emptyOutDir: true, rolldownOptions: { input: { harness: join(process.cwd(), "/harness.html") } } } });
  const server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: "/tmp/hh" }, preview: { port: 0, host: "127.0.0.1" } });
  const origin = server.resolvedUrls?.local[0] ?? "";
  const browser = await chromium.launch({ executablePath: chromePath() });
  const pair = await measureStart(browser, { base: origin, head: origin }, Number(process.env.LOADS ?? 5));
  console.log("RESULT", JSON.stringify(pair.head.clickToLayoutMs.pad.map(Math.round)), JSON.stringify(pair.head.clickToLayoutMs.todo.map(Math.round)), JSON.stringify(pair.head.clickToLayoutMs.changes.map(Math.round)));
  await browser.close(); await server.close();
}, 400000);
