#!/usr/bin/env python3
"""Checks that a pull request that changes documented behaviour mentions the wiki.

Maps changed files to wiki pages and screenshots with .github/wiki-map.toml.
If anything maps, the pull request needs one of:

  * a line in its description: `Wiki: https://github.com/WoggleSL/woggle/wiki/<Page>`
    or `Wiki: not needed - <reason>`
  * the `wiki-not-needed` label

CI passes the description and labels in PR_BODY and PR_LABELS (JSON list).
Locally, try it on a merged change with:

    python3 .github/scripts/wiki-check.py --commit <sha>
"""

import argparse
import fnmatch
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
LABEL = "wiki-not-needed"
WIKI_URL = re.compile(r"^https://github\.com/WoggleSL/woggle/wiki/\S+$")
NOT_NEEDED = re.compile(r"^not needed\s*(?:[-–—:]|\s)\s*(\S.*)$", re.I)


def git(*args):
    out = subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=False
    )
    if out.returncode != 0:
        sys.exit(out.stderr)
    return out.stdout


def changed_files(args):
    """Returns [(status, path)] with status A (added), M, D."""
    if args.commit:
        spec = [f"{args.commit}^", args.commit]
    else:
        spec = [f"{args.base}...{args.head}"]
    rows = git("diff", "--name-status", "--no-renames", *spec).splitlines()
    return [tuple(r.split("\t", 1)) for r in rows if "\t" in r]


def matches(entry, path, status):
    if entry.get("added_only") and status != "A":
        return False
    return any(fnmatch.fnmatch(path, p) for p in entry["paths"])


def wiki_line(body):
    """The value of the `Wiki:` line, ignoring text inside HTML comments."""
    body = re.sub(r"<!--.*?-->", "", body, flags=re.S)
    for line in body.splitlines():
        m = re.match(r"^\s*(?:[-*]\s*)?(?:\[.\]\s*)?wiki:\s*(.*?)\s*$", line, re.I)
        if m:
            return m.group(1)
    return None


def judge(value):
    """Returns an error text, or None when the line is acceptable."""
    if value is None:
        return "The description has no `Wiki:` line."
    if not value:
        return "The `Wiki:` line is empty."
    if WIKI_URL.match(value):
        return None
    m = NOT_NEEDED.match(value)
    if m and len(m.group(1).split()) >= 2:
        return None
    if value.lower().startswith("not needed"):
        return "`Wiki: not needed` needs a reason of a few words after it."
    return (
        "The `Wiki:` line must be a link to the wiki page you edited "
        "(https://github.com/WoggleSL/woggle/wiki/...) or `Wiki: not needed - reason`."
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--head", default="HEAD")
    ap.add_argument("--commit", help="check the changes of one commit instead")
    ap.add_argument("--body", default=os.environ.get("PR_BODY", ""))
    ap.add_argument("--labels", default=os.environ.get("PR_LABELS", "[]"))
    args = ap.parse_args()

    config = tomllib.loads((ROOT / ".github/wiki-map.toml").read_text())
    files = changed_files(args)

    hits = {}
    for entry in config["map"]:
        paths = sorted(p for s, p in files if matches(entry, p, s))
        if paths:
            hits[entry["name"]] = (entry, paths)

    if not hits:
        print("No files that the wiki documents were changed.")
        return 0

    pages = sorted({p for e, _ in hits.values() for p in e["pages"]})
    images = sorted({i for e, _ in hits.values() for i in e["images"]})
    report = ["Changed files that the wiki documents:", ""]
    for name, (entry, paths) in hits.items():
        report.append(f"- {name}: {', '.join(paths)}")
    report += ["", "Pages that probably need a look (and their no-, da-, sv- copies):"]
    report += [f"- {p}" for p in pages]
    if images:
        report += ["", "Screenshots in the wiki's images/ folder that may be out of date:"]
        report += [f"- {i}" for i in images]
    text = "\n".join(report)

    labels = json.loads(args.labels)
    if LABEL in labels:
        print(text)
        print(f"\nOK: label `{LABEL}` is set.")
        return 0
    problem = judge(wiki_line(args.body))
    if problem is None:
        print(text)
        print("\nOK: the description has a valid `Wiki:` line.")
        return 0

    fix = (
        "\nHow to fix: update the wiki pages above (https://github.com/WoggleSL/woggle/wiki), "
        "then add a line to the pull request description:\n"
        "  Wiki: https://github.com/WoggleSL/woggle/wiki/<Page>\n"
        "or, when nothing the wiki shows has changed:\n"
        "  Wiki: not needed - <reason>\n"
        f"A maintainer can also add the `{LABEL}` label."
    )
    print(text)
    print(f"\nFAIL: {problem}{fix}")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as f:
            f.write(f"### wiki\n{problem}\n\n```\n{text}\n```\n{fix}\n")
    return 1


sys.exit(main())
