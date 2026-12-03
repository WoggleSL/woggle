#!/usr/bin/env python3
"""Helpers for .github/workflows/wiki-screenshots.yml.

  pick <event> <sha>
      Prints the scenes to retake, one per line. A manual run takes all of
      them; after a merge only those whose wiki image .github/wiki-map.toml
      links to a file the commit changed. Changes to the screenshot mode
      itself retake everything.

  shoot <scenes.txt> <woggle> <out dir> <wiki images dir> <changed.txt>
      Runs `woggle --screenshot` for each scene (on the current display),
      compares with the wiki copy and writes the image names that differ
      more than THRESHOLD to changed.txt.

Scene table: tools/wiki-scenes.toml. Locally:

    python3 .github/scripts/wiki-screenshots.py pick push HEAD
"""

import fnmatch
import os
import subprocess
import sys
from pathlib import Path

try:
    import tomllib
except ImportError:  # Python before 3.11 (Ubuntu 22.04 runners)
    import tomli as tomllib

ROOT = Path(__file__).resolve().parent.parent.parent
# Share of pixels that must differ before an image counts as changed. Clock
# times in the pictures change on every run and stay far below this.
THRESHOLD = 0.004
# A channel has to move more than this for a pixel to count as different.
PIXEL_DELTA = 24
EVERYTHING = [
    "tools/wiki-scenes.toml",
    "tools/testircd.py",
    "src/screenshot.rs",
    ".github/workflows/wiki-screenshots.yml",
    ".github/scripts/wiki-screenshots.py",
    "src/appearance/*",
    "src/appearance.rs",
    "data/src/appearance/*",
]


def scenes():
    table = tomllib.loads((ROOT / "tools" / "wiki-scenes.toml").read_text())
    return table["scene"]


def changed_files(sha):
    out = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", f"{sha}^", sha],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return out.stdout.split()


def pick(event, sha):
    every = scenes()
    if event == "workflow_dispatch":
        return [s["scene"] for s in every]
    files = changed_files(sha)
    if any(fnmatch.fnmatch(f, p) for f in files for p in EVERYTHING):
        return [s["scene"] for s in every]
    wanted = set()
    for entry in tomllib.loads((ROOT / ".github" / "wiki-map.toml").read_text())["map"]:
        if any(fnmatch.fnmatch(f, p) for f in files for p in entry["paths"]):
            wanted.update(entry.get("images", []))
    return [s["scene"] for s in every if s["image"] in wanted]


def differs(new, old):
    """True when the two pictures differ in more than THRESHOLD of their pixels."""
    from PIL import Image, ImageChops

    if not old.exists():
        return True
    a, b = Image.open(new).convert("RGB"), Image.open(old).convert("RGB")
    if a.size != b.size:
        return True
    diff = ImageChops.difference(a, b).convert("L").point(
        lambda v: 255 if v > PIXEL_DELTA else 0
    )
    share = sum(1 for v in diff.getdata() if v) / (a.size[0] * a.size[1])
    print(f"  {share:.4%} of the pixels differ")
    return share > THRESHOLD


def shoot(scene_file, woggle, out_dir, wiki_dir, changed_file):
    wanted = Path(scene_file).read_text().split()
    by_name = {s["scene"]: s for s in scenes()}
    out_dir, wiki_dir = Path(out_dir), Path(wiki_dir)
    changed, failed = [], []
    env = dict(os.environ, WOGGLE_TESTIRCD=str(ROOT / "tools" / "testircd.py"))
    for name in wanted:
        image = by_name[name]["image"]
        print(f"{name} -> {image}", flush=True)
        run = subprocess.run(
            [woggle, "--screenshot", name, "--out", str(out_dir / image)],
            env=env,
            timeout=150,
            check=False,
        )
        if run.returncode != 0:
            failed.append(name)
            continue
        if differs(out_dir / image, wiki_dir / image):
            changed.append(image)
    Path(changed_file).write_text("".join(f"{i}\n" for i in changed))
    if failed:
        sys.exit("scenes that failed: " + ", ".join(failed))


def main():
    mode, *args = sys.argv[1:]
    if mode == "pick":
        picked = pick(*args)
        if picked:
            print("\n".join(picked))
    elif mode == "shoot":
        shoot(*args)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
