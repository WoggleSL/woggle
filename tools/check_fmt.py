#!/usr/bin/env python3
"""Fails when rustfmt would change a line this branch touched.

Parts of the tree were never formatted, so a full `cargo fmt --check` would
fail on code nobody changed. This runs rustfmt and keeps only the differences
that overlap the lines changed since BASE (default: origin/main).

    python3 tools/check_fmt.py [BASE] [--fix]

CI uses nightly rustfmt (rustfmt.toml needs it). `--fix` applies only the
reported differences to your own lines and leaves the rest of the file alone.
"""

import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
args = [a for a in sys.argv[1:] if not a.startswith("--")]
base = args[0] if args else "origin/main"


def run(*cmd):
    return subprocess.run(
        cmd, cwd=ROOT, capture_output=True, text=True, check=False
    )


# Lines of each .rs file that this branch added or changed.
changed = {}
diff = run("git", "diff", "-U0", "--no-color", base, "--", "*.rs")
if diff.returncode != 0:
    print(diff.stderr)
    sys.exit(2)
current = None
for line in diff.stdout.splitlines():
    if line.startswith("+++ b/"):
        current = line[6:]
        changed[current] = set()
    elif line.startswith("@@") and current:
        m = re.search(r"\+(\d+)(?:,(\d+))?", line)
        start, count = int(m.group(1)), int(m.group(2) or 1)
        changed[current].update(range(start, start + max(count, 1)))

fmt = run("cargo", "fmt", "--all", "--check", "--", "--color", "never")

# One entry per rustfmt hunk: file, first line, original lines, new lines.
hunks = []
for line in fmt.stdout.splitlines():
    m = re.match(r"Diff in (.+?):(\d+):$", line)
    if m:
        path = str(Path(m.group(1)).resolve().relative_to(ROOT))
        hunks.append({"path": path, "start": int(m.group(2)),
                      "old": [], "new": [], "touched": []})
    elif hunks and line[:1] in (" ", "-", "+"):
        h = hunks[-1]
        text = line[1:]
        pos = h["start"] + len(h["old"])
        if line[0] == " ":
            h["old"].append(text)
            h["new"].append(text)
        elif line[0] == "-":
            h["old"].append(text)
            h["touched"].append(pos)
        else:
            h["new"].append(text)
            # An insertion belongs to the lines around it.
            h["touched"].extend([pos - 1, pos])

bad = [
    h for h in hunks
    if any(n in changed.get(h["path"], ()) for n in h["touched"])
]

def removed(h):
    return {t.strip() for t in h["old"] if t.strip()} - {t.strip() for t in h["new"]}


def added(h):
    return {t.strip() for t in h["new"] if t.strip()} - {t.strip() for t in h["old"]}


def code(text):
    # What formatting may not change: everything except whitespace, commas
    # and braces (rustfmt adds or drops trailing commas and arm braces).
    return Counter(c for c in text if not c.isspace() and c not in ",{}")


if "--fix" in sys.argv:
    # rustfmt moves lines (sorting `mod` and `use` items) as two hunks: a
    # removal and an insertion elsewhere. Applying only one half would delete
    # or duplicate code, so take every hunk that carries the other half too.
    chosen = list(bad)
    grew = True
    while grew:
        grew = False
        for h in hunks:
            if h in chosen:
                continue
            for c in chosen:
                if c["path"] == h["path"] and (
                    removed(c) & added(h) or added(c) & removed(h)
                ):
                    chosen.append(h)
                    grew = True
                    break

    # Apply bottom-up so the line numbers of the others stay valid, then make
    # sure no code was lost or duplicated before writing anything.
    results = {}
    for h in sorted(chosen, key=lambda h: (h["path"], -h["start"])):
        before = results.get(h["path"])
        if before is None:
            before = (ROOT / h["path"]).read_text()
            results[h["path"]] = before
            original = results.setdefault("\0" + h["path"], before)
        lines = results[h["path"]].split("\n")
        lo = h["start"] - 1
        lines[lo : lo + len(h["old"])] = h["new"]
        results[h["path"]] = "\n".join(lines)
    unsafe = [
        p for p in results
        if not p.startswith("\0") and code(results[p]) != code(results["\0" + p])
    ]
    if unsafe:
        print("not fixing: applying only these hunks would change code in:")
        print("\n".join(sorted(unsafe)))
        print("Run `cargo fmt` on those files and review the result instead.")
        sys.exit(1)
    for p, text in results.items():
        if not p.startswith("\0"):
            (ROOT / p).write_text(text)
    print(f"fixed {len(chosen)} hunk(s)")
    sys.exit(0)

if bad:
    print("rustfmt would change lines this branch touched:")
    print("\n".join(sorted({f"{h['path']}:{h['start']}" for h in bad})))
    print("Fix with: python3 tools/check_fmt.py --fix")
    sys.exit(1)
print(f"ok: no formatting differences in lines changed since {base}")
