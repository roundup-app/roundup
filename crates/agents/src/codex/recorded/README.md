Payloads recorded from real `codex` (codex-cli 0.174.0) interactive TUI hook runs:

- `session_start.json`, `user_prompt_submit.json`: recorded 2026-12-09 on macOS from an isolated
  interactive `codex` 0.174.0 PTY run (`CODEX_HOME` in a temp folder, `~/.codex` untouched) with
  roundup's `-c hooks.UserPromptSubmit=...` / `hooks.SessionStart=...` overrides. Only local paths
  and UUIDs (`session_id`, `turn_id`) are replaced.
