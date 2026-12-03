#!/usr/bin/env python3
"""Lists wiki screenshots older than the last change to the code they show.

Run in a checkout of this repository with the wiki cloned next to it:

    python3 .github/scripts/wiki-stale.py <path to the woggle.wiki clone> [issue-body-file]

Prints a Markdown report. With a second argument the report is also written to
that file, for the weekly workflow to put in the issue.
"""

import subprocess
import sys
import tomllib
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def last_commit(repo, *paths):
    """(unix time, short hash, subject) of the newest commit touching paths."""
    out = subprocess.run(
        ["git", "log", "-1", "--format=%ct %h %s", "--", *paths],
        cwd=repo, capture_output=True, text=True, check=False,
    ).stdout.strip()
    if not out:
        return None
    ts, short, subject = out.split(" ", 2)
    return int(ts), short, subject


def day(ts):
    return datetime.fromtimestamp(ts, timezone.utc).strftime("%Y-%m-%d")


def main():
    wiki = Path(sys.argv[1])
    config = tomllib.loads((ROOT / ".github/wiki-map.toml").read_text())
    stale = {}
    for entry in config["map"]:
        if entry.get("added_only") or not entry["images"]:
            continue
        source = last_commit(ROOT, *entry["paths"])
        if not source:
            continue
        for image in entry["images"]:
            shot = last_commit(wiki, f"images/{image}")
            if shot is None:
                stale.setdefault(image, []).append((entry["name"], source, None))
            elif shot[0] < source[0]:
                stale.setdefault(image, []).append((entry["name"], source, shot))

    lines = [
        "Screenshots in the wiki's `images/` folder that are older than the last "
        "change to the code they show. Updated weekly by the `Wiki` workflow.",
        "",
    ]
    if not stale:
        lines.append("Nothing is out of date right now.")
    else:
        lines += ["| Screenshot | Last updated | Code changed | Source |", "| --- | --- | --- | --- |"]
        for image in sorted(stale):
            # The newest source change decides how stale the screenshot is.
            name, source, shot = max(stale[image], key=lambda r: r[1][0])
            when = day(shot[0]) if shot else "never"
            lines.append(f"| `{image}` | {when} | {day(source[0])} | {name}: {source[1]} {source[2]} |")
        lines += ["", "Retake the screenshot, or if the change was not visible, leave it: the next change to the code will list it again."]
    text = "\n".join(lines)
    print(text)
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(text + "\n")
    return len(stale)


main()
