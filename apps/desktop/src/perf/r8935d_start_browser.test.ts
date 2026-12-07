import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import type { Browser } from "playwright";
import { build, preview } from "vite";
import { expect, it } from "vitest";
import { chromePath } from "../testing/chromePage";
import baseline from "../../budgets/start-baseline.json";
import { judgeStart } from "./startMeasure";
import { measureStart } from "./startRun";

const LOADS = 8;

const HARNESS = "/harness.html";

it("r8935d_the_first_rail_row_and_first_opens_stay_within_10_percent_of_their_baseline_in_chromium", async () => {
  const found = chromePath();

  if (!found) throw new Error("R8935d needs Chromium: an unmeasured stage is exit 2, never a pass");

  const dist = await mkdtemp(join(tmpdir(), "roundup-start-"));
  let browser: Browser | undefined;
  let server: Awaited<ReturnType<typeof preview>> | undefined;

  try {
    await build({ configFile: join(process.cwd(), "vite.config.ts"), root: process.cwd(), logLevel: "silent", build: { outDir: dist, emptyOutDir: true, rolldownOptions: { input: { harness: join(process.cwd(), HARNESS) } } } });
    server = await preview({ root: process.cwd(), configFile: false, logLevel: "silent", build: { outDir: dist }, preview: { port: 0, host: "127.0.0.1" } });
    browser = await chromium.launch({ executablePath: found });

    const report = judgeStart(await measureStart(browser, server.resolvedUrls?.local[0] ?? "", LOADS), baseline);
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

it("r8935d_a_stage_with_no_reading_exits_2_and_a_reading_over_its_baseline_plus_10_percent_exits_1", () => {
  const base = { firstRailRowMs: 800, clickToLayoutP95Ms: { pad: 100, todo: 100, changes: 100 } };
  const ok = { firstRailRowMs: [800], clickToLayoutMs: { pad: [100], todo: [100], changes: [100] } };

  expect(judgeStart(ok, base).exit).toBe(0);
  expect(judgeStart(ok, base).overTarget).toHaveLength(4);
  expect(judgeStart({ ...ok, clickToLayoutMs: { ...ok.clickToLayoutMs, todo: [] } }, base).exit).toBe(2);
  expect(judgeStart({ ...ok, firstRailRowMs: [] }, base).exit).toBe(2);
  expect(judgeStart({ ...ok, firstRailRowMs: [881] }, base).exit).toBe(1);
  expect(judgeStart({ ...ok, clickToLayoutMs: { ...ok.clickToLayoutMs, pad: [100, 111] } }, base).exit).toBe(1);
  expect(judgeStart({ firstRailRowMs: [250], clickToLayoutMs: { pad: [10], todo: [10], changes: [10] } }, base).overTarget).toEqual([]);
});
