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
  FAKE_AGY_START_DELAY_MS (SD4): sleeps that long before the interactive start Signal.
  FAKE_AGY_INTERACTIVE=1 (AY8-AY10): fires `SessionStart`, runs `--prompt-interactive` through
                      `PreInvocation` -> `Stop` (pausing before `Stop` while `FAKE_AGY_HOLD_FIRST_TURN`
                      names a file that does not yet exist), and accepts typed prompts on stdin,
                      logging each to `FAKE_AGY_PROMPT_LOG` and firing `PreInvocation` -> `Stop`

It then sleeps until the Daemon stops it.
"""
import json
import os
import subprocess
import sys
import time
import uuid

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

roundup_hooks = (hooks or {}).get("roundup", {})


def fire_hook(payload):
    event_name = payload.get("hookEventName")
    for handler in roundup_hooks.get(event_name) or []:
        cmd = handler.get("command")
        if cmd:
            subprocess.run(
                ["sh", "-c", cmd],
                input=json.dumps(payload).encode("utf-8"),
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )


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
            fire_hook(entry["hook"])

if os.environ.get("FAKE_AGY_INTERACTIVE") == "1":
    conv_id = str(uuid.uuid4())
    cwd = os.getcwd()
    time.sleep(int(os.environ.get("FAKE_AGY_START_DELAY_MS", "0")) / 1000)
    opening = next(
        (arg.split("=", 1)[1] for arg in argv if arg.startswith("--prompt-interactive=")),
        None,
    )
    fire_hook(
        {
            "hookEventName": "SessionStart",
            "conversationId": conv_id,
            "cwd": cwd,
        }
    )
    if opening is not None:
        fire_hook(
            {
                "hookEventName": "PreInvocation",
                "conversationId": conv_id,
                "cwd": cwd,
                "lastUserInput": opening,
            }
        )
        hold_file = os.environ.get("FAKE_AGY_HOLD_FIRST_TURN")
        if hold_file:
            while not os.path.exists(hold_file):
                time.sleep(0.02)
        fire_hook(
            {
                "hookEventName": "Stop",
                "conversationId": conv_id,
                "cwd": cwd,
                "fullyIdle": True,
                "terminationReason": "COMPLETED",
            }
        )
    prompt_log = os.environ.get("FAKE_AGY_PROMPT_LOG")
    buf = ""
    acc = ""
    in_paste = False
    while True:
        chunk = os.read(0, 4096)
        if not chunk:
            break
        buf += chunk.decode("utf-8", errors="replace")
        while True:
            if in_paste:
                end = buf.find("\x1b[201~")
                if end == -1:
                    break
                acc += buf[:end]
                buf = buf[end + 6 :]
                in_paste = False
                continue
            start = buf.find("\x1b[200~")
            cr = buf.find("\r")
            nl = buf.find("\n")
            ends = [idx for idx in (cr, nl) if idx != -1]
            sub = min(ends) if ends else -1
            if start != -1 and (sub == -1 or start < sub):
                acc += buf[:start]
                buf = buf[start + 6 :]
                in_paste = True
                continue
            if sub == -1:
                break
            text = (acc + buf[:sub]).strip()
            acc = ""
            buf = buf[sub + 1 :]
            if not text:
                continue
            if prompt_log:
                with open(prompt_log, "a") as out:
                    out.write(json.dumps(text) + "\n")
            fire_hook(
                {
                    "hookEventName": "PreInvocation",
                    "conversationId": conv_id,
                    "cwd": cwd,
                    "lastUserInput": text,
                }
            )
            fire_hook(
                {
                    "hookEventName": "Stop",
                    "conversationId": conv_id,
                    "cwd": cwd,
                    "fullyIdle": True,
                    "terminationReason": "COMPLETED",
                }
            )

time.sleep(3600)
