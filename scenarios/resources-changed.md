# The Daemon pushes when an Agent's numbers change (RE9023)

Module: `crates/contracts` (`src/event.rs`, `src/export.rs`), `crates/rupd` (`src/resources.rs`), `apps/desktop/src` (`resources/ResourceStrip.tsx`, `movedBy`). Id: RE9023. Work order: [#9023](https://github.com/roundup-app/roundup/issues/9023) (extends RE8934d in `scenarios/row-patch.md`, heading `RE8934d an idle App registers no timer`). Terms: Agent, Daemon, Event (`GLOSSARY.md`). Rule 7 holds. The implementing PR is a Contract change by the Contract recipe: every caller changes in the same PR and `contracts/generated/` is regenerated.

`ResourceStrip` reads `project.resources` on mount and on an Event that moved its Agent's numbers, never on a poll. Status, tool-call and Worktree Events carry none of the numbers, so a selected working Agent that builds for a long time with none of them keeps its first sample.

**RE9023 the Daemon says the numbers changed.** Given a selected working Agent whose memory, CPU or disk moved with no status, tool-call or Worktree Event, when the Daemon's own sampling sees the numbers differ from those it last reported for that Agent, then it pushes one `agent.resourcesChanged` Event carrying the Agent's id (`agent::NodeId`, as `agent.made` does), and pushes none when they did not differ; the push carries no numbers, so the strip reads `project.resources` once on it. Given that Event for the selected Agent while it works, then `ResourceStrip` calls `project.resources` once and shows the new numbers; given it for another Agent, or for the selected Agent while it does not work, then it calls `project.resources` zero times; and the App registers no `setInterval` or `setTimeout` for it (RE8934d holds). The name `agent.resourcesChanged` is added to `GLOSSARY.md` and to the `movedBy` set. Tests: `re9023_the_daemon_pushes_only_on_a_change` (`crates/rupd/src/resources.rs`, fake sampler, no clock or process), `re9023_resource_strip_reads_on_the_resources_event` (`apps/desktop/src/resources`, fake Daemon call log).

**RE9023a the Daemon's own check walks no Worktree.** Given a running Agent whose Worktree was last walked over 30 s ago, when the Daemon's own 5 s check samples, then it starts no walk and compares disk as last walked (or none); when `project.resources` is called, even within a second of that check's sample, then it starts that walk. Test: `re9023a_the_5_s_check_walks_no_worktree_and_project_resources_walks_once` (`crates/rupd/src/resources.rs`, counting walk, no process).

**RE9131 the strip reads one Agent's numbers and walks one Worktree.** Given three running Agents A, B and C whose Worktrees were each last walked over 30 s ago, when `project.resources` is called with A's id (`agent::NodeId`), then it returns A's memory, CPU and disk, starts one walk of A's Worktree and none of B's or C's, and a second call for A within 30 s starts no walk; the reply carries no `total`, and the Daemon's 5 s push still samples memory and CPU of all three and starts no walk (RE9023a holds). `ResourceStrip` passes its Agent's id and no App code reads `Resources.total`. The implementing PR is a Contract change: every caller changes in the same PR and `contracts/generated/` is regenerated. Work order: [#9131](https://github.com/roundup-app/roundup/issues/9131). Test: `re9131_project_resources_walks_only_the_asked_agent` (`crates/rupd/src/resources.rs`, counting walk, three running Agents, no process).

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p rupd -E 'test(re9023) or test(re9131)'` | exit 0, RE9023 and RE9131 selected | command, exit code, failed test |
| `pnpm --filter desktop exec vitest run -t re9023` | exit 0, RE9023 selected | command, exit code, failed test or missing selection |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
