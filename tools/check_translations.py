#!/usr/bin/env python3
"""Checks that Woggle's interface text exists in no, da, sv and en.

Run from anywhere: python3 tools/check_translations.py
"""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LANGS = ["no", "da", "sv", "en"]
errors = []


def err(msg):
    errors.append(msg)


STR = r'"(?:[^"\\]|\\.)*"'
TABLE = re.compile(r"let \w+: \[&[^;]*; 4\] = match")
ARM = re.compile(r'^\s*"(\w+)"\s*=>\s*\{?\s*\[(.*?)\]\s*\}?,?\s*$', re.S | re.M)


def rust_files():
    files = list((ROOT / "src").rglob("*.rs"))
    return files + list((ROOT / "data" / "src").rglob("*.rs"))


def check_tables():
    """Every text table (`let row: [&str; 4] = match ...`) is complete.

    Each arm needs four non-empty texts (no, da, sv, en) and a key may only
    appear once per table. Returns every key defined anywhere.
    """
    all_keys = set()
    for path in rust_files():
        source = path.read_text()
        rel = path.relative_to(ROOT)
        for start in (m.start() for m in TABLE.finditer(source)):
            body = source[start:]
            body = body[: body.index("\n    };")]
            keys = []
            for m in ARM.finditer(body):
                key, items = m.group(1), re.findall(STR, m.group(2))
                keys.append(key)
                if len(items) != len(LANGS):
                    err(f"{rel}: '{key}' has {len(items)} texts, "
                        f"needs {len(LANGS)}")
                    continue
                for lang, text in zip(LANGS, items):
                    if text.strip('"').strip() == "":
                        err(f"{rel}: '{key}' is empty in {lang}")
            for key in {k for k in keys if keys.count(k) > 1}:
                err(f"{rel}: '{key}' is defined more than once in one table")
            all_keys.update(keys)
    return all_keys


def check_used_keys(known):
    """Every key passed to t(...) is defined in some table."""
    use = re.compile(r'\bt\("(\w+)"\)|\btr\([^,()]+,\s*"(\w+)"\)'
                     r'|\btext\([^,()]+,\s*"(\w+)"\)')
    for path in rust_files():
        for m in use.finditer(path.read_text()):
            key = m.group(1) or m.group(2) or m.group(3)
            if key not in known:
                rel = path.relative_to(ROOT)
                err(f"{rel}: text key '{key}' is not defined in any table")


def shape_panel(path):
    panel = tomllib.loads(path.read_text())["context_menu"]["panel"]
    rows = [[len(cmds) for cmds in row.get("commands", [])]
            for row in panel.get("rows", [])]
    chips = [len(c.get("commands", [])) for c in panel.get("chips", [])]
    return rows, chips, len(panel.get("columns", []))


def check_panels():
    shapes = {}
    for lang in LANGS:
        path = ROOT / "scoutlink" / f"panel-{lang}.toml"
        if not path.exists():
            err(f"missing {path.relative_to(ROOT)}")
            continue
        shapes[lang] = shape_panel(path)
    base = shapes.get("no")
    for lang, shape in shapes.items():
        if base and shape != base:
            err(f"scoutlink/panel-{lang}.toml has a different layout than "
                "panel-no.toml (rows, chips, columns or command steps)")


def check_quick():
    data = tomllib.loads((ROOT / "scoutlink" / "quick.toml").read_text())
    shapes = {}
    counts = {}
    for lang in LANGS:
        if lang not in data:
            err(f"scoutlink/quick.toml has no [[{lang}]] categories")
            continue
        # The first category (conversation starters) is per language, the
        # rest must line up.
        shapes[lang] = [len(cat["items"]) for cat in data[lang]][1:]
        counts[lang] = len(data[lang])
    base = shapes.get("no")
    for lang, shape in shapes.items():
        if base and (shape != base or counts[lang] != counts["no"]):
            err(f"scoutlink/quick.toml [[{lang}]] has different categories or "
                "item counts than [[no]] (the first category may differ)")


def main():
    known = check_tables()
    check_used_keys(known)
    check_panels()
    check_quick()
    if errors:
        print("\n".join(errors))
        print(f"\n{len(errors)} translation problem(s)")
        sys.exit(1)
    print(f"ok: {len(known)} text keys, panels and quick chat match in "
          + ", ".join(LANGS))


main()
