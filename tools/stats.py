"""Write stats.md and its charts: how Woggle differs from the Halloy release it is based on.

    python3 tools/stats.py <halloy checkout> [woggle checkout]

Counts non-empty lines in text source files (Rust, TOML, Markdown, Python, YAML, shell, ...)
in both trees, lines added/removed per file between them, who wrote the lines that are in
Woggle today (git blame, with lines that are still Halloy's own counted as Halloy), growth
over time and the biggest changes. Needs the full git history (fetch-depth: 0).

Writes stats.md (English), stats-no.md, stats-da.md, stats-sv.md and stats-charts/*.svg (a light
and a dark version of every chart) in the Woggle checkout. The pages link the charts from the
wiki's images/stats/ folder; all four languages share the same charts.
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
SKIP_FILES = {"stats.md", "stats-no.md", "stats-da.md", "stats-sv.md", "Cargo.lock"}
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


def num(n, lang: str) -> str:
    """A whole number with the thousands separator of the page language."""
    return f"{n:,}".replace(",", TEXT[lang]["thousands"])


def dec(x, lang: str, sign: bool = False) -> str:
    s = f"{x:+,.1f}" if sign else f"{x:,.1f}"
    if lang == "en":
        return s
    return s.replace(",", "\x00").replace(".", ",").replace("\x00", TEXT[lang]["thousands"])


def pct(new, old, lang: str) -> str:
    return f"{dec((new - old) / old * 100, lang, sign=True)} %" if old else TEXT[lang]["new"]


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


def write_chart(out_dir: Path, name: str, make) -> str:
    """Writes name-light.svg and name-dark.svg; returns a tag that changes with the content."""
    tag = ""
    for theme in ("light", "dark"):
        svg = make(theme)
        (out_dir / f"{name}-{theme}.svg").write_text(svg, encoding="utf-8")
        tag += hashlib.sha1(svg.encode()).hexdigest()[:4]
    return tag


def picture(name: str, tag: str, alt: str) -> str:
    return (
        f'<picture><source media="(prefers-color-scheme: dark)" srcset="{CHART_URL}/{name}-dark.svg?v={tag}">'
        f'<img src="{CHART_URL}/{name}-light.svg?v={tag}" alt="{alt}" width="760"></picture>'
    )


# Page text per wiki language. The English page is Stats, the others no-Stats, da-Stats and
# sv-Stats. The charts are shared, so their own labels stay in English.
TEXT = {
    "en": {
        "thousands": ",",
        "new": "new",
        "title": "# Woggle stats",
        "notice": None,
        "intro": "Compared with [Halloy {base}](https://github.com/squidowl/halloy/tree/{base}). "
                 "Counts are non-empty lines. This page is updated automatically on every push to `main`.",
        "updated": "Updated {time} UTC, commit `{commit}`.",
        "summary": "**{share} %** of Woggle's lines were written for Woggle · **{added}** lines added and "
                   "**{removed}** removed compared with Halloy · **{files}** files changed ({new} new) · "
                   "**{commits}** commits",
        "alt_share": "{halloy} lines are Halloy's original code, {woggle} were written for Woggle",
        "h_lang": "## Halloy and Woggle by language",
        "rust": "**Rust:** {rb} lines in Halloy, {rh} in Woggle ({pct}). The other languages:",
        "alt_languages": "Lines per language in Halloy and Woggle",
        "lang_head": "| | Halloy | Woggle | Change |",
        "all_lines": "**All counted lines**",
        "kinds": {},
        "h_contrib": "## Contributors",
        "contrib": "Who wrote the lines that are in Woggle today (`git blame`). Lines that are still exactly "
                   "Halloy's are not counted here: that is **{halloy}** lines by the Halloy authors. "
                   "*Added* and *removed* count every change in every commit, including lines that were "
                   "changed again later.",
        "alt_contributors": "Lines in Woggle today by contributor",
        "contrib_head": "| Contributor | Lines in Woggle today | Commits | Added | Removed |",
        "h_growth": "## Growth",
        "alt_growth": "Lines added and removed over time",
        "h_biggest": "## Biggest changes",
        "alt_biggest": "The ten biggest changes by lines added and removed",
        "biggest_head": "| Change | Author | Date | Added | Removed |",
        "h_areas": "## Most changed parts of the code",
        "alt_areas": "Most changed parts of the code",
        "areas_head": "| Part | Added | Removed |",
        "areas": {},
        "h_files": "## Most changed files",
        "files_head": "| File | Added | Removed |",
    },
    "no": {
        "thousands": "\u00a0",
        "new": "ny",
        "title": "# Woggle-statistikk",
        "notice": "Denne siden er en oversettelse og lages automatisk. Hjelp til å forbedre teksten: "
                  "[rediger tools/stats.py på GitHub](https://github.com/WoggleSL/woggle/blob/main/tools/stats.py)",
        "intro": "Sammenlignet med [Halloy {base}](https://github.com/squidowl/halloy/tree/{base}). "
                 "Tallene er linjer som ikke er tomme. Siden oppdateres automatisk ved hver push til `main`.",
        "updated": "Oppdatert {time} UTC, commit `{commit}`.",
        "summary": "**{share} %** av linjene i Woggle er skrevet for Woggle · **{added}** linjer lagt til og "
                   "**{removed}** fjernet sammenlignet med Halloy · **{files}** filer endret ({new} nye) · "
                   "**{commits}** commits",
        "alt_share": "{halloy} linjer er Halloys opprinnelige kode, {woggle} er skrevet for Woggle",
        "h_lang": "## Halloy og Woggle etter språk",
        "rust": "**Rust:** {rb} linjer i Halloy, {rh} i Woggle ({pct}). De andre språkene:",
        "alt_languages": "Linjer per språk i Halloy og Woggle",
        "lang_head": "| | Halloy | Woggle | Endring |",
        "all_lines": "**Alle telte linjer**",
        "kinds": {"Text (flag lists etc.)": "Tekst (flagglister osv.)"},
        "h_contrib": "## Bidragsytere",
        "contrib": "Hvem som skrev linjene som er i Woggle i dag (`git blame`). Linjer som fortsatt er "
                   "nøyaktig som i Halloy telles ikke her: det er **{halloy}** linjer fra Halloy-forfatterne. "
                   "*Lagt til* og *fjernet* teller hver endring i hver commit, også linjer som ble endret "
                   "igjen senere.",
        "alt_contributors": "Linjer i Woggle i dag per bidragsyter",
        "contrib_head": "| Bidragsyter | Linjer i Woggle i dag | Commits | Lagt til | Fjernet |",
        "h_growth": "## Vekst",
        "alt_growth": "Linjer lagt til og fjernet over tid",
        "h_biggest": "## Største endringer",
        "alt_biggest": "De ti største endringene etter linjer lagt til og fjernet",
        "biggest_head": "| Endring | Forfatter | Dato | Lagt til | Fjernet |",
        "h_areas": "## Mest endrede deler av koden",
        "alt_areas": "Mest endrede deler av koden",
        "areas_head": "| Del | Lagt til | Fjernet |",
        "areas": {"data/src (top level)": "data/src (øverste nivå)", "src (top level)": "src (øverste nivå)",
                  "(repository root)": "(roten av repoet)"},
        "h_files": "## Mest endrede filer",
        "files_head": "| Fil | Lagt til | Fjernet |",
    },
    "da": {
        "thousands": ".",
        "new": "ny",
        "title": "# Woggle-statistik",
        "notice": "Denne side er en oversættelse og laves automatisk. Hjælp med at forbedre teksten: "
                  "[rediger tools/stats.py på GitHub](https://github.com/WoggleSL/woggle/blob/main/tools/stats.py)",
        "intro": "Sammenlignet med [Halloy {base}](https://github.com/squidowl/halloy/tree/{base}). "
                 "Tallene er linjer, der ikke er tomme. Siden opdateres automatisk ved hvert push til `main`.",
        "updated": "Opdateret {time} UTC, commit `{commit}`.",
        "summary": "**{share} %** af linjerne i Woggle er skrevet til Woggle · **{added}** linjer tilføjet og "
                   "**{removed}** fjernet i forhold til Halloy · **{files}** filer ændret ({new} nye) · "
                   "**{commits}** commits",
        "alt_share": "{halloy} linjer er Halloys oprindelige kode, {woggle} er skrevet til Woggle",
        "h_lang": "## Halloy og Woggle efter sprog",
        "rust": "**Rust:** {rb} linjer i Halloy, {rh} i Woggle ({pct}). De andre sprog:",
        "alt_languages": "Linjer pr. sprog i Halloy og Woggle",
        "lang_head": "| | Halloy | Woggle | Ændring |",
        "all_lines": "**Alle talte linjer**",
        "kinds": {"Text (flag lists etc.)": "Tekst (flaglister osv.)"},
        "h_contrib": "## Bidragydere",
        "contrib": "Hvem der skrev de linjer, der er i Woggle i dag (`git blame`). Linjer, der stadig er "
                   "præcis som i Halloy, tælles ikke med her: det er **{halloy}** linjer fra Halloy-forfatterne. "
                   "*Tilføjet* og *fjernet* tæller hver ændring i hver commit, også linjer, der senere blev "
                   "ændret igen.",
        "alt_contributors": "Linjer i Woggle i dag pr. bidragyder",
        "contrib_head": "| Bidragyder | Linjer i Woggle i dag | Commits | Tilføjet | Fjernet |",
        "h_growth": "## Vækst",
        "alt_growth": "Linjer tilføjet og fjernet over tid",
        "h_biggest": "## Største ændringer",
        "alt_biggest": "De ti største ændringer efter linjer tilføjet og fjernet",
        "biggest_head": "| Ændring | Forfatter | Dato | Tilføjet | Fjernet |",
        "h_areas": "## Mest ændrede dele af koden",
        "alt_areas": "Mest ændrede dele af koden",
        "areas_head": "| Del | Tilføjet | Fjernet |",
        "areas": {"data/src (top level)": "data/src (øverste niveau)", "src (top level)": "src (øverste niveau)",
                  "(repository root)": "(roden af repoet)"},
        "h_files": "## Mest ændrede filer",
        "files_head": "| Fil | Tilføjet | Fjernet |",
    },
    "sv": {
        "thousands": "\u00a0",
        "new": "ny",
        "title": "# Woggle-statistik",
        "notice": "Den här sidan är en översättning och skapas automatiskt. Hjälp till att förbättra texten: "
                  "[redigera tools/stats.py på GitHub](https://github.com/WoggleSL/woggle/blob/main/tools/stats.py)",
        "intro": "Jämfört med [Halloy {base}](https://github.com/squidowl/halloy/tree/{base}). "
                 "Siffrorna är rader som inte är tomma. Sidan uppdateras automatiskt vid varje push till `main`.",
        "updated": "Uppdaterad {time} UTC, commit `{commit}`.",
        "summary": "**{share} %** av raderna i Woggle är skrivna för Woggle · **{added}** rader tillagda och "
                   "**{removed}** borttagna jämfört med Halloy · **{files}** filer ändrade ({new} nya) · "
                   "**{commits}** commits",
        "alt_share": "{halloy} rader är Halloys ursprungliga kod, {woggle} är skrivna för Woggle",
        "h_lang": "## Halloy och Woggle per språk",
        "rust": "**Rust:** {rb} rader i Halloy, {rh} i Woggle ({pct}). De andra språken:",
        "alt_languages": "Rader per språk i Halloy och Woggle",
        "lang_head": "| | Halloy | Woggle | Ändring |",
        "all_lines": "**Alla räknade rader**",
        "kinds": {"Text (flag lists etc.)": "Text (flagglistor m.m.)"},
        "h_contrib": "## Bidragsgivare",
        "contrib": "Vem som skrev raderna som finns i Woggle i dag (`git blame`). Rader som fortfarande är "
                   "exakt som i Halloy räknas inte här: det är **{halloy}** rader från Halloys författare. "
                   "*Tillagda* och *borttagna* räknar varje ändring i varje commit, även rader som ändrades "
                   "igen senare.",
        "alt_contributors": "Rader i Woggle i dag per bidragsgivare",
        "contrib_head": "| Bidragsgivare | Rader i Woggle i dag | Commits | Tillagda | Borttagna |",
        "h_growth": "## Tillväxt",
        "alt_growth": "Rader tillagda och borttagna över tid",
        "h_biggest": "## Största ändringarna",
        "alt_biggest": "De tio största ändringarna efter tillagda och borttagna rader",
        "biggest_head": "| Ändring | Författare | Datum | Tillagda | Borttagna |",
        "h_areas": "## Mest ändrade delar av koden",
        "alt_areas": "Mest ändrade delar av koden",
        "areas_head": "| Del | Tillagda | Borttagna |",
        "areas": {"data/src (top level)": "data/src (översta nivån)", "src (top level)": "src (översta nivån)",
                  "(repository root)": "(repots rot)"},
        "h_files": "## Mest ändrade filer",
        "files_head": "| Fil | Tillagda | Borttagna |",
    },
}


def render(lang: str, d: dict) -> str:
    T = TEXT[lang]
    n = lambda v: num(v, lang)  # noqa: E731
    pics = d["pics"]
    bk, hk = d["bk"], d["hk"]
    owners, per_author = d["owners"], d["per_author"]
    out = [T["title"], ""]
    if T["notice"]:
        out += [T["notice"], ""]
    out += [
        T["intro"].format(base=BASE_TAG),
        "",
        T["updated"].format(time=f"{d['updated']:%Y-%m-%d %H:%M}", commit=d["commit"]),
        "",
        T["summary"].format(share=dec(d["share"], lang), added=n(d["added"]), removed=n(d["removed"]),
                            files=n(len(d["changed"])), new=n(d["new_files"]), commits=n(len(d["commits"]))),
        "",
        picture("share", pics["share"],
                T["alt_share"].format(halloy=n(d["halloy_lines"]), woggle=n(sum(owners.values())))),
        "",
        T["h_lang"],
        "",
        T["rust"].format(rb=n(d["rb"]), rh=n(d["rh"]), pct=pct(d["rh"], d["rb"], lang)),
        "",
        picture("languages", pics["languages"], T["alt_languages"]),
        "",
        T["lang_head"],
        "|---|---:|---:|---:|",
        f"| {T['all_lines']} | {n(d['tb'])} | {n(d['th'])} | {pct(d['th'], d['tb'], lang)} |",
        f"| **Rust** | {n(d['rb'])} | {n(d['rh'])} | {pct(d['rh'], d['rb'], lang)} |",
    ]
    for kind in sorted(set(bk) | set(hk)):
        if kind != "Rust":
            out.append(f"| {T['kinds'].get(kind, kind)} | {n(bk.get(kind, 0))} | {n(hk.get(kind, 0))} | "
                       f"{pct(hk.get(kind, 0), bk.get(kind, 0), lang)} |")
    out += [
        "",
        T["h_contrib"],
        "",
        T["contrib"].format(halloy=n(d["halloy_lines"])),
        "",
        picture("contributors", pics["contributors"], T["alt_contributors"]),
        "",
        T["contrib_head"],
        "|---|---:|---:|---:|---:|",
    ]
    for who in sorted(set(owners) | set(per_author), key=lambda w: (-owners.get(w, 0), w)):
        c, a, r = per_author.get(who, (0, 0, 0))
        out.append(f"| {who} | {n(owners.get(who, 0))} | {n(c)} | {n(a)} | {n(r)} |")
    if "growth" in pics:
        out += ["", T["h_growth"], "", picture("growth", pics["growth"], T["alt_growth"])]
    out += [
        "",
        T["h_biggest"],
        "",
        picture("biggest", pics["biggest"], T["alt_biggest"]),
        "",
        T["biggest_head"],
        "|---|---|---|---:|---:|",
    ]
    label = d["label"]
    for c in d["biggest"]:
        m = re.search(r"\(#(\d+)\)\s*$", c[3])
        link = f"[{label(c)}](https://github.com/{REPO}/pull/{m.group(1)})" if m else f"{label(c)} (`{c[0][:7]}`)"
        out.append(f"| {link} | {c[2]} | {datetime.fromtimestamp(c[1], timezone.utc):%Y-%m-%d} | "
                   f"{n(c[4])} | {n(c[5])} |")
    out += [
        "",
        T["h_areas"],
        "",
        picture("areas", pics["areas"], T["alt_areas"]),
        "",
        T["areas_head"],
        "|---|---:|---:|",
    ]
    for k, (a, r) in d["top_areas"]:
        out.append(f"| `{T['areas'].get(k, k)}` | {n(a)} | {n(r)} |")
    out += [
        "",
        T["h_files"],
        "",
        T["files_head"],
        "|---|---:|---:|",
    ]
    for rel, (a, r) in sorted(d["changed"].items(), key=lambda kv: -(kv[1][0] + kv[1][1]))[:15]:
        out.append(f"| `{rel}` | {n(a)} | {n(r)} |")
    return "\n".join(out) + "\n"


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
                                    ("Written for Woggle", woggle_lines, "blue")]))
    # Rust dwarfs everything else, so it is stated in the text and the chart shows the rest.
    langs = sorted((set(bk) | set(hk)) - {"Rust"}, key=lambda k: -(hk.get(k, 0) + bk.get(k, 0)))
    pics["languages"] = write_chart(
        out_dir, "languages",
        lambda t: charts.hbars(t, "Non-empty lines per language other than Rust, Halloy and Woggle",
                               [(k, [bk.get(k, 0), hk.get(k, 0)]) for k in langs],
                               [(f"Halloy {BASE_TAG}", "grey"), ("Woggle", "blue")], label_w=170))
    people = owners.most_common()
    pics["contributors"] = write_chart(
        out_dir, "contributors",
        lambda t: charts.hbars(t, "Lines in Woggle today, by who wrote them", [(n, [v]) for n, v in people],
                               [("Lines", "blue")], label_w=220))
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
                                         [("Added", "blue", cum_a), ("Removed", "orange", cum_r)], days[::step]))
    pics["biggest"] = write_chart(
        out_dir, "biggest",
        lambda t: charts.hbars(t, "Biggest changes", [(label(c), [c[4], c[5]]) for c in biggest],
                               [("Added", "blue"), ("Removed", "orange")], label_w=300))
    pics["areas"] = write_chart(
        out_dir, "areas",
        lambda t: charts.hbars(t, "Most changed parts of the code compared with Halloy",
                               [(k, v) for k, v in top_areas], [("Added", "blue"), ("Removed", "orange")], label_w=200))

    share = woggle_lines / (woggle_lines + halloy_lines) * 100 if woggle_lines + halloy_lines else 0
    data = dict(
        commit=commit, share=share, added=added, removed=removed, changed=changed, new_files=len(set(hf) - set(bf)),
        commits=commits, bk=bk, hk=hk, tb=tb, th=th, rb=rb, rh=rh, halloy_lines=halloy_lines, owners=owners,
        per_author=per_author, biggest=biggest, label=label, top_areas=top_areas, pics=pics,
        updated=datetime.now(timezone.utc),
    )
    for lang in TEXT:
        name = "stats.md" if lang == "en" else f"stats-{lang}.md"
        (head / name).write_text(render(lang, data), encoding="utf-8")
    print(f"total {tb} -> {th} ({pct(th, tb, 'en')}), rust {rb} -> {rh} ({pct(rh, rb, 'en')}), +{added} -{removed}, "
          f"woggle share {share:.1f} %, {len(commits)} commits")


if __name__ == "__main__":
    main()
