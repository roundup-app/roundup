# Terminal typing echo through the Daemon

Module: `crates/herdr`, `crates/rupd` (`output.rs`) and `crates/rpc` (`client.rs`). Ids: TE9112a–TE9112c. Work order: [#9112](https://github.com/roundup-app/roundup/issues/9112); the Observer of TF8931d in `scenarios/terminal-binary-output.md` waits on it. Terms: Terminal, Daemon (`GLOSSARY.md`).

A keystroke echoed by a Terminal reaches the App through herdr, the Daemon and the shell. Measured on the Mac with 10 working Agents, the Daemon path's p50 is about 1.5 ms against 0.1 ms for a plain PTY, its p95 is 2.4 to 3.4 ms above the plain PTY's, and one echo in a Terminal beside a starting flood waits about 80 ms. The echo's p95 is at most 2 ms above a plain PTY's in every round, with a flood running in another Terminal included.

## Checks on main

1. Output forwarding and its 64-frame queue: `crates/rupd/src/output.rs`, `forward`, `PENDING_FRAMES`.
2. Flood does not starve another Terminal, by order of delivery: `scenarios/terminal-binary-output.md`, TF8931d.
3. Client intake of output frames: `crates/rpc/src/client.rs`, `read_loop`.
4. Credit and reads in herdr: `crates/herdr/src/conn.rs`, `Conn::over`.

## Acceptance

**TE9112a each hop's share of the echo is measured.** Given a keystroke echoed by a Terminal on an in-memory transport through herdr, the Daemon and the client, when the echo is timed at each hop's entry and exit, then the test names the hop that holds the largest share of the Daemon path's added delay, and each hop's median is printed. Test: `te9112a_echo_delay_is_attributed_to_a_hop`, in `crates/rupd/src/output.rs`'s tests, which asserts every hop reports a median and the shares sum to the end-to-end median, not a duration. The Mac observer reads the same split on a real PTY.

**TE9112b a starting flood does not hold another Terminal's echo.** Given a Terminal whose output flood starts while a second Terminal echoes keystrokes on the same Daemon, when the flood's first burst fills the queue, then the echo's wait is bounded by one frame's write and not by the flood's queued frames: with the queue at `PENDING_FRAMES` frames of the flood ahead of it, the echo is written before more than one flood frame is written after its arrival. Test: `te9112b_echo_overtakes_queued_flood_frames`, in `crates/rupd/src/output.rs`'s tests, over an in-memory transport, counting flood frames written between the echo's arrival and its write.

**TE9112c the Mac echo bar holds, or the bar moves by the user's decision.** Policy (the user's Mac, once). Per the Observer of TF8931d, `~/.claude/scripts/echo-probe/probe.py 200` runs 3 rounds with 10 Agents working: head's daemon p95 is at most 2 ms above the plain PTY's p95 in every round, flood rounds included. If TE9112a shows the hop cannot go below that floor, the run asks the user whether to change the bar in TF8931d to the measured floor; it never changes the bar itself. The PR body holds each round's p50, p95, max and load average, and the PR asks for the observation with `flag:needs-mac`.
