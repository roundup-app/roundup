Payloads, plugin observations and OSC 7501 sequences of agy hooks and PTY output:

- `session_start.json`, `pre_invocation.json`, `post_invocation.json`, `stop.json`: recorded
  2026-12-07 from real `agy` 1.5.25 `-p` runs with roundup's launch `hooks.json` (one turn, no
  tool). `Stop` with `terminationReason: ERROR` is derived from `stop.json` in tests.
- `moo_skills.txt` and `moo_hooks.json`: recorded 2026-12-09 from isolated real `agy` 1.5.27
  sessions with roundup's launch `.agents/plugins.json` pointing at `.agents/moo` (unpacked from
  `moo.json.gz` at `61acbbec9`): `/skills` lists all four bundled plugins (`hold`, `hope`, `hunch`,
  `sound`) from `.agents/moo/<plugin>`, and the `PreInvocation` transcript entries record `hope`'s
  reach and memory hooks and `hunch`'s asks hook running in that session. Only paths are replaced.
- `permission_prompt.json`, `ask_question.json`, `permission_cancelled.json`, `routine_tool.json`,
  `startup_auth_flash.json`, `mcp_permission.json`, `file_create_permission.json`: recorded
  2026-12-09 from real `agy` 1.5.27 interactive PTY runs with roundup's launch `hooks.json` and
  OSC 7501 enabled (`mcp_permission.json` covers MCP tool approval `Allow calling this tool?`;
  `file_create_permission.json` covers outside-workspace file creation `Allow creation of this
  file?`). Each file lists the exact OSC 7501 bodies (BEL-terminated on the wire) and hook
  payloads in arrival order, with only local paths and the conversation id replaced.
