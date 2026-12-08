Payloads of agy 1.5.25 hooks, recorded 2026-12-07 from real `agy -p` runs with roundup's launch
`hooks.json` (the same four events, one turn, no tool). Only paths and the conversation id are
replaced. `Stop` with `terminationReason: ERROR` and `PostInvocation` after a tool are not
recorded: the tests derive the error from the recorded `Stop`.
