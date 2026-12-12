# Share a Workstream

Module: `PRINCIPLES.md`, `GLOSSARY.md`

Scope: the Principles and terms that sharing a Workstream with Guests over Tailcat rests on. Source: #9671. The code follows in later PRs, each citing these ids.

**SH1 principles carry sharing.** Given `PRINCIPLES.md` on `main`, when P3, P6, P9, P15 and P16 are read, then each states its sharing clause (the knock sheet and its attested-click Gate; an item moved out of a shared Workstream leaves every guest's reach; a guest's call never reaches Agents; Tailcat as the one layer beyond ssh; a guest's Agent as a chip row, senders named by GitHub login) and every other Principle is unchanged (policy; observer: the diff of #9671's PR).

**SH2 terms are named.** Given `GLOSSARY.md` on `main`, when Share, Share link, Knock, Knock words and Guest are looked up, then each has a row with its code names and its Avoid words invite, collaborator, member or tunnel, and the Tailcat connection reuses Bridge (policy; observer: `loop/rules.sh vocab`).

**SH3 a Guest Actor round-trips every Pad, Todo and Message record.** Given an Actor of kind `guest` whose `id` is a GitHub login and whose `parent` names the Guest's own Agent, when a Pad, a Todo, a Comment and a Message carry it as creator, owner, author or sender and each is written to JSON and read back, and when Provenance stores it, then every record and the Actor read back equal, and the kind is `"guest"` on the wire (tests: `sh3_guest_actor_round_trips_in_every_record` in `crates/contracts/tests/sh3_guest_actor.rs`, `sh3_provenance_keeps_a_guest` in `crates/provenance/src/tests.rs`; source: #9672).

**SH4 a stale Todo write is CONFLICT.** Given a Todo at Revision `n`, which counts its Changes from 1 at creation, when `todo.update`, `todo.complete` or `todo.reopen` carries `expectedRevision` other than `n`, then the call is CONFLICT naming the current Revision and the Todo is unchanged; when it carries `n` or omits the field, the call writes as before and the Revision rises by one (test: `sh4_a_stale_todo_write_is_conflict` in `crates/todos/src/tests/revision.rs`; source: #9672).

**SH13 a peer key reaches rupd.** Given `rup share-pipe` run by `tailcat serve exec` with `$TAILCAT_PEER_KEY` set and a Daemon socket at `$RUPD_SOCKET`, when the peer sends bytes and the Daemon answers, then the Daemon's first received frame names that peer key, the bytes the peer sent follow it unchanged, the Daemon's bytes reach the peer unchanged, a close on either side ends the other, and `share-pipe` opens one connection and keeps no state; and given `$TAILCAT_PEER_KEY` unset or empty, when `rup share-pipe` runs, then it exits non-zero naming `TAILCAT_PEER_KEY` and opens no connection to the socket (tests: `sh13_a_peer_key_reaches_rupd` and `sh13_no_peer_key_opens_nothing` in `crates/rup/tests/sh13_share_pipe.rs`; source: #9675).
