# A Daemon restart starts no turn nobody asked for (RT8907)

Modules: `crates/rupd`, `crates/rup` (the e2e tests). Ids: RT8907a–RT8907b. Work order: [#8907](https://github.com/roundup-app/roundup/issues/8907).

After a Daemon restart, `dcl7_restart_resumes_only_jobs_selected_by_door` failed 3 of 4 local runs with "extra model requests after relaunch", and `b47_a_replay_of_status_flips_starts_no_door_turn` timed out at about 45 s on CI, while main's check #27910 passed both. Each extra model request costs a user tokens and CPU on every App update.

## Checks on main

1. `scenarios/door-closed-loop.md`, heading `DCL7a The Door's update and restart calls are observed through the real Daemon`: after a restart the only resume is the one the Door asks for, and without it no Agent is launched or resumed.
2. `scenarios/messages.md`, heading `B47 a status flip makes no note, and the same agent and kind twice in a row is one note`: a replay of status flips starts no turn of `m`.
3. `crates/rup/tests/e2e/door_mcp.rs`, `dcl7_restart_resumes_only_jobs_selected_by_door`, and `crates/rup/tests/e2e/notes.rs`, `b47_a_replay_of_status_flips_starts_no_door_turn`: both fail intermittently on main's code.

**RT8907a Every extra request is named and its sender fixed.** Given main's code, when `dcl7_restart_resumes_only_jobs_selected_by_door` runs 10 times with `--retries 0`, then it passes every time: after the relaunch the fake model receives no request beyond the Door's start text and its own authenticated `agent.resume`, and no Agent is launched or resumed without that call (DCL7a). The cause is a Daemon behaviour that sends a request after relaunch (the work order's suspects are #8851's push clock, #8810 and #8840); the Issue records which request, which sender and since which merge. Test: `dcl7_restart_resumes_only_jobs_selected_by_door`, unchanged in timeouts and assertions. Policy: a fix to the test's setup only where it misreads DCL7a; otherwise the Daemon changes.

**RT8907b A replay of status flips starts no Door turn within the test's time.** Given main's code, when `b47_a_replay_of_status_flips_starts_no_door_turn` runs 10 times with `--retries 0`, then it passes every time within its existing timeout, and the fake Terminal of `m` sees no prompt (B47a). Test: `b47_a_replay_of_status_flips_starts_no_door_turn`, unchanged in timeouts and assertions. Policy: no longer timeout, no skipped or deleted assertion, no added retry, no revert of a merge.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rup --retries 0 -E 'test(dcl7_restart_resumes_only_jobs_selected_by_door)'` ten times | exit 0 each time | command, run number, exit code, the extra request |
| `cargo nextest run -p rup --retries 0 -E 'test(b47_a_replay_of_status_flips_starts_no_door_turn)'` ten times | exit 0 each time | command, run number, exit code, elapsed |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
