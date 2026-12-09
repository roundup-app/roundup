#!/usr/bin/env python3
"""Stands in for `agy` in the end-to-end tests.

It does only what the agy TUI does that roundup can see: it is started with `--add-dir <dir>`
(a workspace holding `.agents/hooks.json`), `--settings <json>` and an optional prompt flag. Its
hook payloads are the ones recorded from a real session (`crates/agents/src/agy/recorded/`).

  FAKE_AGY_LAUNCH_LOG a file path (AY2): each start appends one JSON line {"argv", "env", "hooks"}:
                      the arguments it was started with, the ROUNDUP_AGENT_ID and PATH it saw, and
                      the `.agents/hooks.json` it found in its added workspace

It then sleeps until the Daemon stops it.
"""
import json
import os
import sys
import time

if sys.argv[1:2] == ["models"]:
    sys.exit(0)

log = os.environ.get("FAKE_AGY_LAUNCH_LOG")
if log:
    argv = sys.argv[1:]
    try:
        workspace = argv[argv.index("--add-dir") + 1]
        with open(os.path.join(workspace, ".agents", "hooks.json")) as file:
            hooks = json.load(file)
    except (ValueError, IndexError, OSError):
        workspace = None
        hooks = None
    plugins = None
    if workspace:
        try:
            with open(os.path.join(workspace, ".agents", "plugins.json")) as file:
                plugins = json.load(file)
        except OSError:
            plugins = None
    names = ("ROUNDUP_AGENT_ID", "PATH")
    with open(log, "a") as out:
        out.write(
            json.dumps(
                {
                    "argv": argv,
                    "env": {name: os.environ.get(name) for name in names},
                    "hooks": hooks,
                    "plugins": plugins,
                }
            )
            + "\n"
        )

time.sleep(3600)
