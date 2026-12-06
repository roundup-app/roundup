# A terminal core restart ends no Agent (CR8718)

Modules: `crates/agents` (the run's stream end), `crates/terminal`, `crates/contracts` (one RPC method, CR8718c), `apps/desktop` (the webview). Ids: CR8718a–CR8718c. Work order: [#8718](https://github.com/roundup-app/roundup/issues/8718). Terms: Agent, Terminal, Daemon (`GLOSSARY.md`). Extends MC52, MC53 and MC56 (`scenarios/machine-terminal-host.md`) and A5335a (`scenarios/daemon-restart-children.md`); their other clauses hold.

Measured 2026-12-06 02:49Z: the core's registry writer stopped when the disk filled, so every `agent.spawn` failed; `herdr-core server restart` kept every program alive in its holder, yet the Daemon marked three live Agents "exited by signal: host died", dropped their Terminals and refused their Messages.

## Checks on main

1. `crates/agents/src/agent/run.rs`, `Run::exit_end`: reads an exit with no code as `EndedBy::HostDied`, whatever the core still holds.
2. `crates/agents/src/owners.rs`, `Agents::reattach_owners`: attaches a saved owner whose core terminal still matches, at the Daemon's open only.
3. `scenarios/machine-terminal-host.md`, heading `MC53 a lost connection reconnects and reads the list again`: reconnects for a start, never for a Terminal already attached.

**CR8718a a stream end that the core's list contradicts is no exit.** Given an Agent with a live Terminal whose stream from the core ends, and the core's live list (MC52) still holds that Terminal for the Agent and Attempt, when the Daemon reads the end, then it reattaches the Terminal as `reattach_owners` does at open, and the Agent's row keeps its Status, its Terminal and its Attempt, records no end (no `host died`) and no `terminal gone`. Given the list no longer holds the Terminal, or the core cannot be reached within MC53's bound, then the end stands as today. Test: `cr8718a_a_stream_end_with_the_program_still_listed_reattaches` (`crates/agents/tests/scenarios/`), with the test-support core (MC57), asserting the end is never recorded and the launch count is unchanged; and `cr8718a_a_stream_end_with_the_program_gone_still_ends_the_run`.

**CR8718b after a core restart a Message reaches the Agent and Resume is not offered.** Given CR8718a's Agent working before the core restarts with its holder keeping the program (the test-support core restarted with its Terminals kept), when the Daemon reattaches, then the Agent's Status is still `working`, a Message sent to it is delivered to the same program once, and the Agent's available actions hold no Resume. Test: `cr8718b_a_core_restart_keeps_status_takes_a_message_and_offers_no_resume` (`crates/agents/tests/scenarios/`), asserting the Status, the Message in the program's input once, the launch count of one and the actions of the row (`agent.get`).

**CR8718c a stopped registry writer is a needs-you state with one action.** Given the core refuses a start because its registry cannot be saved, when the App shows it, then it shows that new Agents cannot start, in user labels, with exactly one button, `Restart core`, and never the core's own error text; the button restarts the core through one new RPC method (the Contract recipe: its name in `GLOSSARY.md`, every caller in the same PR), after which MC53 reconnects, CR8718a reattaches every live Agent, and the next start succeeds with one program. The state is `needs-you` (U7259) and clears when a start succeeds. Tests: `cr8718c_a_registry_failure_maps_to_one_labelled_action` (a table asserting the code maps to the label, the button and no `herdr` text, the core's error absent); `cr8718c_restart_core_keeps_live_agents_and_the_next_start_succeeds` (`crates/agents/tests/scenarios/`, the test-support core refusing saves, then restarted). Policy: the label's wording and look are the design critic's.

## Gates

Applies P9 (a program that may have spent tokens is never started a second time: a stream end the core's list contradicts is not a reason to resume) and P4. CR8718c changes an App surface, so its Checks are named by the PR that implements it. `loop/rules.sh vocab` exits 0.
