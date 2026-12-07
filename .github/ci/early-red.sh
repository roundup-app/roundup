#!/usr/bin/env bash
# CI7295e: a lane that fails turns `check` red at once, through a failed check run named `check` that carries this run
# attempt's id in `external_id`; the `check` job ends the run's red runs once `lanes` passes, so a passing rerun leaves
# none behind. Reads GH_TOKEN, SHA, LANE (report), GITHUB_REPOSITORY, GITHUB_RUN_ID, GITHUB_RUN_ATTEMPT, GITHUB_SERVER_URL.
set -euo pipefail
api="repos/$GITHUB_REPOSITORY"
id="$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
# A rerun's `check` run is a new attempt's; every red run of this run, in any attempt, carries the run id first.
# `filter=all`: the default `latest` lists only the newest run per name and hides every earlier attempt's red run.
red() { gh api --paginate "$api/commits/$SHA/check-runs?check_name=check&filter=all&per_page=100" \
  --jq ".check_runs[] | select(.app.slug == \"github-actions\" and (.external_id // \"\" | startswith(\"$GITHUB_RUN_ID-\")) and .conclusion == \"failure\") | [.id, .external_id] | @tsv"; }
case "${1:?report or end}" in
  report)
    # The first failed lane reports; the others of the attempt add nothing the run's job list lacks.
    if red | cut -f2 | grep -qx "$id"; then exit 0; fi
    gh api -X POST "$api/check-runs" -f name=check -f head_sha="$SHA" -f status=completed -f conclusion=failure \
      -f external_id="$id" -f details_url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID" \
      -f "output[title]=$LANE failed" \
      -f "output[summary]=The first failed lane of this run: $LANE. The run's other lanes run to their end." >/dev/null
    ;;
  end)
    red | cut -f1 | while read -r run; do
      now=$(gh api -X PATCH "$api/check-runs/$run" -f conclusion=neutral -f "output[title]=Superseded" \
        -f "output[summary]=A later attempt of this run passed." --jq .conclusion)
      echo "check run $run is now $now"
      [ "$now" = neutral ] || { echo "::error::check run $run stayed $now; a red run would block merge"; exit 1; }
    done
    ;;
esac
