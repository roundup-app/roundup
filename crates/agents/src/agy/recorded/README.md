Payloads and OSC 7501 sequences of agy hooks and PTY output:

- `session_start.json`, `pre_invocation.json`, `post_invocation.json`, `stop.json`: recorded
  2026-12-07 from real `agy` 1.5.25 `-p` runs with roundup's launch `hooks.json` (one turn, no
  tool). `Stop` with `terminationReason: ERROR` is derived from `stop.json` in tests.
- `permission_prompt.json`, `ask_question.json`, `permission_cancelled.json`, `routine_tool.json`,
  `startup_auth_flash.json`: recorded 2026-12-09 from real `agy` 1.5.27 interactive PTY runs with
  roundup's launch `hooks.json` and OSC 7501 enabled. Each file lists the exact OSC 7501 bodies
  (BEL-terminated on the wire) and hook payloads in arrival order, with only local paths and the
  conversation id replaced.
