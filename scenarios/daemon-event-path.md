# Daemon event path

Module: `crates/rpc`, `crates/rupd`. Ids: EVP8930a–EVP8930e. Work order: [#8930](https://github.com/roundup-app/roundup/issues/8930). Terms: Event, Event log, Event number (`GLOSSARY.md`). Principles: P10.

These clauses bound the work one Event costs: one encode, no lock across a log write, no per-Event prune. No Event shape, replay window (`EVENT_WINDOW`) or contract changes.

## Checks on main

1. `crates/rupd/src/event_log.rs`, `d10_every_event_but_terminal_output_is_saved_and_numbered`, `d10_numbers_never_repeat_across_a_reopen`, `d11_a_subscribe_for_every_kept_event_never_expires` and `d11_an_after_older_than_the_window_names_the_oldest_kept`: numbering, replay from an Event number and expiry.
2. `crates/rpc/src/module.rs`, `Bus::emit` and `Bus::saved_after`: the order lock and the save-then-send order that B44 relies on.

**EVP8930a One encode per Event.** Given a Bus with N subscribers on the Daemon's connections, when one Event is emitted, then it is encoded to JSON once and each subscriber's frame shares that buffer, so allocations per Event are the same at 1 and 10 subscribers. Test: `evp8930a_allocations_per_event_do_not_grow_with_subscribers`, in `crates/rupd`: a counting allocator measures the production emit-to-frame path at 1 and 10 subscribers after identical warm-up and asserts equal counts, and that the frames carry byte-identical text. The first run records the measured counts on #8930 (policy).

**EVP8930b No lock across a log write.** Given a log writer that stalls, when an Event is emitted, then `emit` returns within 1 ms: the order lock covers only assigning the Event number, never the write. Events the log accepted reach subscribers in Event-number order, and an Event the log refuses is dropped as today with the message to stderr. Test: `evp8930b_a_stalled_log_writer_does_not_hold_emit`, in `crates/rpc`, with a writer that blocks until released; assert `emit` returns in under 1 ms, then release it and assert every emitted Event arrives once, in order.

**EVP8930c No per-Event prune.** Given a 100 000-Event run, when each Event is emitted, then the log issues no per-Event `DELETE`: the last `EVENT_WINDOW` Events are kept in a fixed ring and persisted in batches, and pruning happens per batch. Test: `evp8930c_a_long_run_issues_no_per_event_delete`, in `crates/rupd`: count statements on the connection over 100 000 Events and assert the `DELETE` count is below the batch count; assert the kept range is exactly the last `EVENT_WINDOW` numbers.

**EVP8930d Order, replay and durability hold.** Given Check 1's cases, when the three changes above are in, then subscribers receive the same Events in the same order, replay from an Event number returns the same list as before, `EVENTS_EXPIRED` names the same oldest kept number, and no Event the log accepted is lost, including across a reopen after a batch is flushed on close. Tests: Check 1's four tests stay green unchanged, and `evp8930d_every_accepted_event_survives_a_reopen`, in `event_log.rs`, emits past one batch and a part-batch, reopens and asserts every accepted Event is read back with its number.

**EVP8930e A failing log write loses nothing it can keep, and says so.** Given a log whose batch write fails, when Events keep arriving and the write later succeeds, then the failed batch stays queued ahead of later Events, each failed flush writes its message to stderr, and the next successful flush persists every queued Event once, in Event-number order, so a reopen reads them all back. Given the write keeps failing past `EVENT_WINDOW` queued Events, then the oldest queued Events are dropped, never the newest, and the message to stderr names the dropped Event numbers. Test: `evp8930e_a_failed_write_is_retried_in_order_and_bounded`, in `crates/rupd` `event_log.rs`: make the write fail by an injected fault (a read-only or locked `project.db` connection), emit past one batch, assert the error is returned and `unwritten` holds the batch; lift the fault, flush, reopen and assert every Event is read back once in order; repeat with more than `EVENT_WINDOW` failures and assert the newest `EVENT_WINDOW` survive.

## Verification

Policy: in-memory or temp-dir fixtures, no child process, PTY or browser; test counts and ordering, not wall-clock speedups, except EVP8930b's 1 ms bound on a blocked writer. The implementation applies rule 9 before adding a ring or counting-allocator helper.

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rpc -p rupd -E 'test(evp8930) \| test(d10_) \| test(d11_)'` | exit 0, all six new tests selected | command, exit code, failed or missing test |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
