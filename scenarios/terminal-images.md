# UI: the Terminal draws pictures from files (U5984b–U5984i)

Module: `apps/desktop` (the webview) and `crates/terminal`. Ids: U5984b, U5984c, U5984d, U5984e, U5984f, U5984g, U5984h, U5984i, U6144b, U6146, U7029, U7029b, U7029c. Retired: U5984a, U5984, U5985, U6144, U6144a, U6144c, U6145. Terms: Agent, Terminal, Door, Bubble, Pad (`GLOSSARY.md`). Acceptance only.

**U5984a retired by U5984b to U5984h (2026-12-09).** The Terminal drew no pictures and Claude Code showed its file-name box. The owner picked "File path": the Daemon cuts each Kitty picture into a file and the App draws it. Its *No remote image* clause stays in force: `u5984a_a_remote_or_foreign_path_is_not_loaded` (`apps/desktop/src/terminal/u5984a_no_pictures.test.ts`) keeps `renderMarkdown.ts` drawing the alt text. Its *No answer* clause goes: herdr-core answers the Kitty query (U6146). Its *No spoofing* clause becomes U5984h.

**U5984 retired by U5984a.** The Terminal answered Kitty graphics and stored and redrew the image. Its *No spoofing* and *No remote image* clauses live on in U5984a.

**U5985 retired by U5984a.** Every surface showing an Agent's output drew a local image. Its remote and foreign path clause lives on in U5984a.

**U6144 retired by U5984a.** The Terminal drew a Unicode-placeholder picture as pixels.

**U6144a retired by U5984a.** The Daemon ordered its Kitty `OK` before DA1's reply; it sends no `OK`, and U7029 keeps the order of the replies it still sends.

**U6145 retired by U5984a.** A Kitty query for a medium the Terminal does not read got no `OK`; no query gets one.

**U6146 every reply to a terminal query claims only what the emulator draws or does.** Given an Agent Terminal, when a program sends each query below, then the reply, or its absence, matches what the emulator handles; the implementation's PR lists each query, its reply and the test:

- XTVERSION is answered by herdr-core only, as Ghostty marked roundup (U5984h); the Daemon adds no second reply.
- DA1 lists only features the emulator has.
- The Kitty graphics query is answered by herdr-core only; the Daemon adds no second reply (U5984b).
- The Kitty keyboard query (`CSI ? u`) is answered only if the emulator reports and obeys the flags.
- DECRPM for modes 2026 and 1016 reports each mode as the emulator supports it: set, reset, or not recognized.
- OSC 11 reports the Terminal's background.
- `CSI 16 t` reports a cell size only if the emulator knows its cell size.
- OSC 7501 is answered only if the App handles it.

A reply that claims a feature the emulator lacks is changed or removed in the same PR. Tests: `u6146_<query>_reply_matches_the_emulator`, one per query, in `apps/desktop/src/terminal/` or `crates/terminal` where the Daemon answers. Observer: Vitest and `cargo nextest`, in `just check`.

**U6144b a Daemon Terminal's environment claims only this emulator.** Given a Daemon Terminal started from a launcher whose `TERM` is `xterm-ghostty` and whose `TERM_PROGRAM` is set, or whose caller passes them, then the program sees `TERM=xterm-256color`, `TERM_PROGRAM=ghostty` and the `TERM_PROGRAM_VERSION` of U5984h, and none of `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` or another terminal's variables. Test: `u6144b_a_terminal_claims_only_this_emulator` (same file).

**U6144c retired 2026-11-06.** The owner (2026-11-06): Claude Code's image rendering breaks its whole screen in roundup, so the forced flag goes. The forced flag drew Kitty U=1 placeholders that `@xterm/addon-image` cannot draw (xtermjs/xterm.js#6198, open); Claude Code now falls back to text.

