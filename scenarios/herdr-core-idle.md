# The herdr-core holder sends only on a change (HC9129)

Module: `crates/herdr` and `crates/terminal` (what the Daemon sends the holder and how it reads it back) and `scenarios/` only for this specification. Ids: HC9129a–HC9129b. Work order: [#9129](https://github.com/saadshahd/roundup/issues/9129) (blocks [#8927](https://github.com/saadshahd/roundup/issues/8927); its bar holds once [#8908](https://github.com/saadshahd/roundup/issues/8908) merges too). Terms: Daemon, Agent, Terminal (`GLOSSARY.md`). Principles: P10 (idle cost).

With 10 idle Agents the Daemon, its herdr-core holder and their children used 0.19% of one core over 1806 s; the holder took 0.107% and the Daemon 0.053% over 300 s. A 20 s `sample` of the holder showed one thread awake, in `sendto`, on 2.5% of samples. The holder is the installed Herdr Core.app, stripped, so what it sends and why is found first, from a symbolled build or its source, and the cause on the Daemon's side of the socket (a request, a subscription or a poll) or in the holder is then removed. No public RPC or contract changes. The test names below are implementation acceptance, not claims that tests exist.

## Checks on main

1. `crates/herdr/src/conn.rs` and `crates/herdr/src/stream.rs`: the Daemon's side of the holder socket; no timer there sends a frame while nothing changes.
2. `scenarios/file-event-stream.md`, FE8927f: the 0.1% idle bar this work lets hold.
3. `scenarios/daemon-child-processes.md`, CS8908: the two 5 s `ps` spawns, which are not built here.
4. `scenarios/terminal.md` and `scenarios/terminal-stream.md`: every existing Terminal test keeps passing.

**HC9129a The holder's idle sends are named and removed.** Given 10 idle Terminals, when the holder runs for 300 s with no input, no output and no Daemon request, then the frames it sends over each socket are listed by kind and count on #9129, and each kind that repeats without a change is removed or sent only on a change. Test: `hc9129a_idle_holder_sends_nothing_without_a_change`, in `crates/herdr`, on a fake holder socket: 10 idle Terminals over a paused clock advanced 300 s produce 0 frames either way (policy: the holder's own sends are read from a symbolled herdr-core build or its source and recorded on #9129; where the cause is in the installed Herdr Core.app and not in a Daemon request, the fix is the Daemon's request or subscription that makes it send, or the finding goes to #9129 as an upstream change).

**HC9129b Idle CPU of the Daemon is under 0.1% of a core, and all processes together stay under 1%.** Given 10 idle stub Agents and #8908 merged, when `ps` CPU time is read at the start and 30 min later, then the Daemon and the children it starts stay under 0.1% of one core, the herdr-core holder and launcher are measured and recorded beside it with no bar of their own, and all of them together stay under 1% of one core (decided by the owner on 2026-12-09, #9260). Policy: measured on the user's Mac and recorded on #9129 and #8927, since no Linux observer sees the holder; the figure counts process CPU-time deltas over elapsed time, never `ps` %CPU or `rup busy` alone.

## Not

Changing what a Terminal shows or does; the two 5 s `ps` spawns (#8908); the Resource push's `dir_size` walk of large Worktrees.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `cargo nextest run -p herdr -E 'test(hc9129)'` | exit 0, elapsed < 300 s, HC9129a's test selected | command, exit code, failed test or missing selection |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `python3 loop/orders.py check <issue-body-file>` | exit 0 before editing the Issue | command, exit code, invalid field |
