# Terminal echo through herdr under a flood

Module: `crates/herdr`, `crates/rupd` (`output.rs`) and `crates/terminal`. Ids: TE9163a–TE9163c. Work order: [#9163](https://github.com/roundup-app/roundup/issues/9163), which blocks [#9112](https://github.com/roundup-app/roundup/issues/9112) and [#9038](https://github.com/roundup-app/roundup/issues/9038). Terms: Terminal, Daemon (`GLOSSARY.md`).

With one Terminal printing a 100 MB flood, a keystroke echoed by another Terminal waits up to 16.6 ms at p95 and 83–90 ms at max (Mac, load 8 or less, release build of `d031f85b38`, which holds the per-Terminal queues of TE9112b), against 0.07 ms for a plain PTY. The Daemon's own hops (TE9112a) take microseconds, so the wait sits in herdr's hop. Idle, the Daemon's p95 is 0.5–0.9 ms over a plain PTY and holds the bar. Neither cause nor fix changes a contract, an App seam command or a Token.

## Checks on main

1. herdr's connection, credit and reads: `crates/herdr/src/conn.rs`, `Conn::over`.
2. Per-Terminal output queues and their order of delivery: `crates/rupd/src/output.rs`, `forward`, `PENDING_FRAMES`; TE9112b in `scenarios/terminal-echo-latency.md`.
3. The idle echo bar: TE9112c in `scenarios/terminal-echo-latency.md`.

## Acceptance

**TE9163a herdr's hop is timed on a real PTY under a flood.** Given a real PTY Terminal echoing each keystroke while a second Terminal prints a flood through the same herdr, when each echo is timed at herdr's stages (the write into herdr, the PTY's read-back, herdr's frame to the Daemon), then the run prints each stage's median and p95, names the stage holding the largest share of the echo's wait, and the Issue records that stage. Policy (a process-starting probe, rule 10; the Mac's `probe.py 200` beside a flood is its observer): the measurement is an observation, so no unit test asserts a duration.

**TE9163b the largest stage of herdr's hop no longer waits behind the flood.** Given the stage TE9163a names, when the flood's frames are queued in herdr ahead of an echo's frame, then the echo's frame is delivered before more than one flood frame is delivered after its arrival, as TE9112b requires of the Daemon's queue. Test: `te9163b_echo_overtakes_flood_in_herdr`, in `crates/herdr/src/tests.rs`, over an in-memory transport (`Conn::over`), counting flood frames delivered between the echo's arrival and its delivery.

**TE9163c the Mac echo bar holds under a flood.** Policy (the user's Mac, once). Per TE9112c, `probe.py 200` runs 3 rounds at 1-minute load 8 or less with 10 Agents working and one Terminal printing 100 MB: head's daemon p95 is at most 2 ms above the plain PTY's p95 in every round, flood rounds included, and max stays under 16 ms. The bar stays 2 ms; the run never moves it. The PR body holds each round's p50, p95, max and load average, and the PR asks for the observation with `flag:needs-mac`.
