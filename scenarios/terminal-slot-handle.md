# Output and input tasks hold their Terminal's slot handle

Module: `crates/terminal`. Ids: TL9170a–TL9170b. Work order: [#9170](https://github.com/roundup-app/roundup/issues/9170), after [#8932](https://github.com/roundup-app/roundup/issues/8932) (`scenarios/terminal-single-copy.md`, TL8932d). Terms: Terminal (`GLOSSARY.md`).

After #8932, live Terminals sit in a slot table and a lookup by id (`Table::get` in `crates/terminal/src/slots.rs`, which #8932 adds) scans the table under its lock. Afterwards each Terminal's output task and input task take its slot handle once, when they start, and every chunk and every key indexes that handle: no id scan runs on the output or write path, whatever the number of live Terminals. What a Terminal prints and the keys it receives do not change.

## Checks on main

1. The lookup by id: `crates/terminal/src/lib.rs`, the `table: Mutex<BTreeMap<u64, Entry>>` field of the Terminal host and its `table` accessor.
2. The write path: `crates/terminal/src/input.rs`, `write_at`.
3. The output path: `crates/terminal/src/stream.rs`, `publish`.
4. The slot-handle law the work builds on: `scenarios/terminal-single-copy.md`, TL8932d (a lookup indexes a slot handle; a closed Terminal's handle is refused).

## Acceptance

**TL9170a the output and input tasks look a Terminal up once.** Given 16 live Terminals and a counter on `Table::get`, when one Terminal receives 1000 chunks and 1000 single-key writes, then the counter reads at most 1 per task (the lookup at start) and every chunk and key reaches the Terminal that was addressed. Test: `tl9170a_tasks_hold_the_slot_handle`, in `crates/terminal/src/slots.rs`'s tests.

**TL9170b a held handle is refused once its Terminal closes.** Given an output task and an input task holding a Terminal's slot handle, when the Terminal closes and a new Terminal reuses its slot, then the old tasks' next chunk and key are refused, and the new Terminal's output and input are untouched. Test: `tl9170b_held_handle_is_refused_after_reuse`, in `crates/terminal/src/slots.rs`'s tests.

Policy: the key path still allocates 0 (TL8932d) and rule 7 budgets (`docs/perf.md`) hold unchanged; no visual Check, Token or App seam command changes.

Progress and engineering questions live on #9170.
