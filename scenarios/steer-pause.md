# A Steer's pause holds no runtime thread (SP9076)

Module: `crates/agents` (`src/claude_code/mod.rs`, `src/steer.rs`) and `crates/terminal` (`src/stream.rs`), and `scenarios/` only for this specification. Ids: SP9076a. Work order: [#9076](https://github.com/roundup-app/roundup/issues/9076) (extends TT9051). Terms: Daemon, Agent, Steer, Terminal (`GLOSSARY.md`). Principles: P10 (idle cost). Rule 7 holds.

A Steer writes its paste, waits `SUBMIT_PAUSE` (100 ms) and writes the `\r` (`write_submitted`). The wait must hold no runtime worker, so a Steer to many Agents at once leaves RPCs and timers on time. `type_queued` runs each input on the blocking pool (TT9051); this scenario pins that for the pause.

## Checks on main

1. `crates/agents/src/claude_code/mod.rs`, `write_submitted`: the `std::thread::sleep(SUBMIT_PAUSE)` between the paste and the `\r`.
2. `crates/terminal/src/stream.rs`, `type_queued`: each input runs under `tokio::task::spawn_blocking`.
3. `scenarios/terminal-threads.md`, TT9051b: Terminal input keeps its bytes and order.

**SP9076a A Steer to many Agents stalls no runtime task.** Given a multi-thread runtime of W worker threads and 2·W Terminals on a fake pty, each a Steer's `write_submitted` effect through `Terminals::write_with`, when all 2·W Steers start at the same moment while a timer task ticks every 10 ms, then no tick is later than 50 ms past its due time, and every Terminal receives its paste, then its `\r` at least `SUBMIT_PAUSE` after, with no other write between. Tests: `sp9076a_steer_to_many_terminals_stalls_no_timer` (W = 2, 4 Terminals, a writer that records each write's instant; asserts the worst tick lateness and the paste, pause and `\r` order; in `crates/agents/tests`). A fix may move the pause to an async sleep or keep the blocking pool; the test holds either.

## Not

The 100 ms pause itself (its length is `SUBMIT_PAUSE`'s reason), and a Steer's end-to-end latency to the Agent.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p agents -E 'test(sp9076)'` | exit 0, elapsed < 60 s, the test selected | command, exit code, failed or missing test |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `python3 loop/orders.py check <issue-body-file>` | exit 0 before editing the Issue | command, exit code, invalid field |
