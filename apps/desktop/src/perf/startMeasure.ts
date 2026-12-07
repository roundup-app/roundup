import { percentile } from "./keystrokes";

export const SURFACES = ["pad", "todo", "changes"] as const;

export type Surface = (typeof SURFACES)[number];

/** R8935d: the target of `scenarios/perf-app-start.md`; the first Rail row is read on its median, an open on its p95. A reading over it is reported, never a failure. */
export const START_TARGETS = { firstRailRowMs: 300, clickToLayoutP95Ms: 16 } as const;

/** R8935d: the recorded baseline per stage (`budgets/start-baseline.json`, with its build and runner in `docs/perf.md`); a stage fails over `REGRESSION` above it, as `just perf` does (rule 7). */
export type StartBaseline = { firstRailRowMs: number; clickToLayoutP95Ms: Record<Surface, number> };

export const REGRESSION = 1.1;

export type StartReadings = { firstRailRowMs: number[]; clickToLayoutMs: Record<Surface, number[]> };

export type StartReport = {
  exit: 0 | 1 | 2;
  firstRailRow: { n: number; median: number | null };
  clickToLayout: Record<Surface, { n: number; p95: number | null }>;
  diagnostic: string[];
  /** Stages over their target: the work of the Issues toward 300 ms / 16 ms. */
  overTarget: string[];
};

const sorted = (values: number[]) => [...values].sort((a, b) => a - b);

/** R7: a stage with no reading is exit 2, never a pass; a reading more than 10% over its baseline is exit 1. */
export const judgeStart = (readings: StartReadings, baseline: StartBaseline): StartReport => {
  const diagnostic: string[] = [];
  const overTarget: string[] = [];
  const rows = sorted(readings.firstRailRowMs);
  const median = rows.length === 0 ? null : percentile(rows, 0.5);
  let over = false;

  if (median === null) diagnostic.push("unmeasured: first Rail row");
  else {
    const limit = baseline.firstRailRowMs * REGRESSION;

    if (median > limit) { over = true; diagnostic.push(`first Rail row median ${median.toFixed(1)} ms is over its baseline ${baseline.firstRailRowMs} ms plus 10%`); }

    if (median > START_TARGETS.firstRailRowMs) overTarget.push(`first Rail row median ${median.toFixed(1)} ms, target ${START_TARGETS.firstRailRowMs} ms`);
  }

  const surfaceReport = (surface: Surface) => {
    const samples = sorted(readings.clickToLayoutMs[surface]);
    const p95 = samples.length === 0 ? null : percentile(samples, 0.95);

    if (p95 === null) diagnostic.push(`unmeasured: ${surface} click to layout`);
    else {
      const base = baseline.clickToLayoutP95Ms[surface];

      if (p95 > base * REGRESSION) { over = true; diagnostic.push(`${surface} click-to-layout p95 ${p95.toFixed(1)} ms is over its baseline ${base} ms plus 10%`); }

      if (p95 > START_TARGETS.clickToLayoutP95Ms) overTarget.push(`${surface} click-to-layout p95 ${p95.toFixed(1)} ms, target ${START_TARGETS.clickToLayoutP95Ms} ms`);
    }

    return { n: samples.length, p95 };
  };

  const clickToLayout = { pad: surfaceReport("pad"), todo: surfaceReport("todo"), changes: surfaceReport("changes") };

  const unmeasured = diagnostic.some(line => line.startsWith("unmeasured"));

  return { exit: unmeasured ? 2 : over ? 1 : 0, firstRailRow: { n: rows.length, median }, clickToLayout, diagnostic, overTarget };
};
