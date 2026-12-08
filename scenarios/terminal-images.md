# UI: the Terminal draws no pictures (U5984a)

Module: `apps/desktop` (the webview) and `crates/terminal`. Ids: U5984a, U6144b, U6146, U7029, U7029b, U7029c. Retired: U5984, U5985, U6144, U6144a, U6144c, U6145. Terms: Agent, Terminal, Door, Bubble, Pad (`GLOSSARY.md`). Acceptance only.

**U5984a the Terminal draws no pictures, so Claude Code shows its file-name box.** Source: the owner's decision of 2026-11-28: a session with many pictures (the moo `hold` plugin's `[ view … ]` rows) made the App slow and hangy, "I think you too need to cleanup that deadweight"; asked what should go, they chose "Remove all". Claude Code draws a picture only when the Terminal answers its Kitty graphics query (`a=q`) or XTVERSION names iTerm2 3.5; with neither, it shows the file name in a box. Given an Agent Terminal, then:

- *No answer.* Claude Code's probe batch (`CSI ? 2026 $ p`, a Kitty query `ESC _G i=31,s=1,v=1,a=q,t=d,f=24;AAAA ESC \\`, `CSI 16 t`, `CSI ? 1016 $ p`, DA1) gets from the Daemon only the zero pixel reply (U7029) and DA1's reply, in the order written, and nothing for the Kitty query; the App's emulator replies to it with nothing either. Tests: `u5984a_a_kitty_query_gets_no_reply` (`crates/terminal/tests/scenarios/scheme.rs`, the Daemon) and `u6146_kitty_graphics_reply_matches_the_emulator` (`apps/desktop/src/terminal/`, the emulator).
- *No spoofing.* XTVERSION names roundup, never iTerm2, and no Terminal sets `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` (U6144b). Test: `x17_an_xtversion_query_is_answered_as_roundup_before_da1` (`crates/terminal/tests/scenarios/scheme.rs`).
- *No picture code.* The emulator loads no image addon, so no SIXEL, iTerm2 or Kitty picture is stored, drawn or redrawn when a Terminal reopens. Policy, judged by the review run against the diff.
- *No remote image.* No remote image URL from generated text loads anywhere, and a path outside the Project and the Agent's own temporary files is never read for display; `apps/desktop/src/plain/renderMarkdown.ts` keeps drawing the alt text. Test: `u5984a_a_remote_or_foreign_path_is_not_loaded` (`apps/desktop/src/terminal/u5984a_no_pictures.test.ts`).

Observer: Vitest and `cargo nextest`, in `just check`. No Mac observation: the result is an absent reply, which the byte tests prove.

**U5984 retired by U5984a.** The Terminal answered Kitty graphics and stored and redrew the image. Its *No spoofing* and *No remote image* clauses live on in U5984a.

**U5985 retired by U5984a.** Every surface showing an Agent's output drew a local image. Its remote and foreign path clause lives on in U5984a.

**U6144 retired by U5984a.** The Terminal drew a Unicode-placeholder picture as pixels.

**U6144a retired by U5984a.** The Daemon ordered its Kitty `OK` before DA1's reply; it sends no `OK`, and U7029 keeps the order of the replies it still sends.

**U6145 retired by U5984a.** A Kitty query for a medium the Terminal does not read got no `OK`; no query gets one.

**U6146 every reply to a terminal query claims only what the emulator draws or does.** Given an Agent Terminal, when a program sends each query below, then the reply, or its absence, matches what the emulator handles; the implementation's PR lists each query, its reply and the test:

- XTVERSION names roundup.
- DA1 lists only features the emulator has.
- The Kitty graphics query gets no reply (U5984a).
- The Kitty keyboard query (`CSI ? u`) is answered only if the emulator reports and obeys the flags.
- DECRPM for modes 2026 and 1016 reports each mode as the emulator supports it: set, reset, or not recognized.
- OSC 11 reports the Terminal's background.
- `CSI 16 t` reports a cell size only if the emulator knows its cell size.
- OSC 7501 is answered only if the App handles it.

A reply that claims a feature the emulator lacks is changed or removed in the same PR. Tests: `u6146_<query>_reply_matches_the_emulator`, one per query, in `apps/desktop/src/terminal/` or `crates/terminal` where the Daemon answers. Observer: Vitest and `cargo nextest`, in `just check`.

**U6144b a Daemon Terminal's environment claims only this emulator.** Given a Daemon Terminal started from a launcher whose `TERM` is `xterm-ghostty` and whose `TERM_PROGRAM` is set, or whose caller passes them, then the program sees `TERM=xterm-256color` and none of `TERM_PROGRAM`, `TERM_PROGRAM_VERSION`, `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` or another terminal's variables. Test: `u6144b_a_terminal_claims_only_this_emulator` (same file).

**U6144c retired 2026-11-06.** The owner (2026-11-06): Claude Code's image rendering breaks its whole screen in roundup, so the forced flag goes. The forced flag drew Kitty U=1 placeholders that `@xterm/addon-image` cannot draw (xtermjs/xterm.js#6198, open); Claude Code now falls back to text.