**U7029 no pixel size reaches a program the App's emulator did not give.** Source: the owner's report in #7029: clicks in a Claude Code pane land rows away from the pointer once the user zooms text. herdr-core answered `CSI 16 t` with `CSI 6;20;10 t` and `CSI 14 t` with rows × 20 by cols × 10 whatever the App's text size; Claude Code 2.1.316 then reports mouse positions in pixels (`DECSET 1016`) and divides by 20, while the App's xterm sends its own pixels. This tightens U6146's `CSI 16 t` row. Given a Daemon Terminal whose program writes `CSI 14 t`, `CSI 16 t`, `CSI 18 t` and `CSI 19 t`, then:

- *No Daemon pixel size.* No non-zero pixel size reaches the program: the Daemon passes herdr-core `display.cell: [0,0]`, so its `CSI 4;…;… t` and `CSI 6;…;… t` replies are zero (`ESC[4;0;0t`, `ESC[6;0;0t`), which Claude Code reads as unknown, so a program stays on cell mouse reports and every click hits the cell under the pointer at every text zoom. The character-area replies (`CSI 8;rows;cols t`, from `18 t` and `19 t`) are the Daemon's own fact and are unchanged. Test: `u7029_the_daemon_sends_no_pixel_size_reply` (`crates/terminal/tests/scenarios/scheme.rs`), which writes the batch through a spawned Terminal and asserts the program reads only the zero replies; it fails on `main`.
- *Order and once.* `DECRQM 1016` and DA1 in the same batch still get one reply each, in the order written. Test: the same, and `u5984a_a_kitty_query_gets_no_reply`, whose expected bytes are the zero pixel reply, then DA1.
- *Audit.* Every other query the Daemon answers on its own (`DECRQM`, colours, cursor and device reports) is listed with the side that holds its fact; a reply the emulator that draws the Terminal should give is removed from the Daemon in the same PR. Policy: the table is in the implementing PR's body, one row per query; each removal has its own `u7029_` test in the file above.
- *App answer (optional).* If the App's emulator answers `CSI 14 t` and `CSI 16 t` from its measured cell size and again after a zoom, the Daemon still sends none (the first row holds) and the App's reply reaches the program once. Test: `u7029_the_emulator_answers_pixel_sizes_after_a_zoom` (`apps/desktop/src/terminal/`), only if this path is built.

Observer: `cargo nextest` in `just check`, against a spawned Terminal with no App. The real-`claude` observer: on the user's Mac, after a text zoom, a click low in a Claude Code pane selects the row under the pointer (L46).

**U7029b a pixel mouse report lands on the cell under the pointer.** Source: the owner (2026-12-08): "why can't i click the moo questions tend in roundup??" and "also selection position is broken not only clicks in claude code". A restarted herdr-core keeps each program but loses its viewer's display facts, so until the App attaches again it answers `CSI 16 t` with its own 10×20 cell. Claude Code asks again on each resize and focus, keeps a non-zero size for good (a later zero reply leaves it), then sets `DECSET 1016` and divides each report by 10 and 20, while the App's xterm sent its own pixels: clicks and drag selections landed on other cells. Given an Agent Terminal whose program set SGR mouse reports and `DECSET 1016`, when the user clicks a cell and drags to another, then every press, drag and release report divided by the core's 10×20 cell names the cell under the pointer, at any text size. Test: `u7029b_a_pixel_mouse_report_lands_on_the_cell_under_the_pointer` (`apps/desktop/src/terminal/u7029b_browser.test.ts`); it fails on `main`. Observer: Vitest in `just check`; on the user's Mac, a click on a moo tend card's option in a Claude Code pane picks it (L46).

