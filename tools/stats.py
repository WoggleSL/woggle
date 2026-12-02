"""Write stats.md: how much Woggle has grown compared with the Halloy release it is based on.

    python3 tools/stats.py <halloy checkout> [woggle checkout]

Counts non-empty lines in text source files (Rust, TOML, Markdown, Python, YAML, shell, ...)
in both trees, and lines added/removed per file between them.
"""
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

BASE_TAG = "2026.10"
KINDS = {
    ".rs": "Rust",
    ".toml": "TOML",
    ".md": "Markdown",
    ".py": "Python",
    ".yml": "YAML",
    ".yaml": "YAML",
    ".sh": "Shell",
    ".txt": "Text (flag lists etc.)",
    ".svg": "SVG",
}
SKIP_DIRS = {".git", "target", "node_modules"}
SKIP_FILES = {"stats.md", "Cargo.lock"}


def files(root: Path):
    for p in root.rglob("*"):
        rel = p.relative_to(root)
        if p.is_file() and p.suffix in KINDS and not (set(rel.parts) & SKIP_DIRS) and rel.name not in SKIP_FILES:
            yield rel


def lines(path: Path) -> list[str]:
    try:
        return [l for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]
    except (UnicodeDecodeError, OSError):
        return []


def count(root: Path):
    per_kind, per_file = {}, {}
    for rel in files(root):
        n = len(lines(root / rel))
        per_file[rel] = n
        kind = KINDS[rel.suffix]
        per_kind[kind] = per_kind.get(kind, 0) + n
    return per_kind, per_file


def diff(base: Path, head: Path, rel: Path):
    """Added/removed non-empty lines for one file (multiset difference)."""
    from collections import Counter
    a = Counter(lines(base / rel)) if (base / rel).exists() else Counter()
    b = Counter(lines(head / rel)) if (head / rel).exists() else Counter()
    return sum((b - a).values()), sum((a - b).values())


def pct(new, old):
    return f"{(new - old) / old * 100:+.1f} %" if old else "new"


def main():
    base = Path(sys.argv[1])
    head = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parent.parent
    bk, bf = count(base)
    hk, hf = count(head)
    added = removed = 0
    changed = []
    for rel in sorted(set(bf) | set(hf)):
        a, r = diff(base, head, rel)
        if a or r:
            added += a
            removed += r
            changed.append((a + r, a, r, rel))
    tb, th = sum(bk.values()), sum(hk.values())
    rb, rh = bk.get("Rust", 0), hk.get("Rust", 0)
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=head, capture_output=True, text=True).stdout.strip()

    out = [
        "# Woggle stats",
        "",
        f"Compared with [Halloy {BASE_TAG}](https://github.com/squidowl/halloy/tree/{BASE_TAG}). "
        "Counts are non-empty lines. This page is updated automatically on every push to `main`.",
        "",
        f"Updated {datetime.now(timezone.utc):%Y-%m-%d %H:%M} UTC, commit `{commit}`.",
        "",
        "| | Halloy | Woggle | Change |",
        "|---|---:|---:|---:|",
        f"| **All counted lines** | {tb:,} | {th:,} | {pct(th, tb)} |",
        f"| **Rust** | {rb:,} | {rh:,} | {pct(rh, rb)} |",
    ]
    for kind in sorted(set(bk) | set(hk)):
        if kind != "Rust":
            out.append(f"| {kind} | {bk.get(kind, 0):,} | {hk.get(kind, 0):,} | {pct(hk.get(kind, 0), bk.get(kind, 0))} |")
    out += [
        "",
        f"Lines added: **{added:,}** · lines removed: **{removed:,}** · files changed: **{len(changed)}** "
        f"(new files: {len(set(hf) - set(bf))}).",
        "",
        "## Most changed files",
        "",
        "| File | Added | Removed |",
        "|---|---:|---:|",
    ]
    for _, a, r, rel in sorted(changed, reverse=True)[:15]:
        out.append(f"| `{rel}` | {a:,} | {r:,} |")
    (head / "stats.md").write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"total {tb} -> {th} ({pct(th, tb)}), rust {rb} -> {rh} ({pct(rh, rb)}), +{added} -{removed}")


if __name__ == "__main__":
    main()
