# The Door clears finished work when its Workstream settles

Module: `crates/rupd` (the Door's tool call, one Daemon check), `crates/agents` (`src/removal.rs`), `crates/todos`, `crates/pads`. Terms: Door, Workstream, Todo, Pad, Deliverable, Job, Settled note (`GLOSSARY.md`). Specification for #8673, the owner's pick of 2026-12-05. Refs DCL6 (`scenarios/door-closed-loop.md`), DTC6 (`scenarios/door-turn-cost.md`), IA8643 (`scenarios/instant-actions.md`) and #8672 (an Agent's change counts as landed once the Base's remote holds it; this order is blocked by it). Policy: no new Message kind; laws M1 to M10 (`scenarios/proofs.md`) are not touched. The tool call is a new Door tool, so the implementation follows the Contract recipe (`GLOSSARY.md` gets its names).

Root-level items with no Door are out of scope. Items on the Rail and shelf are the Workstream's children, nested Agents included.

**SCL8673a the Door clears finished items in its settlement turn, one call.** Given a Workstream that settles (DCL6) and a Door that, in the one settlement turn, makes one `clear_finished` tool call naming the Workstream's children, then the Daemon checks each named item against the rule below, removes each that meets it as a restorable removal and refuses each that does not, and the call's result names every cleared item and every refusal with its reason (`unlanded`, `asking`, `open_todo`, `blocker_of_open_todo`, `linked_by_open_todo`, `shown_message`, `deliverable`, `not_finished`). A child outside the Door's Workstream is refused as `not_in_workstream`. The call adds no Door turn; the Daemon trusts no reading of text by the Door.

| Item | Cleared when | Kept when |
|---|---|---|
| Agent | idle or done, every change has landed (#8672), and it holds no open question, permission prompt or unreported Job | anything has not landed, or a question waits |
| Todo | done | open, or an open Todo lists it as a blocker |
| Pad | no open Todo links to it, no shown Message since the settlement links to it, and it is not a published Deliverable's revision | any of those holds |

**SCL8673b a clear is restorable for a user removal's span.** Given items the Door cleared, then each is restorable through the Rail's or shelf's existing restore path (`rail.restore`, `todo.restore`, `pad.restore`) for the span a user removal of that kind gets, with its original place and relationships, and after the span it is gone as a user removal is. The restorable removal is available to the Door only through this call and only for items that meet SCL8673a's rule; the permanent removal of helpers stays as it is, and no other Agent tool gains it. Policy: P5.

**SCL8673c the settlement summary names what was cleared.** Given a clear, then the Door's settlement summary states a count per kind (Agents, Todos, Pads) and carries the restore link; a kind with count 0 is omitted and a clear that cleared nothing states none (policy, observed by review of the tool result's shape). 

**SCL8673d observer: one settlement turn clears exactly the finished items.** Given a real Daemon, a fake Door and fake `claude`, and a Workstream with 3 Agents whose work has landed, 1 Agent whose work is not on main, 1 Agent with an open question, 4 done Todos, 1 open Todo linked to a Pad and 1 Pad nothing links to, when the Workstream settles and the fake Door makes the one `clear_finished` call in its settlement turn, then only the unlanded Agent, the asking Agent, the open Todo and its Pad remain; `rail.restore`, `todo.restore` and `pad.restore` bring each cleared item back; the Door's transcript counts one turn for the settlement. Tests in `crates/rupd/tests/`, no sleep, fake clock: `scl8673d_one_settlement_turn_clears_the_finished_items_and_keeps_the_rest`, `scl8673d_restore_brings_every_cleared_item_back`, `scl8673a_each_refusal_names_its_reason` (an open Todo that lists a done Todo as a blocker, a Pad a shown Message links to, a published Deliverable's revision, a permission prompt, an unreported Job).

## Regression checks on main

1. `scenarios/door-closed-loop.md`, **DCL6**, and `crates/rupd/tests`, `dcl6_quiescence_with_idle_consult_costs_one_door_turn`: the settlement turn count stays one.
2. `scenarios/instant-actions.md`, **IA8643d**: a user's removal hides its row at once and is unchanged.
