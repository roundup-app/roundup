# Terminal: every delivery path leaves the App Terminal as a live one (U9272a–U9272f)

Module: `apps/desktop/src/terminal`. Ids: U9272a, U9272b, U9272c, U9272d, U9272e, U9272f. Work order: [#9272](https://github.com/saadshahd/roundup/issues/9272). The Daemon's snapshot is #9270's and the Agent's start size #9271's; no Daemon code changes here (policy).

The owner reports, for agy Agents, that scrolling up in a Terminal sometimes does nothing and that its scrollbar sometimes does not render after a resize. Acceptance is the class rule of 2026-12-09: a Terminal in the App shows and behaves as if the App had shown it live from the program's first byte, at the size of the pane that last resized it.

**Reference and subject.** The reference is one real emulator (`createEmulator` in `emulator.ts`) at the final size, fed a whole synthetic stream from byte 0 through the same `Screens` stream path as the subject. The stream is coloured lines scrolled into history, `ESC[?1049h`, alternate-screen text, `ESC[?1049l`. The subject is the same emulator fed the same stream along one delivery path below. After the path ends and one animation frame runs, and after the same user scroll up on both, the subject equals the reference on:

1. *Offset.* The viewport's line offset (U34), and `isAtBottom` (`screens.ts`, `atBottom`) stays false.
2. *Scrollbar range.* xterm's scroll dimensions: total rows and visible rows.
3. *Wheel bytes.* The bytes `terminal.write` receives for one wheel step over the screen, whichever Terminal has focus.

Paths (a), (b) and (c) rebuild the buffer, so the subject also equals the reference on:

4. *Cells.* Each cell's text, colours and attributes, on the visible rows and on every history row the subject holds, counted from the bottom.
5. *Buffers.* The active buffer, and the normal buffer's rows while the alternate one is active.
6. *Modes.* Mouse mode, bracketed paste, cursor-keys mode (`?1`) and cursor visibility.

**U9272a a gap keeps the user's place.** Given the user scrolled up in a shown Terminal, when a gap in the output (`stream.ts`) makes the App restore from a snapshot, then the subject equals the reference on items 1 to 6. Test: `u9272a_a_gap_restore_keeps_the_scroll_place`.

**U9272b a queue past 1 MiB while no frame runs keeps the user's place.** Given the user scrolled up and animation frames stopped, when more than 1 MiB of output is pushed and frames resume, then the subject equals the reference on items 1 to 6. Test: `u9272b_an_overflow_restore_keeps_the_scroll_place`.

**U9272c a release and a show keep the user's place.** Given the user scrolled up, when the Terminal is hidden for `HIDDEN_RELEASE_MS` (`release.ts`) and shown again, then the subject equals the reference on items 1 to 6, so the offset is where the user left it. Test: `u9272c_a_released_terminal_shows_at_the_same_scroll_place`.

**U9272d a resize that swaps the renderer leaves a scrollbar.** Given a shown Terminal with history, when `setSize` swaps the renderer and one frame runs, then the subject equals the reference on items 1 to 3; the scroll range is never zero or stale. Test: `u9272d_a_resize_leaves_the_scrollbar_range_of_a_live_terminal`.

**U9272e a resize while off screen leaves a scrollbar.** Given a Terminal whose screen is not intersecting, when `setSize` applies, the screen then intersects and one frame runs, then the subject equals the reference on items 1 to 3. Test: `u9272e_a_resize_while_off_screen_leaves_the_scrollbar_range`.

**U9272f a wheel step passes the unfocused guard.** Given an Agent Terminal on the alternate screen that the user has not clicked, when the user wheels up over it, then the bytes sent equal the reference's wheel bytes (item 3); a typed key into that unfocused Terminal is still dropped. The App tells a wheel step from a typed key by the Builder's choice, named in the PR. Test: `u9272f_a_wheel_over_an_unfocused_alternate_screen_sends_its_bytes`.

Policy: the scrollbar's fade (`scrollbar.css`, U3530b) stays; the bar shows only while scrolling, as the reference's does. No file under `node_modules` is patched; where xterm lacks a hook the fix goes through its public API in `emulator.ts`, with a `Reuse:` note.

Bar: one differential file, `apps/desktop/src/terminal/u9272_delivery_paths.test.ts`, uses the real emulator, checks behaviour only (never looks) and holds the six tests above, one per path. Observer: the Vitest run in CI; after merge the user scrolls an agy Agent's Terminal on the Mac and reports what they meet (policy). Scope: `apps/desktop/src/terminal/` (`stream.ts`, `emulator.ts`, `screens.ts`, `release.ts`) and the test file.
