# The real-claude e2e runs the renderer users run (FS9201)

Modules: `crates/rup` (the e2e tests), `crates/rupd`. Ids: FS9201a–FS9201b. Work order: [#9201](https://github.com/saadshahd/roundup/issues/9201).

Since #9180 roundup sets `CLAUDE_CODE_NO_FLICKER=1` on every Claude Code launch whose user picked no other renderer (A3516f), so users run fullscreen. The e2e config pins `"tui": "default"`, so the e2e runs classic. Two tests failed under fullscreen before the pin: `b44_a_note_in_flight_at_the_kill_is_written_again_not_made_again` ("timed out waiting for the note to be delivered") and `dcl7_restart_resumes_only_jobs_selected_by_door` ("the model was never asked"; it also failed before #9180, so part of it may be an older flake, RT8907a).

## Checks on main

1. `crates/rup/tests/e2e/aimock.rs`, `configure`: writes `"tui": "default"` to the e2e user settings.
2. `scenarios/agents.md`, heading `A3516f an Agent stays in fullscreen after crashes`: every launch without another renderer choice sets `CLAUDE_CODE_NO_FLICKER=1`.
3. `crates/rup/tests/e2e/wake.rs`, `b44_a_note_in_flight_at_the_kill_is_written_again_not_made_again`, and `crates/rup/tests/e2e/door_mcp.rs`, `dcl7_restart_resumes_only_jobs_selected_by_door`: pass with the pin.

**FS9201a The two e2e tests pass under fullscreen.** Given the e2e user settings with no `tui` key, so the real `claude` the e2e launches renders fullscreen through `CLAUDE_CODE_NO_FLICKER=1`, when `b44_a_note_in_flight_at_the_kill_is_written_again_not_made_again` and `dcl7_restart_resumes_only_jobs_selected_by_door` each run 10 times with `--retries 0`, then each passes every time: the note is delivered once after the kill (B44), and after the relaunch the fake model receives the Door's start text and its own authenticated `agent.resume` (DCL7a). The cause is found and fixed in the Daemon or in the tests' setup where it misreads the scenario; the Issue records the cause, the request or delivery that failed and the fix. Tests: the two named, unchanged in timeouts and assertions. Policy: no longer timeout, no skipped or deleted assertion, no added retry; the Mac run tells nothing about b44's cause, since it fails the same there on main, so CI's rust 2 shard is the observer.

**FS9201b The e2e config pins no renderer.** Given FS9201a, then `configure` in `crates/rup/tests/e2e/aimock.rs` writes no `tui` key, and the e2e suite is green on CI's rust 2 shard with the renderer users run. No test file proves it; the proof is the `check` run on the PR's head, whose e2e shard runs every test of `crates/rup/tests/e2e` (policy).

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rup --retries 0 -E 'test(b44_a_note_in_flight_at_the_kill_is_written_again_not_made_again)'` ten times | exit 0 each time | command, run number, exit code, the log line it timed out on |
| `cargo nextest run -p rup --retries 0 -E 'test(dcl7_restart_resumes_only_jobs_selected_by_door)'` ten times | exit 0 each time | command, run number, exit code, the extra or missing request |
| `grep -c '"tui"' crates/rup/tests/e2e/aimock.rs` | prints `0` | the line that remains |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
