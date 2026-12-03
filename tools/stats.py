"""Write stats.md and its charts: how Woggle differs from the Halloy release it is based on.

    python3 tools/stats.py <halloy checkout> [woggle checkout]

Counts non-empty lines in text source files (Rust, TOML, Markdown, Python, YAML, shell, ...)
in both trees, lines added/removed per file between them, who wrote the lines that are in
Woggle today (git blame, with lines that are still Halloy's own counted as Halloy), growth
over time and the biggest changes. Needs the full git history (fetch-depth: 0).

Writes stats.md and stats-charts/*.svg (a light and a dark version of every chart) in the
Woggle checkout. The page links the charts from the wiki's images/stats/ folder.
"""
import hashlib
import re
import subprocess
import sys
import tarfile
import tempfile
from collections import Counter, defaultdict
from datetime import datetime, timezone
from io import BytesIO
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stats_charts as charts  # noqa: E402

BASE_TAG = "2026.10"
REPO = "WoggleSL/woggle"
CHART_URL = f"https://raw.githubusercontent.com/wiki/{REPO}/images/stats"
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
SKIP_DIRS = {".git", "target", "node_modules", "stats-charts"}
SKIP_FILES = {"stats.md", "Cargo.lock"}
HALLOY = "Halloy"


def counted(rel: Path) -> bool:
    return rel.suffix in KINDS and not (set(rel.parts) & SKIP_DIRS) and rel.name not in SKIP_FILES


def files(root: Path):
    for p in root.rglob("*"):
        rel = p.relative_to(root)
        if p.is_file() and counted(rel):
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
    a = Counter(lines(base / rel)) if (base / rel).exists() else Counter()
    b = Counter(lines(head / rel)) if (head / rel).exists() else Counter()
    return sum((b - a).values()), sum((a - b).values())


def tree_diff(base: Path, head: Path):
    out = {}
    for rel in sorted(set(files(base)) | set(files(head))):
        a, r = diff(base, head, rel)
        if a or r:
            out[rel] = (a, r)
    return out


def pct(new, old):
    return f"{(new - old) / old * 100:+.1f} %" if old else "new"


def git(head: Path, *args) -> str:
    return subprocess.run(["git", *args], cwd=head, capture_output=True, text=True, check=True).stdout


def person(name: str, email: str) -> str:
    """A readable contributor name: the GitHub login when the email reveals it."""
    m = re.match(r"(?:\d+\+)?([^@]+)@users\.noreply\.github\.com$", email)
    if name.endswith("[bot]"):
        return name
    if m and m.group(1).lower() != name.lower():
        return f"{name} (@{m.group(1)})"
    return name


def blame_owners(base: Path, head: Path, head_files) -> Counter:
    """Lines in Woggle today per author; lines still identical to Halloy's count as Halloy."""
    owners = Counter()
    for rel in head_files:
        ours = lines(head / rel)
        theirs = Counter(lines(base / rel)) if (base / rel).exists() else Counter()
        if theirs and Counter(ours) == theirs:
            owners[HALLOY] += len(ours)
            continue
        out = git(head, "blame", "-w", "--line-porcelain", "HEAD", "--", str(rel))
        name = email = ""
        for row in out.splitlines():
            if row.startswith("author "):
                name = row[7:]
            elif row.startswith("author-mail "):
                email = row[12:].strip("<>")
            elif row.startswith("\t"):
                text = row[1:]
                if not text.strip():
                    continue
                if theirs[text] > 0:
                    theirs[text] -= 1
                    owners[HALLOY] += 1
                else:
                    owners[person(name, email)] += 1
    return owners


def history(base: Path, head: Path):
    """Commits oldest first: (sha, time, author, subject, added, removed). The first commit
    imported Halloy, so only its difference from the Halloy release counts."""
    log = git(head, "log", "--reverse", "--no-merges", "--numstat", "--format=\x1e%H\x1f%at\x1f%an\x1f%ae\x1f%s")
    commits = []
    for chunk in log.split("\x1e")[1:]:
        head_line, *rest = chunk.strip("\n").split("\n")
        sha, at, name, email, subject = head_line.split("\x1f")
        added = removed = 0
        for row in rest:
            parts = row.split("\t")
            if len(parts) == 3 and parts[0] != "-":
                path = parts[2].split(" => ")[-1].strip("{}")
                if counted(Path(path)):
                    added += int(parts[0])
                    removed += int(parts[1])
        commits.append([sha, int(at), person(name, email), subject, added, removed])
    if commits:
        root = commits[0][0]
        with tempfile.TemporaryDirectory() as tmp:
            data = subprocess.run(["git", "archive", root], cwd=head, capture_output=True, check=True).stdout
            with tarfile.open(fileobj=BytesIO(data)) as tar:
                tar.extractall(tmp, filter="data")
            d = tree_diff(base, Path(tmp))
        commits[0][4] = sum(a for a, _ in d.values())
        commits[0][5] = sum(r for _, r in d.values())
        commits[0][3] = f"First version on Halloy {BASE_TAG}"
    return commits