**U7029 no pixel size reaches a program the App's emulator did not give.** Source: the owner's report in #7029: clicks in a Claude Code pane land rows away from the pointer once the user zooms text. herdr-core answered `CSI 16 t` with `CSI 6;20;10 t` and `CSI 14 t` with rows × 20 by cols × 10 whatever the App's text size; Claude Code 2.1.316 then reports mouse positions in pixels (`DECSET 1016`) and divides by 20, while the App's xterm sends its own pixels. This tightens U6146's `CSI 16 t` row. Given a Daemon Terminal whose program writes `CSI 14 t`, `CSI 16 t`, `CSI 18 t` and `CSI 19 t`, then:

- *No Daemon pixel size.* No non-zero pixel size reaches the program: the Daemon passes herdr-core `display.cell: [0,0]`, so its `CSI 4;…;… t` and `CSI 6;…;… t` replies are zero (`ESC[4;0;0t`, `ESC[6;0;0t`), which Claude Code reads as unknown, so a program stays on cell mouse reports and every click hits the cell under the pointer at every text zoom. The character-area replies (`CSI 8;rows;cols t`, from `18 t` and `19 t`) are the Daemon's own fact and are unchanged. Test: `u7029_the_daemon_sends_no_pixel_size_reply` (`crates/terminal/tests/scenarios/scheme.rs`), which writes the batch through a spawned Terminal and asserts the program reads only the zero replies; it fails on `main`.
- *Order and once.* `DECRQM 1016` and DA1 in the same batch still get one reply each, in the order written. Test: the same, and `u5984a_a_kitty_query_gets_no_reply`, whose expected bytes are the zero pixel reply, then DA1.
- *Audit.* Every other query the Daemon answers on its own (`DECRQM`, colours, cursor and device reports) is listed with the side that holds its fact; a reply the emulator that draws the Terminal should give is removed from the Daemon in the same PR. Policy: the table is in the implementing PR's body, one row per query; each removal has its own `u7029_` test in the file above.
- *App answer (optional).* If the App's emulator answers `CSI 14 t` and `CSI 16 t` from its measured cell size and again after a zoom, the Daemon still sends none (the first row holds) and the App's reply reaches the program once. Test: `u7029_the_emulator_answers_pixel_sizes_after_a_zoom` (`apps/desktop/src/terminal/`), only if this path is built.

Observer: `cargo nextest` in `just check`, against a spawned Terminal with no App. The real-`claude` observer: on the user's Mac, after a text zoom, a click low in a Claude Code pane selects the row under the pointer (L46).

**U7029b a pixel mouse report lands on the cell under the pointer.** Source: the owner (2026-12-08): "why can't i click the moo questions tend in roundup??" and "also selection position is broken not only clicks in claude code". A restarted herdr-core keeps each program but loses its viewer's display facts, so until the App attaches again it answers `CSI 16 t` with its own 10×20 cell. Claude Code asks again on each resize and focus, keeps a non-zero size for good (a later zero reply leaves it), then sets `DECSET 1016` and divides each report by 10 and 20, while the App's xterm sent its own pixels: clicks and drag selections landed on other cells. Given an Agent Terminal whose program set SGR mouse reports and `DECSET 1016`, when the user clicks a cell and drags to another, then every press, drag and release report divided by the core's 10×20 cell names the cell under the pointer, at any text size. Test: `u7029b_a_pixel_mouse_report_lands_on_the_cell_under_the_pointer` (`apps/desktop/src/terminal/u7029b_browser.test.ts`); it fails on `main`. Observer: Vitest in `just check`; on the user's Mac, a click on a moo tend card's option in a Claude Code pane picks it (L46).

**U7029c a restarted core gives no pixel size before the App attaches again.** Source: the owner (2026-12-08), measured with a program writing `CSI 16 t` every 2 s: attached with a zero cell it read `ESC[6;0;0t`; right after `herdr-core server restart`, and until a viewer attached again, it read `ESC[6;20;10t`. herdr-core 0.1.23 keeps a Terminal's `terminal.run` `display` facts only in memory, and a restarted server rebuilds the Terminal from its holder without them; the cause is in the core, not in `crates/herdr`. Claude Code asks again on every resize and focus-in and keeps any non-zero cell size for good, so one such reply switches it to `DECSET 1016` and breaks U7029's zero. Given a Daemon Terminal whose program writes `CSI 16 t` while the core restarts, then every reply the program reads is `ESC[6;0;0t`, both before and after the Daemon's reattach. Policy: the window before the reattach cannot close from roundup's side, since the program runs on between the restart and the reattach; the fix is upstream (herdr-core keeps `display` across a restart, or answers `CSI 14 t` and `CSI 16 t` with zero while no viewer has given a cell). Test: `u7029c_a_reattach_after_a_restart_gives_the_core_a_zero_cell` (`crates/terminal/tests/scenarios/scheme.rs`), which calls `restart_core` on the test-support core (`crates/terminal/tests/support/herdr_core.rs`, recording each `terminal.attach` `display`) and asserts the Daemon's reattach carries `display.cell == [0,0]`; it covers the reattach half only. Observer: `cargo nextest` in `just check`; on the user's Mac, after `herdr-core server restart`, a click on a Claude Code pane's tend card option picks it without restarting Claude Code (L46).
