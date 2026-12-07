import { percentile } from "./keystrokes";

export const SURFACES = ["pad", "todo", "changes"] as const;

export type Surface = (typeof SURFACES)[number];

/** R8935d: the budgets of `scenarios/perf-app-start.md`; the first Rail row is judged on its median, an open on its p95. */
export const START_LIMITS = { firstRailRowMs: 300, clickToLayoutP95Ms: 16 } as const;

export type StartReadings = { firstRailRowMs: number[]; clickToLayoutMs: Record<Surface, number[]> };

export type StartReport = {
  exit: 0 | 1 | 2;
  firstRailRow: { n: number; median: number | null };
  clickToLayout: Record<Surface, { n: number; p95: number | null }>;
  diagnostic: string[];
};

const sorted = (values: number[]) => [...values].sort((a, b) => a - b);

/** R7: a stage with no reading is exit 2, never a pass; a reading over its limit is exit 1. */
export const judgeStart = (readings: StartReadings): StartReport => {
  const diagnostic: string[] = [];
  const rows = sorted(readings.firstRailRowMs);
  const median = rows.length === 0 ? null : percentile(rows, 0.5);
  let over = false;

  if (median === null) diagnostic.push("unmeasured: first Rail row");
  else if (median > START_LIMITS.firstRailRowMs) { over = true; diagnostic.push(`first Rail row median ${median.toFixed(1)} ms is over ${START_LIMITS.firstRailRowMs} ms`); }

  const surfaceReport = (surface: Surface) => {
    const samples = sorted(readings.clickToLayoutMs[surface]);
    const p95 = samples.length === 0 ? null : percentile(samples, 0.95);

    if (p95 === null) diagnostic.push(`unmeasured: ${surface} click to layout`);
    else if (p95 > START_LIMITS.clickToLayoutP95Ms) { over = true; diagnostic.push(`${surface} click-to-layout p95 ${p95.toFixed(1)} ms is over ${START_LIMITS.clickToLayoutP95Ms} ms`); }

    return { n: samples.length, p95 };
  };

  const clickToLayout = { pad: surfaceReport("pad"), todo: surfaceReport("todo"), changes: surfaceReport("changes") };

  const unmeasured = diagnostic.some(line => line.startsWith("unmeasured"));

  return { exit: unmeasured ? 2 : over ? 1 : 0, firstRailRow: { n: rows.length, median }, clickToLayout, diagnostic };
};
