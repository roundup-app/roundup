# A removed Agent's Spool lines leave the Spool (A8535)

Module: `crates/rupd` (drain). Ids: A8535a–A8535b, A8551a–A8551b, A8684a–A8684b (`crates/agents`). Work order: #8535; extends A8473b, which keeps a line the Daemon refuses; refs #8533, whose review found the case; A8551 narrows A8535a (work order #8551, found by the review of #8549).

## Checks on main

1. `crates/rupd/src/drain.rs`, `drain_agent`: an error reply or no answer leaves the line and every later line of its Agent.
2. `crates/rupd/src/bridge.rs`, `apply`: returns `Some(Err(..))` with the reply's error text, with no code a caller can match.
3. `crates/rupd/src/route/gates.rs`: answers `not_found("agent <id>")` for an Agent that is not in the Project.

**A8535a a removed Agent's lines leave the Spool.** Given Spool lines `a1:7`, `a1:8` for an Agent the Daemon has removed (it answers each with `not_found` for that Agent) and `b2:3` for a live Agent, when the Daemon drains, then the two `a1` lines are deleted without being applied, `b2:3` is applied and acked, and the Spool holds no line for `a1`; a later pass sends nothing for `a1`. Tests: `a8535a_a_removed_agents_lines_are_dropped` (`crates/rupd/tests`).

**A8535b any other refusal still keeps the line.** Given a line answered with an error other than `not_found` for its Agent (another Project's Daemon owns it, or the method fails), or not answered, when the Daemon drains, then the line and its Agent's later lines stay and are tried again after `RETRY` (A8473b). Tests: `a8535b_a_refused_line_other_than_a_removed_agent_stays` (`crates/rupd/tests`).

**A8551a a line is not dropped before the Rail lists its Agent.** Given a Spool line `c3:4` for a live Agent and a Daemon whose Rail has not yet listed any node (start-up), so the line's reply is `not_found` for `c3`, when the Daemon drains, then `c3:4` and its Agent's later lines stay in the Spool, nothing is logged as dropped, and the line is tried again after `RETRY`. Tests: `a8551a_a_line_for_an_unlisted_live_agent_stays` (`crates/rupd/tests`).

**A8551b a line is dropped once the Rail has listed and lacks its Agent.** Given the Rail has finished its first listing, which holds no node for `a1`, and `a1:7` answered `not_found` for `a1`, when the Daemon drains, then `a1:7` is dropped as A8535a says; and when the same reply comes with the Rail's first listing unfinished, the line stays (A8551a). Tests: `a8551b_a_line_is_dropped_only_after_the_rail_has_listed` (`crates/rupd/tests`).

**A8684a no watcher starts for an Agent the Daemon has not accepted.** Given an `agent.signal` carrying a `transcript_path` for an id the Daemon's runs do not hold (another Project's Agent, or one removed), when the Daemon handles it, then no transcript watch, cursor or link read starts and the call answers `not_found`; for a live Agent the watch starts as B50(c) says. Tests: `a8684a_a_signal_for_an_unknown_agent_starts_no_watch_and_a_removed_one_drops_it` (`crates/agents/src/events/tests.rs`).

**A8684b removing an Agent ends its watch.** Given an Agent with a transcript watch, when the Agent is removed, then its watch, read cursor and inbox fact are dropped, so the watchers a Daemon holds never exceed its live Agents. Tests: the same test, through `InboxState::forget`, the one call `removal` makes.

## Gates

Applies P4 (a lost signal is never silent: each dropped line is logged once with its Agent and `seq`) and P9. No App surface changes; `bridge::apply` returns the error code beside its text, and its one caller `drain_agent` changes in the same PR (Contract recipe of `.agents/builder.md`).
