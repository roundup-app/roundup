"""CB8787h, FC8936b: read the CPU time, footprint and threads of every roundup process (the App, each rupd, the web view, helpers and the children they start) over a window and fail above the Bar.

Usage: soak.py [--build] [--seconds N]
Exit 0 under the Bar (1% of the window; 5% with --build), 1 above it, 2 when a process vanished.
"""

import re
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


ROOTS = ("rupd", "roundup")
WEBVIEW = "com.apple.WebKit.WebContent"
BUNDLE_ID = "dev.roundup.app"


def read(ps_output, owns_webview=lambda pid: True):
    """`ps -axo pid=,ppid=,time=,comm=` text as {pid: (name, cpu seconds)}: the App, each rupd, the web view's content process (the one `owns_webview` accepts, since Safari and other apps run WebContent too) and every descendant of the App or a rupd (the helpers and children they start)."""
    table = {}
    for line in ps_output.splitlines():
        fields = line.split(None, 3)
        if len(fields) < 4:
            continue
        name = fields[3].rsplit("/", 1)[-1]
        table[int(fields[0])] = (int(fields[1]), name, cpu_seconds(fields[2]))
    found = {}
    for pid, (parent, name, cpu) in table.items():
        if name == WEBVIEW:
            if owns_webview(pid):
                found[pid] = ("webview", cpu)
            continue
        ancestor = pid
        for _ in range(64):
            ancestor = table.get(ancestor, (None,))[0]
            if ancestor not in table:
                break
            if table[ancestor][1] in ROOTS:
                found[pid] = (name, cpu)
                break
        if name in ROOTS:
            found[pid] = (name, cpu)
    return found


def judge(start, end, window, build=False, footprint=None, threads=None):
    """(exit code, report lines) for the readings at the start and the end of the window: one row per process, then a total row."""
    footprint, threads = footprint or {}, threads or {}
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
        mb = f"{footprint[pid]:.0f} MB" if pid in footprint else "- MB"
        count = threads.get(pid, "-")
        lines.append(f"{end[pid][0]} {pid} {secs:.1f} s {mb} {count} threads")
    total = sum(used.values())
    limit = window * (BAR_BUILD if build else BAR)
    lines.append(f"total {total:.1f} s of {limit:.1f} s allowed in {window:.0f} s")
    if total < limit:
        return 0, lines
    top = max(used, key=used.get) if used else None
    if top is not None:
        lines.append(f"most CPU: {end[top][0]} {top}")
    return 1, lines


def footprint_mb(pid):
    """`footprint <pid>`'s figure in MB, None where the command or the process is not there."""
    try:
        out = subprocess.run(["footprint", str(pid)], capture_output=True, text=True)
    except OSError:
        return None
    match = re.search(r"Footprint:\s*([\d.]+)\s*(KB|MB|GB)", out.stdout)
    if not match:
        return None
    return float(match[1]) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[match[2]]


def thread_count(pid):
    """Threads of a process from `ps -M` (macOS), None where unreadable."""
    out = subprocess.run(["ps", "-M", "-p", str(pid)], capture_output=True, text=True)
    return max(len(out.stdout.splitlines()) - 1, 0) if out.returncode == 0 else None


def uses_app_data(pid):
    """Whether the process has a file open under a directory named for the App's bundle id."""
    out = subprocess.run(["lsof", "-p", str(pid), "-Fn"], capture_output=True, text=True)
    return BUNDLE_ID in out.stdout


def snapshot():
    out = subprocess.run(
        ["ps", "-axo", "pid=,ppid=,time=,comm="], capture_output=True, text=True, check=True
    )
    return read(out.stdout, uses_app_data)


def main(argv):
    build = "--build" in argv
    window = float(argv[argv.index("--seconds") + 1]) if "--seconds" in argv else WINDOW
    start = snapshot()
    time.sleep(window)
    end = snapshot()
    sizes = {pid: mb for pid in end if (mb := footprint_mb(pid)) is not None}
    counts = {pid: n for pid in end if (n := thread_count(pid)) is not None}
    code, lines = judge(start, end, window, build, sizes, counts)
    print("\n".join(lines))
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
