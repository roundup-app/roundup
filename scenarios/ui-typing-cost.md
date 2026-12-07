# A keystroke reads no layout and ASCII allocates no joiner (TC8933)

Module: `apps/desktop/src/terminal` (`screens.ts`, `typing.ts`, `ReadOnlyMark.tsx`, `emulator.ts`). Ids: TC8933a–TC8933d. Work order: [#8933](https://github.com/roundup-app/roundup/issues/8933) (extends U5552, HU18). Terms: Terminal (`GLOSSARY.md`). Rule 7 holds. Not: how a Terminal looks or what a key sends.

The Terminal's input gate asks per key whether the Terminal has focus, and does so by reading a style; the character joiner runs for every line and allocates for plain ASCII. A key should cost no layout read, and an ASCII line no allocation.

**TC8933a a key reads no layout.** Given a full Terminal that has focus, when 100 keys are typed, then the input gate reads a focus flag that the Terminal's focus and blur events set, and `getComputedStyle`, `getBoundingClientRect` and every `client*` and `offset*` property are never called; a blur, a hidden or inert host, or a Terminal that is not the one the Pane shows clears the flag, so a key sent then reaches no `terminal.write` exactly as U5552 says. Test: `tc8933a_a_key_reads_no_layout_and_keeps_the_focus_gate` (`apps/desktop/src/terminal/`, jsdom, spies on those calls over 100 keys, red on `main`; U5552's focus tests stay green).

**TC8933b the read-only mark reads no layout.** Given a Terminal of a CI Agent (HU18) and one of any other Agent, when each is selected, typed into and blurred, then the lock shows only for the CI Agent, its keys send nothing, and no layout read happens. Test: `tc8933b_the_read_only_mark_and_gate_read_no_layout` (the same spy; HU18's tests stay green).

**TC8933c an ASCII line registers no joiner.** Given the joiner xterm calls per line, when a line is ASCII only, then it returns no ranges and allocates none (the same frozen empty result each time); given a line with Arabic, then it returns the runs and the renderer change of U4649 is unchanged. Test: `tc8933c_an_ascii_line_gets_no_joiner_ranges` (`apps/desktop/src/terminal/`, real emulator, the callback driven with ASCII and with Arabic; U4649's tests stay green).

**TC8933d keystroke-to-render p95 does not rise (observer).** Given the change on a Mac, when the user runs `just perf-keystroke` (`docs/perf.md`, row "Keystroke-to-render"), then its p95 is at or below its value on `main` and under 16 ms. Policy; only the user's Mac reads it (L46), and it is no merge condition. A Linux Builder measures main-thread time for 100 keys in a full Terminal before the change and after, and records both in the PR.

## Verification

| Command | Pass | Failure row, one per failure |
|---|---|---|
| `pnpm --filter desktop exec vitest run -t tc8933` | exit 0, TC8933a–c selected | command, exit code, failed test |
| `loop/rules.sh scenario-ids` | exit 0 | command, exit code, duplicate heading |
| `loop/rules.sh vocab` | exit 0 | command, exit code, offending name |
