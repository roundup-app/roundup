# A removal that fails after its reply names its cause (RM9142a–RM9142b)

Module: `crates/rupd` (`src/removal/deferred.rs`), `crates/contracts` (RF8741a's event), `crates/agents` (`src/removal.rs`) and `apps/desktop/src/rail/menu/`. Ids: RM9142a, RM9142b. Work order: [#9142](https://github.com/roundup-app/roundup/issues/9142). Terms: Agent, Worktree (`GLOSSARY.md`). Extends RF8741a (`scenarios/removal-failure.md`) under AF8717g (`scenarios/agent-folders.md`) and U7693b (`scenarios/ui-worktree-changes.md`'s details line).

Policy: a user met "Couldn't finish removing it. It is back on the Rail; try again." and every Retry failed the same way. RF8741a's one fixed line leaves the cause only in Daemon stderr, so neither the user nor a later run can tell which step failed (stop, save or delete) or why. The line stays the headline (AF8717g); the cause moves into a details line the user opens, as U7693b does for a remote failure.

**RM9142a the failure event carries each failed step and its cause.** Given an Agent whose removal was answered and whose stop, save or delete then fails, when the Daemon sends the failure event, then the event names, for each failed Agent id, the step that failed (`stop`, `save` or `delete`) and the error's message; the headline text is unchanged. The App shows that cause only in a details line the user opens beside the returned row, never in the headline. The failure event is a contract change by the Contract recipe: its new field joins `GLOSSARY.md`. Tests: `rm9142a_the_failure_event_names_the_failed_step_and_cause` in `crates/rupd/tests` (a fake that fails the delete and one that fails the stop) and `rm9142a_the_returned_row_opens_its_cause` in `apps/desktop/src/rail/menu/` (the headline holds no cause text; the details line holds it once).

**RM9142b a removal whose Worktree is clean and landed does not fail.** Given an Agent with a finished program and a clean, landed Worktree, when it is removed, then the stop, save and delete finish, `rail.tree` no longer lists it, and no failure event is sent. The build run for this order first reproduces the reported failure on a real Daemon with a real git repository, reads the cause RM9142a now reports, and repairs it in the same PR; when the failure needs a state the fixture cannot reach, the PR says which and keeps RM9142a. Test: `rm9142b_a_clean_landed_agent_removes_without_a_failure` in `crates/rupd/tests` (real git, real Daemon, fake Agent program).

Checks retained on main:

| Check | Existing holder on main | Required observation |
| --- | --- | --- |
| 1 | `scenarios/removal-failure.md`, **RF8741a**, **RF8741b**, **RF8741c** | The failed Agent returns alone with one headline and Retry. |
| 2 | `scenarios/agent-folders.md`, **AF8717b**, **AF8717g** | A failed save deletes nothing; the headline names no folder, git or branch word. |
