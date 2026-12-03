#!/usr/bin/env python3
"""Checks that the lists in flags/ are sorted and have no duplicates.

Uses the same rules as .github/workflows/sort-lists.yml: comment lines first,
then the entries without trailing spaces or blank lines, sorted by code point,
each entry once. Run from anywhere: python3 tools/check_flag_lists.py
"""

import sys
from pathlib import Path

FLAGS = Path(__file__).resolve().parent.parent / "flags"
problems = []

for path in sorted(FLAGS.glob("*.txt")):
    if path.name.startswith("lang-sample-"):
        continue
    lines = path.read_text(encoding="utf-8").split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    comments = [l for l in lines if l.startswith("#")]
    body = [l for l in lines if not l.startswith("#")]
    seen = set()
    for n, line in enumerate(lines, 1):
        if line.startswith("#"):
            continue
        if line != line.rstrip():
            problems.append(f"{path.name}:{n}: trailing whitespace")
        if line.strip() == "":
            problems.append(f"{path.name}:{n}: blank line")
        elif line.rstrip() in seen:
            problems.append(f"{path.name}:{n}: duplicate entry '{line.rstrip()}'")
        seen.add(line.rstrip())
    entries = [l.rstrip() for l in body if l.strip()]
    if comments != lines[: len(comments)]:
        problems.append(f"{path.name}: comment lines must come first")
    if entries != sorted(set(entries)) and len(seen) == len(entries):
        problems.append(f"{path.name}: entries are not sorted")

if problems:
    print("\n".join(problems))
    print(f"\n{len(problems)} problem(s) in flags/")
    sys.exit(1)
print("ok: flag lists are sorted and unique")
