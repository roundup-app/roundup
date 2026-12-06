# Resume unfinished work after a signal (RS8854)

Module: `crates/agents` (`agent/run.rs`, `rail_view.rs`), `crates/storage` (the stored end). Ids: RS8854. Work order: [#8854](https://github.com/roundup-app/roundup/issues/8854), found by the review of #8826. Amends U7211d. Changes no RPC method, App seam command or Token (rule 4). Terms: Daemon, Agent, Terminal (`GLOSSARY.md`).

## Checks on main

1. `crates/agents/src/agent/run.rs`, `RunEnd`: a run's end names `ended_by` (A8473e); it lives in the running Daemon only.
2. `scenarios/execution-recovery.md`, U7211d: ⌘K then `U` offers "Resume unfinished work" while an Agent has work U7211a would show.
3. `scenarios/execution-recovery.md`, U3078g: a stopped Agent stays stopped; Resume starts no program.

**RS8854 an end an outside signal made survives a Daemon restart.** Given Agents whose programs an outside signal ended (`ended_by` `host_died`, not the user's stop) while each held unfinished work, when the Daemon restarts, then each Agent's end still names `ended_by` as before the restart, and the Agent's view and ⌘K then `U` (U7211d) offer Resume unfinished work for it as they do for an Agent that stopped idle. An Agent the user stopped keeps `user_stop` and stays out of that offer (U3078g). The restart sends nothing and starts no program. Tests: `rs8854_a_signalled_end_survives_restart` (`crates/agents/tests/`, with a fake Claude; asserts the stored and reread `ended_by`) and `rs8854_resume_is_offered_for_signalled_agents_after_restart` (same directory; asserts `message.reconcileWork` reports their actions and none for the user-stopped Agent).

## Gates

Applies P3 (the user is told only of Agents that need them), P9 (a restart starts nothing) and P6 (the end is stored, not inferred). The stored end is an additive migration (MG1), so an existing Project opens as before. No visual Check moves.
