# The stores answer a revision (OC8734)

Module: `crates/agents` (`src/rail.rs`), `crates/todos`, `crates/pads`, `crates/messages`, `crates/herdr` and their callers in `crates/rupd` (`src/digest.rs`, `src/workstream_state.rs`, `src/machines.rs`). Ids: OC8734a–OC8734d. Work order: [#8734](https://github.com/roundup-app/roundup/issues/8734) (prerequisite of #8711's OC8711a–c, `scenarios/daemon-owed-cost-class.md`). Terms: Rail, Todo, Pad, Message, Machine, Daemon (`GLOSSARY.md`). Principles: P10 (one idle batch). Rule 7 holds.

The class is SP8684's: a periodic pass costs, per tick, what changed. The digest, Workstream state and Machine passes re-read their whole store every 30 or 60 s because no store says whether it changed since the last read, and an event counter cannot stand in: a stall bound, a delivery failure or a Machine added elsewhere sends no event, and DCL4's repair pass (`scenarios/door-closed-loop.md`) exists to find a change whose event was missed. A store's revision is a counter held with the store that moves on every write, whoever makes it. The implementation adds its names to `GLOSSARY.md` (Contract recipe). The Rail lives in `crates/agents`, not a `crates/rail`. Fixtures are generated at 100x the owner's store, never committed.

**OC8734a each store answers a revision that moves on every write.** Given the Rail, the Todos, the Pads, the Messages and herdr-core's Machine list, when any record in one is added, changed or removed, by an event path or by a write that sends no event, then that store's revision differs from the one read before, and a read, or a write that changes nothing, leaves it as it was; a revision read after a restart differs from none a pass held before it, or the pass reads once more. Tests: `oc8734a_a_write_moves_the_revision_and_a_read_does_not` in each of `crates/agents`, `crates/todos`, `crates/pads`, `crates/messages` and `crates/herdr`.

**OC8734b a pass whose inputs are unchanged reads no record.** Given a store 100x the owner's size, and the digest pass (`digest.rs`), the Workstream state pass (`workstream_state.rs`) or the Machine pass (`machines.rs`) whose store revisions and in-memory inputs (stalled, undelivered, compactions) equal those of its last pass, when it runs, then it reads no record and allocates under 1 MB, measured with the pattern of `crates/terminal/tests/idle_allocations.rs`. Tests: `oc8734b_an_unchanged_digest_pass_reads_nothing`, `oc8734b_an_unchanged_workstream_state_pass_reads_nothing`, `oc8734b_an_unchanged_machine_pass_reads_nothing` (`crates/rupd/tests`).

**OC8734c a changed input is read.** Given the passes of OC8734b, when one store's revision or one in-memory input differs from the last pass, then the pass reads again and a changed record is the only one read; a change that sent no event (a stall bound, a delivery failure, a Machine added elsewhere) is found at that pass. Tests: `oc8734c_a_changed_record_is_the_only_one_read`, `oc8734c_a_change_without_an_event_is_found` (`crates/rupd/tests`).

**OC8734d the repair pass still finds a missed change.** Given DCL4's fixture, when its bus notification is suppressed and the Daemon is killed, then the repair pass reads the changed store by its revision and finds the change as DCL4 states. Test: the DCL4 test on `main`, unchanged and passing.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p agents -p todos -p pads -p messages -p herdr -p rupd -E 'test(oc8734)'` | exit 0, OC8734a–c selected | command, exit code, failed test or missing selection |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
