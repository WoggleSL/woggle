#!/usr/bin/env python3
"""Fails when `unsafe` shows up outside .github/unsafe-allowlist.txt.

Run from anywhere: python3 tools/check_unsafe.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
allowed = {}
for line in (ROOT / ".github/unsafe-allowlist.txt").read_text().splitlines():
    if line.strip() and not line.startswith("#"):
        path, count = line.rsplit(" ", 1)
        allowed[path] = int(count)

word = re.compile(r"\bunsafe\b")
found = {}
for path in sorted(ROOT.rglob("*.rs")):
    rel = path.relative_to(ROOT)
    if rel.parts[0] in ("target", ".git") or ".claude" in rel.parts:
        continue
    count = 0
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        code = line.split("//", 1)[0]
        count += len(word.findall(code))
    if count:
        found[str(rel)] = count

problems = []
for path, count in found.items():
    limit = allowed.get(path, 0)
    if count > limit:
        problems.append(f"{path}: {count} `unsafe` (allowed: {limit})")
for path, limit in allowed.items():
    if path not in found:
        problems.append(f"{path} is in the allow-list but has no `unsafe`; remove it")

if problems:
    print("\n".join(problems))
    sys.exit(1)
print("ok: `unsafe` only in", ", ".join(allowed))
