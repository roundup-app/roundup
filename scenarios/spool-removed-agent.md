# A removed Agent's Spool lines leave the Spool (A8535)

Module: `crates/rupd` (drain), and `crates/agents` (`src/events.rs`, `src/removal.rs`, `src/ending.rs`) for A8686d. Ids: A8535a–A8535b, A8551a–A8551b, A8686a–A8686d. Work order: #8535; extends A8473b, which keeps a line the Daemon refuses; refs #8533, whose review found the case; A8551 narrows A8535a (work order #8551, found by the review of #8549). A8686 (work order #8686) holds the Spool to what its own Daemon owes; SP8684 (`scenarios/daemon-owed-cost.md`, #8705) built A8686a–c, and their tests are SP8684's.

## Checks on main

1. `crates/rupd/src/drain.rs`, `drain_agent`: an error reply or no answer leaves the line and every later line of its Agent.
2. `crates/rupd/src/bridge.rs`, `apply`: returns `Some(Err(..))` with the reply's error text, with no code a caller can match.
3. `crates/rupd/src/route/gates.rs`: answers `not_found("agent <id>")` for an Agent that is not in the Project.

**A8535a a removed Agent's lines leave the Spool.** Given Spool lines `a1:7`, `a1:8` for an Agent the Daemon has removed (it answers each with `not_found` for that Agent) and `b2:3` for a live Agent, when the Daemon drains, then the two `a1` lines are deleted without being applied, `b2:3` is applied and acked, and the Spool holds no line for `a1`; a later pass sends nothing for `a1`. Tests: `a8535a_a_removed_agents_lines_are_dropped` (`crates/rupd/tests`).

**A8535b any other refusal still keeps the line.** Given a line answered with an error other than `not_found` for its Agent (another Project's Daemon owns it, or the method fails), or not answered, when the Daemon drains, then the line and its Agent's later lines stay and are tried again after `RETRY` (A8473b). Tests: `a8535b_a_refused_line_other_than_a_removed_agent_stays` (`crates/rupd/tests`).

**A8551a a line is not dropped before the Rail lists its Agent.** Given a Spool line `c3:4` for a live Agent and a Daemon whose Rail has not yet listed any node (start-up), so the line's reply is `not_found` for `c3`, when the Daemon drains, then `c3:4` and its Agent's later lines stay in the Spool, nothing is logged as dropped, and the line is tried again after `RETRY`. Tests: `a8551a_a_line_for_an_unlisted_live_agent_stays` (`crates/rupd/tests`).

**A8551b a line is dropped once the Rail has listed and lacks its Agent.** Given the Rail has finished its first listing, which holds no node for `a1`, and `a1:7` answered `not_found` for `a1`, when the Daemon drains, then `a1:7` is dropped as A8535a says; and when the same reply comes with the Rail's first listing unfinished, the line stays (A8551a). Tests: `a8551b_a_line_is_dropped_only_after_the_rail_has_listed` (`crates/rupd/tests`).

**A8686a a drain tick reads only its own Daemon's Spool.** Given a Spool root holding 50 MB of lines other Daemons' Agents wrote and one line of this Daemon's own Agent, when one drain tick runs, then it applies the own line, opens none of the others and allocates under 1 MB. Each Daemon drains its own queue (SP8684c), so a line never applies to another Project's Agent of the same id; `seq/<agent>` stays one counter for every queue, so no two reports share an id and an Agent whose Daemon moved to a new socket keeps numbering above its Mark (MC20). Tests: `sp8684b_a_tick_reads_none_of_another_projects_items` and `sp8684b_a_tick_allocates_under_1mb` (`crates/rupd/tests`, 10,000 items and 300 MB), `sp8684c_a_daemon_sees_only_its_own_spool` (`crates/rpc/tests`).

**A8686b removing an applied line costs the same whatever the Spool holds.** Given a Spool that holds other lines, when an applied line is removed, then no other line is read or written. Tests: `sp8684c_removing_an_item_writes_no_other_item` (`crates/rpc/tests`).

**A8686c a line the Rail never issued leaves after one pass.** Given a line for Agent `356`, above the last id this Daemon's Rail issued, and the selector's answer `not found: Agent "356"; available …`, when the drain applies it once the Rail has listed, then the line leaves the Spool with one log line, decided by the error code and the Rail, never the text (A8551). Tests: `sp8684d_a_line_the_real_daemon_refuses_for_a_gone_agent_leaves_the_spool`, `sp8684d_a_dropped_line_is_logged_once` (`crates/rupd/tests`).

**A8686d a removed Agent keeps no transcript watch.** Given a lone Agent and a Workstream with a finished child, each with a transcript watch, when the lone Agent is removed and the Workstream is removed, then the Daemon holds no watch, transcript cursor or inbox fact for any of them. SP8684e starts none for an Agent the Daemon never accepted; this clause closes the way out for one it did. Tests: `a8686d_a_removed_agent_keeps_no_transcript_watch` (`crates/agents`, `src/events/watch_tests.rs`).

## Gates

Applies P4 (a lost signal is never silent: each dropped line is logged once with its Agent and `seq`) and P9. No App surface changes; `bridge::apply` returns the error code beside its text, and its one caller `drain_agent` changes in the same PR (Contract recipe of `.agents/builder.md`).
