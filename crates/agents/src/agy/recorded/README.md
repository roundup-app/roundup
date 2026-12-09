Payloads of agy 1.5.25 hooks, recorded 2026-12-07 from real `agy -p` runs with roundup's launch
`hooks.json` (the same four events, one turn, no tool). Only paths and the conversation id are
replaced. `Stop` with `terminationReason: ERROR` and `PostInvocation` after a tool are not
recorded: the tests derive the error from the recorded `Stop`.

`moo_skills.txt` and `moo_hooks.json` were recorded 2026-12-09 from isolated real `agy` 1.5.27
sessions with roundup's launch `.agents/plugins.json` pointing at `.agents/moo` (unpacked from
`moo.json.gz` at `4a65f6b07`): `/skills` lists all four bundled plugins (`hold`, `hope`, `hunch`,
`sound`) from `.agents/moo/<plugin>`, and the `PreInvocation` transcript entries record `hope`'s
reach and memory hooks and `hunch`'s asks hook running in that session. Only paths are replaced.
