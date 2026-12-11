# A removal that failed once and fails again on Retry names a cause the Daemon can clear (RC9601a–RC9601b)

Module: `crates/agents` (`src/removal.rs`, `src/worktree/`), `crates/rupd` (`src/removal/deferred.rs`). Ids: RC9601a–RC9601b. Work order: [#9601](https://github.com/saadshahd/roundup/issues/9601). Terms: Agent, Worktree (`GLOSSARY.md`). Extends RM9142a–RM9142b (`scenarios/removal-failure-cause.md`) and RN9318a–RN9318b (`scenarios/removal-missing-path.md`).

Policy: a user met "Couldn't finish removing it. It is back on the Rail; try again." on roundup `e9f8095e010c`, after RM9142 and RN9318 had merged, and the report holds no step or cause. A failure Retry cannot clear is a defect in the removal, not in the user's try; the row returning with the same headline for a cause that repeats is the failure this file orders repaired.

**RC9601a a removal that fails twice for one cause is repaired, not retried.** The build run first reads the cause on the owner's Mac (`rupd.log`, the line `daemon: removal <operation> of <id> failed at <step> after its reply`) or, when it is not at hand, reproduces the failure on a real Daemon with a real git repository over the states a finished Agent leaves (a folder git holds a lock on, a branch checked out in another Worktree, a saved-work ref that already exists, a folder with untracked ignored files). It repairs the cause in the same PR. Given an Agent in that state, when it is removed and Retry is chosen, then the stop, save and delete finish, `rail.tree` does not list it, and no failure event is sent. When the state cannot be reached in a fixture, the PR says which and RC9601b alone lands. Test: `rc9601a_a_removal_that_failed_once_succeeds_on_retry` in `crates/rupd/tests` (real git, real Daemon, fake Agent program).

**RC9601b a repeated failure carries its cause into the report.** Given RF8741c's Retry that fails again, when the Daemon sends the failure event, then each cause holds the step and the error's message as RM9142a says, and the Daemon's log holds one line per failed Agent with the operation, the step and the message, so a report that names only the headline can still be traced. Test: `rc9601b_a_second_failure_sends_its_step_and_cause_again` in `crates/rupd/tests` (a fake that fails the delete twice: two events, each with step `delete` and the message).

Checks retained on main:

| Check | Existing holder on main | Required observation |
| --- | --- | --- |
| 1 | `scenarios/removal-failure-cause.md`, **RM9142a**, **RM9142b** | The event names step and cause; a clean landed Agent removes without one. |
| 2 | `scenarios/removal-missing-path.md`, **RN9318a**, **RN9318b** | A missing path is never a failure; another cause still names itself. |
| 3 | `scenarios/removal-failure.md`, **RF8741c** | Retry removes only the failed Agent again. |
