# A removal never fails over a path that is already gone (RN9318a–RN9318b)

Module: `crates/agents` (`src/worktree/removal.rs`, `src/worktree/saved.rs`). Ids: RN9318a–RN9318b. Work order: [#9318](https://github.com/saadshahd/roundup/issues/9318). Terms: Agent, Worktree (`GLOSSARY.md`). Extends RM9142a (`scenarios/removal-failure-cause.md`) and AF8717j (`scenarios/agent-folders.md`).

Policy: a user met "Couldn't finish removing it. It is back on the Rail; try again." and the cause RM9142a now reports was `delete: worktree_failed: No such file or directory (os error 2)`. A path that is already gone is what a removal wants, so it is never a failure; Retry cannot help a failure of that kind.

**RN9318a a removal over a missing path succeeds.** Given an Agent whose removal was answered and, at each step of the delete, a path that step reads or moves is gone: (1) the folder is missing and git still lists it; (2) the folder's parent directory is missing; (3) the folder vanishes between the Daemon's existence check and the rename that sets it aside; (4) the folder's `.git` pointer file is missing, then when the removal's steps run, they finish: no failure event is sent, `rail.tree` does not list the Agent, git's list and `git branch` hold nothing of it, and work the folder still held is saved (AF8717b) before it goes. Test: `rn9318a_a_removal_over_a_missing_path_succeeds` in `crates/agents/tests/scenarios/` over the four states, with a real `git` in a temporary repository, the third made by a `git` on `PATH` that deletes the folder as `worktree prune` starts.

**RN9318b a real failure still names its cause.** Given a removal whose delete fails for a reason other than a missing path (a folder git cannot delete for lack of permission), when the steps run, then the failure event names step `delete` and the error's message (RM9142a), and the row returns with Retry. Test: `rn9318b_a_failure_other_than_a_missing_path_still_returns_the_row` in `crates/agents/tests/scenarios/`.

Checks retained on main:

| Check | Existing holder on main | Required observation |
| --- | --- | --- |
| 1 | `scenarios/removal-failure-cause.md`, **RM9142a**, **RM9142b** | The failure event names step and cause; a clean landed Agent removes without one. |
| 2 | `scenarios/agent-folders.md`, **AF8717b**, **AF8717c**, **AF8717j** | Work is saved before the folder goes; Undo remakes it. |
