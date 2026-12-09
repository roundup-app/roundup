# Perf: the Todo's first-open reading is recorded and judged against 16 ms (R9307a, R9307b)

Acceptance for #9307; module: `apps/desktop`. Journey stage: Enter. R9119b's 16 ms p95 for a Todo's first open has no recorded reading, and R8935d's gate is relative to the merge-base, so `docs/perf.md` holds no Todo baseline to lower. This adds no contract, App seam command or Token.

## Checks on main

1. The measurement: `scenarios/perf-app-start.md`, R8935d; `apps/desktop/src/perf/startMeasure.ts`, `judgeStart` and its `overTarget` list; the report `target/start-measure.json`.
2. The target and the CI readings: `docs/perf.md`, the heading holding the "Measured on CI" paragraph for the first-open stages.
3. The first-open scenario: `scenarios/perf-first-open.md`, R9119b.

**R9307a the Todo's first-open p95 is recorded.** Given a `check` run on `main` whose chromium lane wrote `target/start-measure.json`, when the run ends, then `docs/perf.md` holds the Todo's p95 reading from that report with the run's URL and date, beside the Pad and Changes readings. Policy: a recording, asserted by review reading the table against the run's report, never by a jsdom clock; a PR lowers the recorded Todo reading and never raises it.

**R9307b a Todo p95 above 16 ms reopens #9230.** Given the recorded reading, when it is above 16 ms (`overTarget` lists `todo`), then #9230 is reopened with the reading and the run's URL, and the Todo's first-open work continues there; when it is at or below 16 ms, #9230 stays closed and the record states it met the target. Policy: an Issue action by the build run that records the reading, never a test.

Policy: P11's gate asks whether a faster first open shows incomplete content as final; R9119b's owner-approved one-frame mount of Comments, Refs and Pr is the only deferral. Validation: `loop/rules.sh vocab` and `loop/rules.sh scenario-ids` exit 0.
