# Terminals share threads (TT9051)

Module: `crates/terminal` (`src/spawn.rs`, `src/stream.rs`, `src/host.rs`) and `scenarios/` only for this specification. Ids: TT9051a–TT9051b. Work order: [#9051](https://github.com/roundup-app/roundup/issues/9051) (completes FE8927a's whole-Daemon thread bar). Terms: Daemon, Agent, Terminal (`GLOSSARY.md`). Principles: P10 (idle cost).

The Daemon starts two OS threads per Terminal, `terminal-<n>-input` and `terminal-<n>`, so its thread count was 25 at 1 Agent, 43 at 10 and 103 at 40. Terminal input and output move onto a shared pool or one async task per Terminal. No public RPC or contract changes. The test names below are implementation acceptance, not claims that tests exist.

## Checks on main

1. `crates/terminal/src/spawn.rs`, `Terminals::spawn`: the two `std::thread::Builder` sites named `terminal-{number}-input` and `terminal-{number}` that this work removes.
2. `scenarios/file-event-stream.md`, FE8927a: the Daemon's thread count at 1, 10 and 40 Agents differs by at most 2.
3. `scenarios/terminal.md` and `scenarios/terminal-stream.md`: every existing Terminal input and output test keeps passing.

**TT9051a A Terminal owns no OS thread.** Given a Daemon with N Terminals, when each is spawned and typed into, then the number of threads the Terminals start is the same for N = 1, 10 and 40 (at most 2 apart), and no thread is named `terminal-<n>` or `terminal-<n>-input`. Input and output run on a shared pool or one async task per Terminal; no type is named after an _Avoid_ word of `GLOSSARY.md` (`worker`). Tests: `tt9051a_forty_terminals_start_no_thread_each` (spawns 1, 10 and 40 Terminals on a fake pty and compares the process thread count, at most 2 apart; in `crates/terminal`), `tt9051a_no_terminal_thread_builder_in_source` (a source scan of `crates/terminal/src` for `thread::Builder` with a `terminal-` name; a failure names the path).

**TT9051b Terminal input and output behave as before.** Given a Terminal on the shared threads, when input is typed (queued input included), the program prints, the program exits or a Machine's link is lost and found again, then the bytes, order, exit code and relink are those the existing tests assert. Tests: the existing Terminal tests of `scenarios/terminal.md` and `scenarios/terminal-stream.md` pass unchanged (policy: no assertion in them is edited to fit).

## Not

The idle CPU cost of the memory guard (#8900) and the file-event stream (FE8927), which costs one thread.

## Verification

Policy: tests use a fake pty, no real `claude`, browser or PTY process; the Daemon's thread count at 1, 10 and 40 real Agents is measured on the user's Mac and recorded on #9051 (no Linux observer sees it; a missing observation is not a pass).

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p terminal -E 'test(tt9051)'` | exit 0, elapsed < 300 s, both tests selected | command, exit code, failed or missing test |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `python3 loop/orders.py check <issue-body-file>` | exit 0 before editing the Issue | command, exit code, invalid field |
