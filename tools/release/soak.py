"""CB8787h: read the CPU time of the App and every rupd over a window and fail above the Bar.

Usage: soak.py [--build] [--seconds N]
Exit 0 under the Bar (1% of the window; 5% with --build), 1 above it, 2 when a process vanished.
"""

import subprocess
import sys
import time

WINDOW = 30 * 60
BAR = 0.01
BAR_BUILD = 0.05


def cpu_seconds(text):
    """`ps -o time` text, `[[dd-]hh:]mm:ss[.ss]`, as seconds."""
    days, _, clock = text.rpartition("-")
    seconds = 0.0
    for part in clock.split(":"):
        seconds = seconds * 60 + float(part)
    return seconds + (int(days) * 86400 if days else 0)


def read(ps_output):
    """`ps -axo pid=,time=,comm=` text as {pid: (name, cpu seconds)} for the App and each rupd."""
    found = {}
    for line in ps_output.splitlines():
        fields = line.split(None, 2)
        if len(fields) < 3:
            continue
        name = fields[2].rsplit("/", 1)[-1]
        if name in ("rupd", "roundup"):
            found[int(fields[0])] = (name, cpu_seconds(fields[1]))
    return found


def judge(start, end, window, build=False):
    """(exit code, report lines) for the readings at the start and the end of the window."""
    lines = []
    gone = sorted(pid for pid in start if pid not in end)
    for pid in gone:
        lines.append(f"{start[pid][0]} {pid} exited during the window")
    if gone:
        return 2, lines
    used = {
        pid: end[pid][1] - start.get(pid, (end[pid][0], 0.0))[1] for pid in end
    }
    for pid, secs in sorted(used.items(), key=lambda item: -item[1]):
        lines.append(f"{end[pid][0]} {pid} {secs:.1f} s")
    total = sum(used.values())
    limit = window * (BAR_BUILD if build else BAR)
    lines.append(f"total {total:.1f} s of {limit:.1f} s allowed in {window:.0f} s")
    if total < limit:
        return 0, lines
    top = max(used, key=used.get) if used else None
    if top is not None:
        lines.append(f"most CPU: {end[top][0]} {top}")
    return 1, lines


def snapshot():
    out = subprocess.run(
        ["ps", "-axo", "pid=,time=,comm="], capture_output=True, text=True, check=True
    )
    return read(out.stdout)


def main(argv):
    build = "--build" in argv
    window = float(argv[argv.index("--seconds") + 1]) if "--seconds" in argv else WINDOW
    start = snapshot()
    time.sleep(window)
    code, lines = judge(start, snapshot(), window, build)
    print("\n".join(lines))
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
