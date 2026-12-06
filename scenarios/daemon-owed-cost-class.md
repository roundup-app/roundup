# The rest of the owed-cost class (OC8711)

Module: `crates/rupd` (`src/digest.rs`, `src/workstream_state.rs`, `src/machines.rs`, `src/github_channel.rs`, `src/extensions/mod.rs`, `src/resources.rs`), `crates/rup` (`src/mcp.rs`, `src/main.rs`), `crates/agents` (`src/claude_code/toolcall.rs`) and `crates/rpc` (`src/spool.rs`). Ids: OC8711a–OC8711j. Work orders: [#8711](https://github.com/roundup-app/roundup/issues/8711), [#8745](https://github.com/roundup-app/roundup/issues/8745) (follows #8684, #8705; extends SP8684h's audit). Terms: Spool, Daemon, Rail, Todo, Pad, Message, Machine, Extension, Worktree (`GLOSSARY.md`). Principles: P10 (one idle batch). Rule 7 holds.

The owner: "prevent it from happening again or any kind of that cluster of issues". The class is SP8684's: a Daemon's queue, watcher or periodic pass costs, per tick, what this Daemon owes now, never what the store holds in total or what other Daemons own; every item held for delivery, cache or temp file has a size cap where it enters and a way out; records the user owns are kept and read per tick only as far as they changed. A site whose pass costs under 1 ms on the owner's real store (`rup busy`, on the Mac) may be named in its PR body as within budget instead of changed; its guard test then stays as the proof. Three PRs: 1 `crates/rupd` (OC8711a–f), 2 the cut payloads (OC8711g–h, `crates/rup`, `crates/agents`), 3 the Spool expiry (OC8711i, `crates/rpc`). Fixtures are generated at 100x the owner's store, never committed.

**OC8711a the digest pass reads what changed.** Given a store 100x the owner's size (Rail, Todos, Pads, Messages) and a digest pass whose inputs are unchanged since the last one, when `digest.rs`'s periodic pass runs, then it reads no Rail, Todo, Pad or Message record and allocates under 1 MB, measured with the pattern of `crates/terminal/tests/idle_allocations.rs`; given one changed record, it reads that record only. Tests: `oc8711a_an_unchanged_digest_pass_reads_nothing_and_allocates_under_1mb`, `oc8711a_a_changed_record_is_the_only_one_read` (`crates/rupd/tests`).

**OC8711b the Workstream state pass reads what changed.** Given a Rail 100x the owner's size unchanged since the last pass, when the `workstream_state.rs` pass runs, then it reads no Rail record and allocates under 1 MB; a changed Workstream is read and told once. Tests: `oc8711b_an_unchanged_rail_pass_allocates_under_1mb`, `oc8711b_a_changed_workstream_is_the_only_one_read` (`crates/rupd/tests`).

**OC8711c the Machine pass skips when nothing changed.** Given a Machine list 100x the owner's size unchanged since the last pass, when the `machines.rs` pass runs, then it reads no Machine record and allocates under 1 MB; a changed Machine is read. Tests: `oc8711c_an_unchanged_machine_pass_allocates_under_1mb`, `oc8711c_a_changed_machine_is_read` (`crates/rupd/tests`).

**OC8711d the CI poll asks only for unfinished runs.** Given a Workstream with 1,000 finished run refs and one unfinished, when `github_channel.rs` polls, then it requests the one unfinished run and none of the 1,000, and the poll stops when none is unfinished. Test: `oc8711d_a_poll_requests_only_unfinished_runs` (`crates/rupd/tests`), counting requests through the channel's injected client.

**OC8711e a file event rescans only the changed Extension.** Given 1,000 Extensions and a file event in one, when `extensions/mod.rs` reacts, then it reads that Extension's files only and allocates under 1 MB; an event outside any Extension reads none. Tests: `oc8711e_an_event_rescans_only_its_extension`, `oc8711e_an_idle_extensions_folder_allocates_under_1mb` (`crates/rupd/tests`).

**OC8711f a Worktree's disk size leaves with it.** Given a disk-size result held for a Worktree, when the Worktree is removed, then `resources.rs` holds no result for its path, and the map's size equals the count of live Worktrees after 1,000 add-and-remove cycles. Test: `oc8711f_a_removed_worktrees_disk_size_is_dropped` (`crates/rupd/tests`).

**OC8711g an MCP call spools its params cut.** Given an MCP call whose params are 10 MB, when `crates/rup/src/mcp.rs` spools it, then the Spool line is under 16 KB, cut by the one function in `crates/agents` (`claude_code/toolcall.rs`) that `rup signal` uses (SP8684a), and the cut line applies as a call with the preview in the field. Test: `oc8711g_a_10mb_mcp_call_spools_under_16kb` (`crates/rup/tests`).

**OC8711h PreToolUse and PermissionRequest spool `tool_input` cut.** Given a PreToolUse or PermissionRequest payload whose `tool_input` is 10 MB, when `rup signal` spools it, then the line is under 16 KB, and the cut line gives the same Status and permission request as the whole payload. Tests: `oc8711h_a_10mb_tool_input_spools_under_16kb` (`crates/rup/tests`), `oc8711h_the_cut_tool_input_applies_as_the_whole_payload` (`crates/agents`).

**OC8711i a Spool folder of a Daemon that never comes back expires.** Given Spool folders of a Daemon unseen for the expiry window and of one seen inside it, when a Daemon runs its expiry pass, then it removes the first and leaves the second and its own; the pass lists the Spool root's folders once and opens no item. Policy for the window: 30 days since the folder's last write, one constant. Test: `oc8711i_a_spool_folder_unseen_for_the_window_is_removed` (`crates/rpc/tests`).

**OC8711j a hold watched again is polled under its new run keys.** Given a hold `h1` that has reported and finished, when `github_channel.rs` is told to watch `h1` again and a run under a new key exists, then the next poll lists the whole `RUNS` to find it, requests the new run, applies its report, and returns to requesting only unfinished runs once `h1` has reported again. Test: `oc8711j_a_hold_watched_again_is_polled_under_its_new_run_key` (`crates/rupd/tests`), counting requests through the channel's injected client.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rpc -p rupd -p rup -p agents -E 'test(oc8711)'` | exit 0, OC8711a–j selected | command, exit code, failed test or missing selection |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
