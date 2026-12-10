# A start-ack timeout names what the new run did (ATE)

Module: `crates/agents` (resume). Ids: ATE1–ATE2. Work order: #9360, Key `issue-9360`. Owner report, 2026-12-09 (roundup 0.0.0, herdr-core 0.1.23, macOS): `228: acknowledge failed: no acknowledgement within 10s; the new run sent no start signal: its SessionStart signal never arrived (another live copy of the conversation may hold it)`. A8473e names whether the signal never came or came for another Attempt, A8473g names an outside holder and RLH3 the step; none says whether the new run was alive, what it printed, or whether a holder was looked for, so the cause of a never-arrived signal is still a guess. Refs #7717, #7722, #8473. Adds no RPC method and no public type.

## Checks on main

1. `crates/agents/src/resume.rs`, `Agents::resume_steps`: after the launch it waits the ack bound and fails with the `acknowledge failed` text.
2. `crates/agents/src/resume.rs`, `Agents::ack_timeout_cause`: the cause is only `START_NEVER_ARRIVED` or `START_FOR_OTHER_ATTEMPT`.
3. `scenarios/hook-never-waits.md`, A8473e and A8473g: the end cause and the outside-holder case.
4. `scenarios/resume-live-holder.md`, RLH3: the error names its step.

**ATE1 a timed-out start says what the new run was doing.** Given a resume whose new run sends no `SessionStart` within the bound, when the acknowledgement times out, then the error and the run's end record name, besides A8473e's cause: whether the new run's program was still alive or had exited (with its exit code), the last 5 lines it printed (cut to 500 bytes), and whether an outside holder of the conversation was found (its pid) or none was. The text never says `another live copy of the conversation may hold it` when no holder was found. Tests: `ate1_a_timeout_names_the_runs_liveness_and_last_output`, `ate1_a_timeout_with_no_holder_does_not_blame_one` (`crates/agents/tests/scenarios/resume.rs`; fake Claude that prints a line and never signals, then one that exits 1).

**ATE2 a start signal that was sent is found.** Given a resume whose new run's `SessionStart` signal is Spooled or parked while the ack waits (the Terminal id was recorded after the signal arrived, or the Spool drains at the bound), when the bound ends, then the ack is taken from that signal and the resume succeeds, and the timeout fails only a run with no `SessionStart` for its Attempt in the Spool, the parked acks or the event log. Tests: `ate2_a_spooled_start_signal_acks_at_the_bound`, `ate2_a_run_with_no_start_signal_in_any_store_times_out` (`crates/agents/tests/scenarios/resume.rs`; the first fails on `main` if the signal is only in the Spool).

## Gates

Applies P4 (a lost signal is never silent) and P9 (a run that may have spent tokens is never started twice: ATE2 acks, never launches again). No App surface changes beyond the Rail's cause text. Observer on the Mac, outside CI: the owner resumes Agent 228 again; a failure now names liveness, last output and holder. A test no clause needs is cut under rule 10.
