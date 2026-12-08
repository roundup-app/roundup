import { percentile } from "./keystrokes";

export const SURFACES = ["pad", "todo", "changes"] as const;

export type Surface = (typeof SURFACES)[number];

/** R8935d: the target of `scenarios/perf-app-start.md`; the first Rail row is read on its median, an open on its p95. A reading over it is reported, never a failure. */
export const START_TARGETS = { firstRailRowMs: 300, clickToLayoutP95Ms: 16 } as const;

/** R8935d: a stage fails when the median of head's starts is more than this much slower than the median of the merge-base's, measured in the same job (rule 7, R16's pair). The p95 of 8 starts is the slowest start, which one slow start moves, so it is reported and never gated. */
export const SLOWER = 1.1;

export type StartReadings = { firstRailRowMs: number[]; clickToLayoutMs: Record<Surface, number[]> };

export type StartPair = { base: StartReadings; head: StartReadings };

export type Stage = "firstRailRow" | Surface;

export type StageReport = { n: number; baseMedian: number | null; headMedian: number | null; ratio: number | null; headP95: number | null };

export type StartReport = {
  exit: 0 | 1 | 2;
  stages: Record<Stage, StageReport>;
  diagnostic: string[];
  /** Head's stages over their target: the work of the Issues toward 300 ms / 16 ms. */
  overTarget: string[];
};

const sorted = (values: number[]) => [...values].sort((a, b) => a - b);

const read = (values: number[], at: number) => (values.length === 0 ? null : percentile(sorted(values), at));

/** R7: a stage with no reading on either side is exit 2, never a pass; head's median more than 10% slower than base's is exit 1. */
export const judgeStart = ({ base, head }: StartPair): StartReport => {
  const diagnostic: string[] = [];
  const overTarget: string[] = [];
  let over = false;

  const stage = (name: Stage, baseValues: number[], headValues: number[], target: { at: number; ms: number }): StageReport => {
    const b = read(baseValues, 0.5);
    const h = read(headValues, 0.5);
    const p95 = read(headValues, 0.95);

    if (b === null || h === null || p95 === null) { diagnostic.push(`unmeasured: ${name}`);

 return { n: headValues.length, baseMedian: b, headMedian: h, ratio: null, headP95: p95 }; }

    const ratio = h / b;

    if (ratio > SLOWER) { over = true; diagnostic.push(`${name} median ${h.toFixed(1)} ms is ${ratio.toFixed(2)} times the merge-base's ${b.toFixed(1)} ms, over ${SLOWER}`); }

    const reading = target.at === 0.5 ? h : p95;

    if (reading > target.ms) overTarget.push(`${name} ${target.at === 0.5 ? "median" : "p95"} ${reading.toFixed(1)} ms, target ${target.ms} ms`);

    return { n: headValues.length, baseMedian: b, headMedian: h, ratio, headP95: p95 };
  };

  const rail = { at: 0.5, ms: START_TARGETS.firstRailRowMs };
  const open = { at: 0.95, ms: START_TARGETS.clickToLayoutP95Ms };

  const stages = {
    firstRailRow: stage("firstRailRow", base.firstRailRowMs, head.firstRailRowMs, rail),
    pad: stage("pad", base.clickToLayoutMs.pad, head.clickToLayoutMs.pad, open),
    todo: stage("todo", base.clickToLayoutMs.todo, head.clickToLayoutMs.todo, open),
    changes: stage("changes", base.clickToLayoutMs.changes, head.clickToLayoutMs.changes, open),
  };

  const unmeasured = diagnostic.some(line => line.startsWith("unmeasured"));

  return { exit: unmeasured ? 2 : over ? 1 : 0, stages, diagnostic, overTarget };
};
