# `rup busy` splits CPU by thread kind on macOS (BT9027)

Module: `crates/rpc` (`src/busy.rs`) and `scenarios/` only for this specification. Ids: BT9027a–BT9027b. Work order: [#9027](https://github.com/roundup-app/roundup/issues/9027) (extends FC8936a). Terms: Daemon, Busy counters (`GLOSSARY.md`). Rule 7 holds.

`os_threads` lists no thread off Linux, so on macOS every thread's CPU counted as `runtime` and the `watcher` and `blocking` rows read 0.

**BT9027a macOS lists each thread with its name and CPU.** Given a macOS process with threads named `tokio-runtime-worker`, `notify-rs fsevents loop` and `tokio-runtime-blocking`, when `os_threads` reads it, then it returns one reading per thread, named by the thread's `pthread` name and holding its user plus system CPU ms, read through `proc_pidinfo` (`PROC_PIDLISTTHREADS`, then `PROC_PIDTHREADINFO` per id) from the `libproc` crate, and `thread_rows` counts each in the row its name says. A thread that exits between the list and its read is skipped, and a failed list returns no threads, so `thread_rows` keeps counting the unlisted CPU as `runtime` (policy). The reading of one `proc_threadinfo` (`pth_name`, `pth_user_time`, `pth_system_time`, in nanoseconds) is a pure function, so Linux CI runs it. Tests: `bt9027a_thread_info_becomes_a_named_reading_in_ms` (an injected `proc_threadinfo`: name kept, user and system nanoseconds summed to ms), `bt9027a_watcher_and_blocking_threads_fill_their_rows` (injected macOS-shaped readings through `thread_rows`: `watcher` and `blocking` over 0, `runtime` holds only worker CPU and the unlisted remainder), in `busy.rs`. The macOS `os_threads` call itself runs on the `macos-latest` job of `check`.

**BT9027b the owner reads the split on the Mac (observer).** Given the build after BT9027a on the owner's Mac, when `rup busy` is read after 10 min with Agents working, then `watcher` and `blocking` each show CPU over 0 and the four kind rows sum to at least 90% of the Daemon's process CPU-time delta (FC8936a). Observer: the user on the Mac (L46); policy.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rpc -E 'test(bt9027)'` | exit 0, BT9027a's two tests selected | command, exit code, failed test or missing selection |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
