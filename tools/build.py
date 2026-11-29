#!/usr/bin/env python3
"""Release build with live status for tools/status_server.py.

Runs the capped cargo build (5G RAM, nice 15, -j 2) and writes
~/.cache/halloy-build/status.json while it runs.
"""
import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

SRC = Path(__file__).resolve().parent.parent
STATE_DIR = Path.home() / ".cache/halloy-build"
STATE = STATE_DIR / "status.json"
HISTORY = STATE_DIR / "history.json"

CMD = [
    "systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=5G",
    "nice", "-n", "15",
    "cargo", "build", "--release", "--offline", "-j", "2",
    "--message-format=json-render-diagnostics",
]


def load_history():
    try:
        return json.loads(HISTORY.read_text())
    except Exception:
        return {"units": None, "durations": []}


def main():
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    hist = load_history()
    durations = hist.get("durations", [])
    st = {
        "state": "building",
        "started": time.time(),
        "finished": None,
        "units_done": 0,
        "units_fresh": 0,
        "units_total": hist.get("units"),
        "expected_seconds": (sum(durations[-3:]) / len(durations[-3:])) if durations else None,
        "current": "",
        "log": [],
        "errors": 0,
        "warnings": 0,
        "exit": None,
    }
    lock = threading.Lock()

    def write():
        with lock:
            tmp = STATE.with_suffix(".tmp")
            tmp.write_text(json.dumps(st))
            os.replace(tmp, STATE)

    write()
    p = subprocess.Popen(CMD, cwd=SRC, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def read_stderr():
        for line in p.stderr:
            line = line.rstrip("\n")
            sys.stderr.write(line + "\n")
            s = line.strip()
            with lock:
                if s.startswith(("Compiling", "Building", "Finished")):
                    st["current"] = s
                if s.startswith("error"):
                    st["errors"] += 1
                if s.startswith("warning"):
                    st["warnings"] += 1
                st["log"] = (st["log"] + [line])[-40:]
            write()

    t = threading.Thread(target=read_stderr, daemon=True)
    t.start()
    for line in p.stdout:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") == "compiler-artifact":
            with lock:
                st["units_done"] += 1
                if m.get("fresh"):
                    st["units_fresh"] += 1
            write()
    p.wait()
    t.join(timeout=5)
    with lock:
        st["exit"] = p.returncode
        st["finished"] = time.time()
        st["state"] = "ok" if p.returncode == 0 else "failed"
    write()
    if p.returncode == 0:
        hist["units"] = st["units_done"]
        compiled = st["units_done"] - st["units_fresh"]
        # Only remember timings of normal rebuilds (not from-scratch builds).
        if compiled < 40:
            hist["durations"] = (durations + [st["finished"] - st["started"]])[-10:]
        HISTORY.write_text(json.dumps(hist))
    sys.exit(p.returncode)


if __name__ == "__main__":
    main()
