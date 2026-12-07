#!/usr/bin/env bash
# CI7297a: the run's seconds and its longest job, so a run over 300 s names the lane that made it long. Reads GH_TOKEN,
# GITHUB_REPOSITORY, GITHUB_RUN_ID; prints one line.
set -euo pipefail
api="repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
start=$(gh api "$api" --jq .run_started_at)
gh api --paginate "$api/jobs?filter=latest&per_page=100" --jq '.jobs[] | select(.started_at and .completed_at) | {name, started_at, completed_at}' \
  | jq -rs --arg start "$start" '
    def secs: fromdateiso8601;
    [.[] | {name, s: ((.completed_at | secs) - (.started_at | secs)), end: (.completed_at | secs)}] as $j
    | ($j | max_by(.end)) as $last
    | "run \(($last.end) - ($start | secs)) s (limit 300 s); longest job \(($j | max_by(.s)).name) \(($j | max_by(.s)).s) s"'
