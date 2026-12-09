# A kill that times out frees the Terminal's feed

Module: `crates/terminal`. Ids: TK9257. Work order: [#9257](https://github.com/saadshahd/roundup/issues/9257), found by the review of #9256. Terms: Terminal (`GLOSSARY.md`). No contract, App seam command or Token changes.

## Checks on main

1. The stopping mark and the kill's wait: `crates/terminal/src/program.rs`, `KILL_WAIT`, `kill`; `crates/terminal/src/lib.rs`, `mark_stopping`.
2. The feed that stops yielding for a marked Terminal: `crates/terminal/src/host.rs`; X14 in `scenarios/terminal-stream.md`.

## Acceptance

**TK9257 a kill that times out clears the stopping mark.** Given a Terminal whose program ignores the stop and keeps flooding, and a second Terminal on the same worker echoing keystrokes, when `Terminals::kill` on the first returns "the program did not stop" after `KILL_WAIT`, then the first Terminal is no longer marked stopping, so its feed yields per frame again (TE9163b) and the second Terminal's echo is delivered before more than one flood frame. Given a kill whose program ends within `KILL_WAIT`, then it returns `Ok` as before. Tests: `tk9257_kill_timeout_clears_stopping_mark` (`crates/terminal/tests/`; a program that ignores the stop, `KILL_WAIT` shortened through a test-only parameter or paused tokio time, asserting the mark is clear after the error); `tk9257_ended_program_kill_is_ok`.