def area(rel: Path) -> str:
    p = rel.parts
    if len(p) > 3 and p[:2] == ("data", "src"):
        return "/".join(p[:3])
    if len(p) > 2 and p[0] == "src":
        return "/".join(p[:2])
    if p[:2] == ("data", "src"):
        return "data/src (top level)"
    if p[0] == "src":
        return "src (top level)"
    return p[0] if len(p) > 1 else "(repository root)"


def short(s: str, n: int = 44) -> str:
    return s if len(s) <= n else s[: n - 1].rstrip() + "…"


def write_chart(out_dir: Path, name: str, make, alt: str) -> str:
    """Writes name-light.svg and name-dark.svg; returns the <picture> markup."""
    tag = ""
    for theme in ("light", "dark"):
        svg = make(theme)
        (out_dir / f"{name}-{theme}.svg").write_text(svg, encoding="utf-8")
        tag += hashlib.sha1(svg.encode()).hexdigest()[:4]
    return (
        f'<picture><source media="(prefers-color-scheme: dark)" srcset="{CHART_URL}/{name}-dark.svg?v={tag}">'
        f'<img src="{CHART_URL}/{name}-light.svg?v={tag}" alt="{alt}" width="760"></picture>'
    )


def main():
    base = Path(sys.argv[1]).resolve()
    head = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else Path(__file__).resolve().parent.parent
    out_dir = head / "stats-charts"
    out_dir.mkdir(exist_ok=True)

    bk, bf = count(base)
    hk, hf = count(head)
    changed = tree_diff(base, head)
    added = sum(a for a, _ in changed.values())
    removed = sum(r for _, r in changed.values())
    tb, th = sum(bk.values()), sum(hk.values())
    rb, rh = bk.get("Rust", 0), hk.get("Rust", 0)
    commit = git(head, "rev-parse", "--short", "HEAD").strip()

    owners = blame_owners(base, head, sorted(hf))
    commits = history(base, head)
    halloy_lines = owners.pop(HALLOY, 0)
    woggle_lines = sum(owners.values())

    per_author = defaultdict(lambda: [0, 0, 0])  # commits, added, removed
    for _, _, who, _, a, r in commits:
        per_author[who][0] += 1
        per_author[who][1] += a
        per_author[who][2] += r

    areas = defaultdict(lambda: [0, 0])
    for rel, (a, r) in changed.items():
        areas[area(rel)][0] += a
        areas[area(rel)][1] += r
    top_areas = sorted(areas.items(), key=lambda kv: -(kv[1][0] + kv[1][1]))[:10]

    def label(c):
        m = re.search(r"\(#(\d+)\)\s*$", c[3])
        title = re.sub(r"\s*\(#\d+\)\s*$", "", c[3])
        return (f"#{m.group(1)} " if m else "") + short(title, 40)

    biggest = sorted(commits, key=lambda c: -(c[4] + c[5]))[:10]

    pics = {}
    pics["share"] = write_chart(
        out_dir, "share",
        lambda t: charts.split_bar(t, "How much of Woggle is still Halloy's code",
                                   [("Halloy's original lines", halloy_lines, "grey"),
                                    ("Written for Woggle", woggle_lines, "blue")]),
        f"{halloy_lines:,} lines are Halloy's original code, {woggle_lines:,} were written for Woggle")
    # Rust dwarfs everything else, so it is stated in the text and the chart shows the rest.
    langs = sorted((set(bk) | set(hk)) - {"Rust"}, key=lambda k: -(hk.get(k, 0) + bk.get(k, 0)))
    pics["languages"] = write_chart(
        out_dir, "languages",
        lambda t: charts.hbars(t, "Non-empty lines per language other than Rust, Halloy and Woggle",
                               [(k, [bk.get(k, 0), hk.get(k, 0)]) for k in langs],
                               [(f"Halloy {BASE_TAG}", "grey"), ("Woggle", "blue")], label_w=170),
        "Lines per language in Halloy and Woggle")
    people = owners.most_common()
    pics["contributors"] = write_chart(
        out_dir, "contributors",
        lambda t: charts.hbars(t, "Lines in Woggle today, by who wrote them", [(n, [v]) for n, v in people],
                               [("Lines", "blue")], label_w=220),
        "Lines in Woggle today by contributor")
    if commits:
        t0, t1 = commits[0][1], max(commits[-1][1], commits[0][1] + 1)
        xs, cum_a, cum_r, a_sum, r_sum = [], [], [], 0, 0
        for c in commits:
            a_sum += c[4]
            r_sum += c[5]
            xs.append((c[1] - t0) / (t1 - t0))
            cum_a.append(a_sum)
            cum_r.append(r_sum)
        days = []
        d = datetime.fromtimestamp(t0, timezone.utc).replace(hour=0, minute=0, second=0)
        while d.timestamp() <= t1:
            if d.timestamp() >= t0:
                days.append(((d.timestamp() - t0) / (t1 - t0), f"{d:%d %b}"))
            d = d.fromtimestamp(d.timestamp() + 86400, timezone.utc)
        step = max(1, len(days) // 8)
        pics["growth"] = write_chart(
            out_dir, "growth",
            lambda t: charts.lines_chart(t, "Lines added and removed since the fork, commit by commit", xs,
                                         [("Added", "blue", cum_a), ("Removed", "orange", cum_r)], days[::step]),
            "Lines added and removed over time")
    pics["biggest"] = write_chart(
        out_dir, "biggest",
        lambda t: charts.hbars(t, "Biggest changes", [(label(c), [c[4], c[5]]) for c in biggest],
                               [("Added", "blue"), ("Removed", "orange")], label_w=300),
        "The ten biggest changes by lines added and removed")
    pics["areas"] = write_chart(
        out_dir, "areas",
        lambda t: charts.hbars(t, "Most changed parts of the code compared with Halloy",
                               [(k, v) for k, v in top_areas], [("Added", "blue"), ("Removed", "orange")], label_w=200),
        "Most changed parts of the code")

    share = woggle_lines / (woggle_lines + halloy_lines) * 100 if woggle_lines + halloy_lines else 0
    out = [
        "# Woggle stats",
        "",
        f"Compared with [Halloy {BASE_TAG}](https://github.com/squidowl/halloy/tree/{BASE_TAG}). "
        "Counts are non-empty lines. This page is updated automatically on every push to `main`.",
        "",
        f"Updated {datetime.now(timezone.utc):%Y-%m-%d %H:%M} UTC, commit `{commit}`.",
        "",
        f"**{share:.1f} %** of Woggle's lines were written for Woggle · "
        f"**{added:,}** lines added and **{removed:,}** removed compared with Halloy · "
        f"**{len(changed)}** files changed ({len(set(hf) - set(bf))} new) · **{len(commits)}** commits",
        "",
        pics["share"],
        "",
        "## Halloy and Woggle by language",
        "",
        f"**Rust:** {rb:,} lines in Halloy, {rh:,} in Woggle ({pct(rh, rb)}). The other languages:",
        "",
        pics["languages"],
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
        "## Contributors",
        "",
        "Who wrote the lines that are in Woggle today (`git blame`). Lines that are still exactly "
        f"Halloy's are not counted here: that is **{halloy_lines:,}** lines by the Halloy authors. "
        "*Added* and *removed* count every change in every commit, including lines that were changed again later.",
        "",
        pics["contributors"],
        "",
        "| Contributor | Lines in Woggle today | Commits | Added | Removed |",
        "|---|---:|---:|---:|---:|",
    ]
    for who in sorted(set(owners) | set(per_author), key=lambda w: (-owners.get(w, 0), w)):
        c, a, r = per_author.get(who, (0, 0, 0))
        out.append(f"| {who} | {owners.get(who, 0):,} | {c} | {a:,} | {r:,} |")
    if "growth" in pics:
        out += ["", "## Growth", "", pics["growth"]]
    out += [
        "",
        "## Biggest changes",
        "",
        pics["biggest"],
        "",
        "| Change | Author | Date | Added | Removed |",
        "|---|---|---|---:|---:|",
    ]
    for c in biggest:
        m = re.search(r"\(#(\d+)\)\s*$", c[3])
        link = f"[{label(c)}](https://github.com/{REPO}/pull/{m.group(1)})" if m else f"{label(c)} (`{c[0][:7]}`)"
        out.append(f"| {link} | {c[2]} | {datetime.fromtimestamp(c[1], timezone.utc):%Y-%m-%d} | {c[4]:,} | {c[5]:,} |")
    out += [
        "",
        "## Most changed parts of the code",
        "",
        pics["areas"],
        "",
        "| Part | Added | Removed |",
        "|---|---:|---:|",
    ]
    for k, (a, r) in top_areas:
        out.append(f"| `{k}` | {a:,} | {r:,} |")
    out += [
        "",
        "## Most changed files",
        "",
        "| File | Added | Removed |",
        "|---|---:|---:|",
    ]
    for rel, (a, r) in sorted(changed.items(), key=lambda kv: -(kv[1][0] + kv[1][1]))[:15]:
        out.append(f"| `{rel}` | {a:,} | {r:,} |")
    (head / "stats.md").write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"total {tb} -> {th} ({pct(th, tb)}), rust {rb} -> {rh} ({pct(rh, rb)}), +{added} -{removed}, "
          f"woggle share {share:.1f} %, {len(commits)} commits")


if __name__ == "__main__":
    main()
