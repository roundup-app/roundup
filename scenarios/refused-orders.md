# A refused order is retried or reported, never silent (R8883)

Module: `crates/agents` (`steer.rs` delivery, retry), `crates/rupd` (restart, facts), `crates/messages` (digest). Ids: R8883a–R8883c. Work order: #8883. Narrows U7946a–U7946c and U7951a–U7951b; adds no RPC. A new Instruction delivery cause and one new retry bound constant, `ORDER_RETRIES`, are code terms to add to `GLOSSARY.md` in the implementation PR (policy).

## Checks on main

1. `crates/agents/src/steer.rs`, `steer_first_prompt` and the write in `Shared::steer`: a Terminal write failing with any code but `UNKNOWN_OUTCOME` sets the delivery `Refused` and nothing writes it again.
2. `scenarios/agent-lifecycle.md`, **U7946b a stuck delivery shows to the parent**, and `crates/messages/src/digest.rs`: the digest line `order not delivered: <cause>` and the single parent Message hold for a bound that passed.
3. `scenarios/agent-lifecycle.md`, **U7946c a late prompt is never a second copy** and U3078: `uncertain` never authorizes replay.
4. `crates/rupd/tests/support/child_run.rs`: the fake `claude` and `crates/rupd/tests/u7951a_*` hold the restart fixture.

**R8883a a refused spawn order is written again until the session takes it.** Given `agent.spawn` with an `order` whose first Terminal write fails with a code other than `UNKNOWN_OUTCOME` (the write is known not to have reached the session), when the Daemon retries, then the delivery stays `prepared`, never `refused`, and is written again up to `ORDER_RETRIES` times with a pause between tries, and the first write that takes makes it `submitted`. Retries continue across a Daemon restart: a delivery still retrying when the Daemon restarts is picked up again at reopen, from the count its record keeps, never from zero. The session holds the order once: a write that failed with `UNKNOWN_OUTCOME`, and a delivery already `uncertain` or `submitted`, is never written again (U3078, U7946c). Test: `r8883a_a_refused_first_write_is_retried_and_lands_once` in `crates/agents/tests/scenarios/`, with a fake inbox writer that fails twice: the third write takes, the inbox holds the order once and the delivery is `submitted`.

**R8883b an order still refused after its retries reaches the parent and the Rail.** Given R8883a's spawn whose every write fails, when `ORDER_RETRIES` tries are spent, then the delivery is `refused` with the last cause, readable on `agent.instructions`; the parent's `agent.digest` for the child shows `order not delivered: <cause>`, never a plain `idle`; the parent receives one Message naming the child by Rail name, once per delivery across restarts (U7946b); and the child's `RailNode` carries the same fact so its Rail row shows it. The row reads from the node, not from the Message. Tests: `r8883b_an_order_refused_after_its_retries_shows_in_the_parents_digest` in `crates/agents/tests/scenarios/` (every write fails; the delivery is `refused` with its cause and the undelivered map the digest reads names it), and `r8883b_the_rail_row_shows_an_undelivered_order` in `apps/desktop/src/rail/` (the production Rail finds the fact on the node's row; no geometry or exact copy asserted). The design critic judges the row's wording and placement.

**R8883c every queued instruction is retried or reported.** Given a Steer or a Message written as a prompt (`agent.prompt`, a delivered Message) whose Terminal write is refused, when the write fails with a code other than `UNKNOWN_OUTCOME`, then it follows R8883a and R8883b: a retry while tries remain, the same single copy rule, and after the last try a `refused` delivery its sender reads (the digest line, `agent.instructions`, the Rail row). A write refused because the Agent is busy, gone or not accepting (`PromptError::Busy`, `NotFound`, `NotAccepted` before any write) keeps its immediate error to the caller and is not retried. Tests: the two above, which drive the same retry path as a Steer.

## Not

- No order is written twice into a session that already took it (R8883a).
- No refused delivery is left that no reader sees (R8883b, R8883c).
