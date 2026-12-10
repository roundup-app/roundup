# An Agent hands a Todo to another open Project without starting an Agent there (X9480a–X9480c)

Module: `crates/rupd`, `crates/rup`, `crates/contracts`, `apps/desktop/src/app/`. Ids: X9480a–X9480c. Work order: [#9480](https://github.com/saadshahd/roundup/issues/9480). Specification only: merging this file delivers no capability.

Observed in Project `selective` (2026-12-10): an Agent in `editorial-packages` had no way to update and assign Todos `106` and `107` there, so it called `project.start` twice (A5765a). Each call left an idle root Agent and a Worktree with its branch on `selective`'s Rail, and one failed to assign to `"hum"`. A Todo handoff is a typed Todo call, never a started Agent.

## Checks on main

1. `scenarios/agent-project-start.md`, A5765a: `project.start` creates exactly one persistent root row per call, with a Worktree for an Agent; it is the wrong tool for a Todo action.
2. `scenarios/todos.md`, T17: `todo.assign` takes any caller and an `Actor` owner, and its `ext` owner is `INVALID_PARAMS`; T7: `todo.update` changes title and body.
3. `scenarios/agent-project-start.md`, Contract and relay policy: the App's registered `action.serve` connection is the only path from one Project's Agent to another Project; an Agent never gets another Daemon's socket or general RPC access.

## Behavioral acceptance

**X9480a A cross-Project Todo call creates no row and no Worktree.** Given Projects A and B open, A's Agent `builder` and Todos 106 and 107 in B, when the Agent calls `todo.update` and `todo.assign` on B's Todos through A (the same typed relay as A5765, which asks no confirmation for an open Project), then B's Todos change as T7 and T17 say, with a `wrote` Touch by the source Agent's Actor, and B's `rail.tree`, B's Worktrees and git branches and A's Rail read as before the calls; no vendor launches. Test: `x9480a_a_cross_project_todo_call_adds_no_row_or_worktree` (table over update and assign; compare `rail.tree`, the Worktree list and branch names before and after).

**X9480b A Todo can be handed to the target's `hum` Extension.** Given B's Extension `hum` is installed, when the Agent calls `todo.assign` on B's Todo with owner `hum`, then it is assigned as T17 says to an Extension owner: the owner is the Extension, the call returns the Todo, and `hum` is told as an owner is told in `scenarios/delegate-board.md`; an unknown Extension name is `NOT_FOUND` with the name in its message, and neither case creates a row or a Worktree. Policy: if T17's rejection of an `ext` owner must change, this PR's implementation amends T17 in the same change, naming its tests. Test: `x9480b_a_todo_assigned_to_an_extension_creates_no_agent`.

**X9480c An unopened or missing target changes nothing.** Given C absent from the App's open Projects, when the Agent calls a cross-Project Todo method at C, then it waits for A5765b's one confirmation and, on Refuse, A5765c's `FORBIDDEN` with no Todo changed; with no App registered it returns `APP_CLOSED` (A5765f). A target that is not a folder is `NOT_FOUND`. No kind of this call reaches `project.start`, and an Agent that has no typed Todo call for the target is told so, not offered a started Agent. Tests: `x9480c_refuse_and_no_app_change_no_todo`, `x9480c_no_path_starts_an_agent_for_a_todo`.

## Scope

One Contract change (Contract recipe of `.agents/builder.md`): a typed target path on the Todo methods an Agent may call, relayed as A5765 does, with `rup` and `rup mcp` faces changed together (I1) and `GLOSSARY.md` gaining any new code spelling. Not here: a general cross-Project RPC proxy, an ephemeral Agent runner, new permissions, or changes to M1–M10.
