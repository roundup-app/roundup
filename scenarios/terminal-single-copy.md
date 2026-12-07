# One copy of Terminal output, no allocation per key

Module: `crates/terminal` and `crates/rupd` (`output.rs`). Ids: TL8932a–TL8932e. Work order: [#8932](https://github.com/roundup-app/roundup/issues/8932), after [#8931](https://github.com/roundup-app/roundup/issues/8931) (`scenarios/terminal-binary-output.md`). Terms: Terminal, Daemon, Agent (`GLOSSARY.md`).

The Daemon keeps each Terminal's output twice, in the terminal crate's Log (1 MiB, `LOG_BYTES`) and in a second 1 MiB log in `crates/rupd/src/output.rs`; each chunk is parsed, copied into the Log and wrapped in an `Arc` under the screen lock; the Terminal tables are `BTreeMap`s by id; each key is copied with `to_vec`. Afterwards each Terminal holds one log of its output, which the catch-up read and the checkpoint read; live Terminals sit in a flat array addressed by slot handles; the screen lock covers the parse only; a key reaches the PTY without an allocation. Neither the on-screen output nor the keys sent change, and no scrollback the Daemon holds today is lost.

## Checks on main

1. Parse, Log copy and `Arc` per chunk under the screen lock: `crates/terminal/src/stream.rs`, `publish`.
2. The Log and its checkpoint: `scenarios/terminal-output-memory.md`, X5639a; `crates/terminal/src/output.rs`.
3. The second log: `crates/rupd/src/output.rs`, `Port`, `forward`.
4. Tables by id: `crates/terminal/src/lib.rs`, `table`, `program_ends`, `user_input`.
5. One copy per key: `crates/terminal/src/input.rs`, `write_at`.
6. Catch-up and screen: `crates/terminal/src/screen.rs`, `catch_up`; `scenarios/terminal-stream.md`, X14.
7. Frames and their allocation bar: `scenarios/terminal-binary-output.md`, TF8931b.

## Acceptance

**TL8932a one log per Terminal serves the live stream, the catch-up and the checkpoint.** Given a Terminal that has output 3 MiB of seeded pseudo-random bytes in 8 KiB chunks, when a subscriber reads from its oldest retained offset and `terminal.catchUp` is called, then the subscriber's bytes and the catch-up both come from the terminal crate's Log, the Daemon holds no second log of those bytes, the checkpoint advances over each evicted byte once, and the retained bytes equal the last `LOG_BYTES` of the input. Test: `tl8932a_the_daemon_keeps_no_second_log`, in `crates/rupd/src/output.rs`'s tests, which asserts the subscriber's bytes equal the Log's suffix and that `Port` holds no byte buffer; the removal of the duplicate log is also reviewed in the diff.

**TL8932b heap per Terminal is at most the log cap plus the screen.** Given a Terminal fed 8 MiB of seeded output, when allocation counting reads live bytes before the feed and after it, then the growth is at most `LOG_BYTES` plus the screen's cell and scrollback storage plus 64 KiB of fixed state. Test: `tl8932b_heap_per_terminal_is_log_plus_screen`, in `crates/terminal/src/output.rs`'s tests, with a counting global allocator isolated from other tests.

**TL8932c the parse holds the screen lock and nothing else does.** Given output arriving in a Terminal while a second task reads its screen, when a chunk is published, then the Log append, the status records and the listeners' send run after the screen lock is released, and a chunk's bytes are not copied into an `Arc` before the broadcast. Test: `tl8932c_publish_releases_the_screen_lock_before_the_log_append`, in `crates/terminal/src/stream.rs`'s tests, which holds a listener that tries the screen lock inside its receive and asserts it succeeds, and counts allocations per 8 KiB chunk at no more than 1.

**TL8932d a key reaches the PTY with 0 allocations; live Terminals sit in a flat array.** Given a running Terminal and 1000 single-key writes of the keys an echo probe sends, when allocation counting encloses `write_at` through the input thread's write, then the count is 0 and the bytes written equal the keys in order. Given 10 live Terminals, when output and writes address them, then each lookup indexes a slot handle and no `BTreeMap` keyed by id is on the output or write path. Tests: `tl8932d_a_key_allocates_nothing`, in `crates/terminal/src/input.rs`'s tests, with a counting global allocator and a fixture built before the counted region; `tl8932d_slot_handles_address_live_terminals`, in `crates/terminal/src/lib.rs`'s tests, which asserts a closed Terminal's slot handle is refused and a reused slot is not reachable through the old handle.

**TL8932e `terminal.catchUp` after an App reload returns the same screen.** Given a recorded session of seeded output with colours, cursor moves, a resize and an alternate screen, when `terminal.catchUp` runs before the change and after it on the same input, then the replies are byte-identical, and no scrollback the Daemon held (the Log's 1 MiB and the checkpoint) is missing. Test: `tl8932e_catch_up_matches_the_recorded_reply`, in `crates/terminal/src/screen.rs`'s tests, against a reply fixture recorded from `main` before the change (committed in the red-test commit).

Policy: the PR body states allocations and time per keystroke and per 8 KiB chunk on `main` and on head, from the counting tests above and one release-profile run. Typing echo p95 at most 2 ms above a plain `cat` PTY with 10 Agents working is measured by the Observer of TF8931d and TE9112c (`probe.py N pty` against `probe.py N daemon`) and is not asserted here; a tests-only Linux lane cannot stand in for it, so the implementation PR asks for that observation with `flag:needs-mac`. Existing rule 7 budgets (`docs/perf.md`) hold unchanged; no visual Check, Token or App seam command changes. Because one PR cannot hold all of it in 25 minutes, a build run takes TL8932a–b and e first, then TL8932c–d, and names the rest on #8932.

Progress and engineering questions live on #8932.