**U7029c a restarted core gives no pixel size before the App attaches again.** Source: the owner (2026-12-08), measured with a program writing `CSI 16 t` every 2 s: attached with a zero cell it read `ESC[6;0;0t`; right after `herdr-core server restart`, and until a viewer attached again, it read `ESC[6;20;10t`. herdr-core 0.1.23 keeps a Terminal's `terminal.run` `display` facts only in memory, and a restarted server rebuilds the Terminal from its holder without them; the cause is in the core, not in `crates/herdr`. Claude Code asks again on every resize and focus-in and keeps any non-zero cell size for good, so one such reply switches it to `DECSET 1016` and breaks U7029's zero. Given a Daemon Terminal whose program writes `CSI 16 t` while the core restarts, then every reply the program reads is `ESC[6;0;0t`, both before and after the Daemon's reattach. Policy: the window before the reattach cannot close from roundup's side, since the program runs on between the restart and the reattach; the fix is upstream (herdr-core keeps `display` across a restart, or answers `CSI 14 t` and `CSI 16 t` with zero while no viewer has given a cell). Test: `u7029c_a_reattach_after_a_restart_gives_the_core_a_zero_cell` (`crates/terminal/tests/scenarios/scheme.rs`), which calls `restart_core` on the test-support core (`crates/terminal/tests/support/herdr_core.rs`, recording each `terminal.attach` `display`) and asserts the Daemon's reattach carries `display.cell == [0,0]`; it covers the reattach half only. Observer: `cargo nextest` in `just check`; on the user's Mac, after `herdr-core server restart`, a click on a Claude Code pane's tend card option picks it without restarting Claude Code (L46).

**U5984b a picture keeps the cells it arrived in.** Source: the owner's pick of 2026-12-09, "File path" (Pad "Old Terminal Pictures Were Not The Lag"): the 11-28 lag was not pictures, so they come back, drawn from files. Given the fixture `claude-code-kitty-u1.bin` (real bytes from Claude Code 2.1.323 with hold's view mod: 3 APCs, 300 placeholder cells, `a=T,U=1,f=100,c=60,r=5`) written to an Agent Terminal, then the picture covers the exact 60×5 placeholder cells, matched by the foreground-colour image id and the row and column diacritics; no row is inserted or removed, and the screen text before and after matches the same stream with pictures off. While the file loads, or if it is missing, the cells stay as the program drew them. Tests: `u5984b_a_picture_keeps_the_cells_it_arrived_in` (`crates/terminal/tests/scenarios/pictures.rs`, the screen text) and `u5984b_a_picture_covers_its_placeholder_cells` (`apps/desktop/src/terminal/`, the cells and the missing file).

**U5984c the stream carries a path, never picture bytes.** Given the same fixture, then every subscriber, the 1 MiB log and the recorder receive one `OSC 7503 ; picture ; i=<id> ; p=<placement> ; path=<absolute path> ; <placement keys a,U,c,r,x,y,C,z> ST` per transmit, each under 512 bytes, and `a=d` arrives as `OSC 7503 ; delete ; <keys> ST`; the file at the path, `<data dir>/pictures/<terminal>/<sha>.png`, holds the picture's PNG bytes, matched by sha256. A transmit is `a=t` or `a=T`, `t=d` chunked by `m=1`, `f=100`, or `f=24`/`f=32` with `s` and `v` encoded to PNG, and the cutter finds each `ESC _ G … ESC \` across chunk boundaries. Test: `u5984c_the_stream_carries_a_path_never_picture_bytes` (`crates/terminal/tests/scenarios/pictures.rs`).

**U5984d a reopened Terminal redraws every picture.** Given a Terminal with the fixture in its scrollback, when its view closes and opens again, then `terminal.snapshot` lists the picture in its optional `pictures` field (id to path) and the App draws it over the same cells. A file stays while a retained byte, cell or direct placement references it and goes when none does or when its Terminal is removed; a Terminal keeps at most 64 MB of pictures, oldest first. Only pictures in visible rows hold an element; one leaving the viewport releases it. Tests: `u5984d_a_snapshot_lists_the_pictures_the_log_references` (`crates/terminal/tests/scenarios/pictures.rs`, the list and the removal) and `u5984d_a_reopened_terminal_redraws_every_picture` (`apps/desktop/src/terminal/`, the redraw and the release).

