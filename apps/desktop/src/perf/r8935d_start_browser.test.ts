import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import type { Browser } from "playwright";
import { build, preview } from "vite";
import { expect, it } from "vitest";
import { chromePath } from "../testing/chromePage";
import { judgeStart } from "./startMeasure";
import { measureStart } from "./startRun";

const LOADS = 8;

it("r8935d_the_first_rail_row_and_first_opens_meet_their_budgets_in_chromium", async () => {
  const found = chromePath();

  if (!found) throw new Error("R8935d needs Chromium: an unmeasured stage is exit 2, never a pass");

  const dist = await mkdtemp(join(tmpdir(), "roundup-start-"));
  let browser: Browser | undefined;
  let server: Awaited<ReturnType<typeof preview>> | undefined;

  try {
    await build({ configFile: join(process.cwd(), "vite.config.ts"), root: process.cwd(), logLevel: "silent", build: { outDir: dist, emptyOutDir: true, rolldownOptions: { input: { harness: join(process.cwd(), "harness.html") } } } });
    server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: dist }, preview: { port: 0, host: "127.0.0.1" } });
    browser = await chromium.launch({ executablePath: found });

    const report = judgeStart(await measureStart(browser, server.resolvedUrls?.local[0] ?? "", LOADS));
    const out = join(process.cwd(), "../../target");

    await mkdir(out, { recursive: true });
    await writeFile(join(out, "start-measure.json"), JSON.stringify(report, null, 2));
    console.log(JSON.stringify(report, null, 2));
    expect(report.diagnostic).toEqual([]);
    expect(report.exit).toBe(0);
  } finally {
    await browser?.close();
    await server?.close();
    await rm(dist, { recursive: true, force: true });
  }
}, 240_000);

it("r8935d_a_stage_with_no_reading_exits_2_and_a_reading_over_its_limit_exits_1", () => {
  const ok = { firstRailRowMs: [250], clickToLayoutMs: { pad: [10], todo: [10], changes: [10] } };

  expect(judgeStart(ok).exit).toBe(0);
  expect(judgeStart({ ...ok, clickToLayoutMs: { ...ok.clickToLayoutMs, todo: [] } }).exit).toBe(2);
  expect(judgeStart({ ...ok, firstRailRowMs: [] }).exit).toBe(2);
  expect(judgeStart({ ...ok, firstRailRowMs: [301] }).exit).toBe(1);
  expect(judgeStart({ ...ok, clickToLayoutMs: { ...ok.clickToLayoutMs, pad: [10, 17] } }).exit).toBe(1);
});
