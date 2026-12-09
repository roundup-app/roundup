# Agent Terminals start at the Project's last resize

Module: `crates/terminal`, `crates/agents` and `crates/rupd`. Ids: TS9271. Work order: [#9271](https://github.com/saadshahd/roundup/issues/9271). Terms: Daemon, Project, Agent, Terminal, App (`GLOSSARY.md`). No contract, App seam command or Token changes.

## Checks on main

1. `terminal.resize` handling: `crates/terminal/src/contract_handlers.rs` (`resize_terminal`), `crates/terminal/src/lib.rs` (`resize_in`), and `crates/rupd/src/route/mod.rs` (`Gate::TerminalResize`).
2. Fixed 80×24 fallbacks in `crates/agents/src`: `spawn.rs`, `door.rs`, `resume.rs`, `convert.rs`, `offshoot.rs`, `model_wiring.rs`, `printed_run.rs`, `owners.rs`, `import_work/publication.rs`.

## Acceptance

**TS9271 an Agent Terminal starts at the Project's last App resize, else 80×24.** Given a Project whose Daemon has handled an App `terminal.resize` (`ActorKind::User`) to 153×46 on any Terminal of that Project, when the Daemon starts an Agent (or another Agent Terminal with no caller-supplied size), even after that resized Terminal closes, then the new Agent's Terminal opens at 153×46. Given a Project whose Daemon has seen no App `terminal.resize` (or a Daemon restarted fresh), when the Daemon starts an Agent with no caller-supplied size, then its Terminal opens at 80×24. Given a start call whose caller passes `cols` and `rows`, then the caller's size still wins over the remembered size. Given a `terminal.resize` from a non-User actor (such as an Agent) or a phone resize through `Terminals::resize`, then it does not overwrite the Project's remembered App size; when the App calls `terminal.resize` while phone access is active, the Daemon still remembers the App's size. Outside tests, no `(80, 24)` or `cols: 80` literal remains in `crates/agents/src`; one named constant holds the 80×24 fallback. Tests: `ts9271_agent_starts_at_projects_last_app_resize_and_keeps_it_after_close` and `ts9271_agent_falls_back_to_80x24_and_keeps_caller_size` (`crates/agents/tests/scenarios/spawn.rs`); `ts9271_app_resize_remembered_with_phone_active` (`crates/rupd/src/route/mod.rs`).