**U5984e a Codex pet frame replaces the last.** Given the Codex fixture, a recorded real `/pets` run (`a=T,t=d,f=100,c=9,r=5,q=2,i=N,C=1` at a saved cursor, then `a=d,d=I`), then one picture shows at the saved cursor's 9×5 cells, the cursor does not move (`C=1`), and after the delete the old frame's element and file are gone. Tests: `u5984e_a_codex_pet_frame_replaces_the_last` (`crates/terminal/tests/scenarios/pictures.rs`, the file and the cursor) and `u5984e_a_direct_placement_draws_at_the_saved_cursor` (`apps/desktop/src/terminal/`, the element).

**U5984f a file path is read only where it lives.** Given a `t=f` transmit, then a local Terminal's Daemon clones the file into the store (a copy where the filesystem cannot clone), so a reopen survives the program deleting it, and a remote machine's Terminal reads it through herdr-core's file read on that machine; when that fetch fails, the cells keep what the program drew. `t=t` files are deleted after reading and `t=s` is not read. Neither reads a path that is not a regular image file of at most 20 MB. Test: `u5984f_a_file_path_is_read_only_where_it_lives` (`crates/terminal/tests/scenarios/pictures.rs`, over a local Terminal and the test-support core's file read).

**U5984g pictures cost no more than text.** Source: the profile in Pad "Old Terminal Pictures Were Not The Lag" (`apprun2.sh`, `sample.py` 50 ms ps samples). Given the Atlas helper App, with its own bundle identifier and never the owner's App or herdr-core, then each row holds, recorded in `docs/perf.md`:

| Case | Bar |
| --- | --- |
| 10 Agents × 20 pictures at once: App main CPU | ≤ 0.4 s |
| same: WebView CPU | ≤ 0.66 s |
| same: Daemon CPU above idle | ≤ 0.6 s |
| same: herdr-core (core, holder, connect) | within 10% of `main` |
| WebView memory after 200 pictures | ≤ +20 MB, back within 10 MB once their views close |
| Reopen | 200 of 200 pictures redrawn on their cells |
| Keystroke echo p95 (`just perf-keystroke`) with 200 pictures in scrollback | within 10% of `main` |
| 10 idle Agents with pictures in view, 60 s | all roundup processes < 1% CPU |
| Codex pet animating 60 s | WebView memory flat ±10 MB; ≤ 1 MB of picture files |

The asset protocol scope is `$APPDATA/pictures/**`, no longer every `**/*.png`. Policy: observed on the user's Mac, `flag:needs-mac` (L46); no Linux test stands in for it.

**U5984h the Terminal names Ghostty, marked roundup, once.** Source: herdr-core 0.1.23 fixes each program's identity from `TERM_PROGRAM` and `TERM_PROGRAM_VERSION` and answers XTVERSION with it, and explicit `env` overrides apply; Claude Code 2.1.323 sends Kitty pictures only to a name starting `ghostty`. Given a Terminal on a local and on a remote machine, when a program sends `CSI > q`, then exactly one reply arrives, `ghostty <herdr-core's Ghostty version> (roundup)`, and `TERM_PROGRAM_VERSION` holds the same marker, with `TERM_PROGRAM=ghostty`. The Daemon reads the version from herdr-core, never a second hard-coded copy, and sends no XTVERSION reply of its own. Test: `u5984h_the_terminal_names_ghostty_marked_roundup_once` (`crates/terminal/tests/scenarios/scheme.rs`), which replaces `x17_an_xtversion_query_is_answered_as_roundup_before_da1`.

**U5984i every Ghostty path Claude Code turns on works or stays off.** Given a real Claude Code run in a roundup Terminal, then pictures draw (U5984b), a plain click on an OSC 8 link opens it once, a notification (OSC 777) shows or is ignored without printing text, and keys, scroll and synchronized output match `main`. Policy: recorded on the user's Mac with a real `claude` (L46), part 3 of the work.

Observer: `cargo nextest` and Vitest in `just check` for U5984b to U5984f and U5984h; the user's Mac for U5984g and U5984i. Order: Daemon cut and store (U5984c, U5984d's list, U5984f, U5984h), then App draw (U5984b, U5984d, U5984e), then the Mac profile (U5984g, U5984i).
