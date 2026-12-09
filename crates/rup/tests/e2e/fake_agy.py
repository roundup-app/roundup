#!/usr/bin/env python3
"""Stands in for `agy` in the end-to-end tests.

It does only what the agy TUI does that roundup can see: it is started with `--add-dir <dir>`
(a workspace holding `.agents/hooks.json`), `--settings <json>` and an optional prompt flag. Its
hook payloads are the ones recorded from a real session (`crates/agents/src/agy/recorded/`).

  FAKE_AGY_LAUNCH_LOG a file path (AY2): each start appends one JSON line {"argv", "env", "hooks"}:
                      the arguments it was started with, the ROUNDUP_AGENT_ID, PATH and
                      AGY_CLI_OSC7501 it saw, and the `.agents/hooks.json` it found in its added
                      workspace
  FAKE_AGY_REPLAY     a recorded sequence JSON file (`crates/agents/src/agy/recorded/*.json`, AY7):
                      replays each `osc` as `ESC ] <osc> BEL` and runs the launch hook command for
                      each `hook` payload; when `FAKE_AGY_WAIT_STDIN=1`, waits for 1 byte on stdin
                      before replaying and again after each prompt `state=blocked`

It then sleeps until the Daemon stops it.
"""
import json
import os
import subprocess
import sys
import time

if sys.argv[1:2] == ["models"]:
    sys.exit(0)

argv = sys.argv[1:]
try:
    workspace = argv[argv.index("--add-dir") + 1]
    with open(os.path.join(workspace, ".agents", "hooks.json")) as file:
        hooks = json.load(file)
except (ValueError, IndexError, OSError):
    workspace = None
    hooks = None

log = os.environ.get("FAKE_AGY_LAUNCH_LOG")
if log:
    plugins = None
    if workspace:
        try:
            with open(os.path.join(workspace, ".agents", "plugins.json")) as file:
                plugins = json.load(file)
        except OSError:
            plugins = None
    names = ("ROUNDUP_AGENT_ID", "PATH", "AGY_CLI_OSC7501")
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

replay_path = os.environ.get("FAKE_AGY_REPLAY")
if replay_path:
    wait_stdin = os.environ.get("FAKE_AGY_WAIT_STDIN") == "1"
    if wait_stdin:
        os.read(0, 1)
    roundup_hooks = (hooks or {}).get("roundup", {})
    with open(replay_path) as file:
        events = json.load(file)
    for entry in events:
        if "osc" in entry:
            osc = entry["osc"]
            sys.stdout.write(f"\x1b]{osc}\x07")
            sys.stdout.flush()
            if wait_stdin and "state=blocked" in osc and "kind=auth" not in osc:
                os.read(0, 1)
        elif "hook" in entry:
            payload = entry["hook"]
            event_name = payload.get("hookEventName")
            handlers = roundup_hooks.get(event_name) or []
            for handler in handlers:
                cmd = handler.get("command")
                if cmd:
                    subprocess.run(
                        ["sh", "-c", cmd],
                        input=json.dumps(payload).encode("utf-8"),
                        stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL,
                        check=False,
                    )

time.sleep(3600)
