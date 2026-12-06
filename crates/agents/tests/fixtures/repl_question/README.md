# REPL AskUserQuestion recording (RQ1, #8789)

Recorded 2026-12-06 on a Mac with Claude Code 2.1.323.

Command (in a Terminal whose output was timestamped; hooks appended by a shell hook for every event):

    CLAUDE_CODE_REPL=1 claude --model haiku --permission-mode auto --settings <hooks settings>

The transcript records `repl-mode: true`. Prompt: from one REPL script call
`AskUserQuestion("file it as drafted?")` without awaiting it, then keep running Write and Bash
(`sleep 5`) calls.

| Instant (UTC) | Event |
|---|---|
| 17:21:13 | prompt submitted |
| 17:21:19 (title `✳` at 17:21:19.451) | dialog opened (`PreToolUse` + `PermissionRequest`, tool `AskUserQuestion`) |
| 17:21:25 | `Notification` "Claude needs your permission" (`permission_prompt`) |
| 17:22:03 (title spinner back at 17:22:03.112) | user answered Yes (Enter) |
| 17:22:05 | `Stop` |

Files: `hooks.jsonl` (one `{ts, payload}` per hook, ts to the second), `titles.jsonl` (each change of
Terminal title, OSC 0/2, ts to the millisecond). Session ids, transcript paths and the worktree path are
redacted (`<SESSION>`, `<TRANSCRIPT>`, `<WORKTREE>`).

## What fired

- Inside the REPL script, tool calls get `tool_use_id` `repl_…`. `tool_name` is the real tool
  (`AskUserQuestion`, `Write`, `Bash`), never `REPL`. The outer `REPL` call has its own `toolu_…` id.
- The question fired `PreToolUse` then `PermissionRequest` in the same second, then a `Notification`
  6 s later. `PermissionRequest` carries no `tool_use_id`.
- `PostToolUse` for `AskUserQuestion` came at the answer (17:22:03), not at once. It carries
  `tool_response.answers`. This run does not reproduce the incident's empty immediate return.
- Write and Bash `PreToolUse`/`PostToolUse` pairs kept coming for the whole 44 s the dialog was open.
- The Terminal title spinner (`◐`/`◑`) stopped and the title went to the idle `✳` at 17:21:19.451, the
  instant the dialog opened, and stayed `✳` while tools ran until the answer (17:22:03.112, spinner back).
  So the title marks the dialog open/closed even though hooks show tools running.
- The answer also arrived as a second `UserPromptSubmit` (`<event kind="repl-eval" …>`) at 17:22:03, then
  `Stop`.
- Not recorded: a permission prompt from a background subagent, and a dialog raised while a background
  shell runs.

The incident's REPL case (an empty `AskUserQuestion` result at once) is not recorded: here `PostToolUse` came at the answer.

## Hand-built sequences (RQ4)

No recording exists for these, so `rq4_*` in `crates/agents/tests/scenarios/rq2.rs` builds the Signals by hand:

- the incident's empty immediate `PostToolUse` of a REPL `AskUserQuestion` (`tool_use_id` `repl_…`, no
  answers) does not end the wait; the answer's `UserPromptSubmit` does;
- a permission prompt from a background subagent while the main thread works tools;
- a dialog raised while a background shell runs.
