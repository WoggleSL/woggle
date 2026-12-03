"""Small dependency-free SVG charts for the wiki Stats page.

Every chart is written twice, for GitHub's light and dark page backgrounds, and
the page picks one with <picture>. Colours: Woggle and "added" are blue, "removed"
is orange, Halloy (the reference) is neutral grey. Values are labelled on the
marks and every chart has a table next to it on the page.
"""

from html import escape

THEMES = {
    "light": {
        "surface": "#ffffff", "text": "#1f2328", "muted": "#59636e", "grid": "#d1d9e0",
        "blue": "#257de0", "orange": "#f47230", "grey": "#9aa4ae",
    },
    "dark": {
        "surface": "#0d1117", "text": "#e6edf3", "muted": "#9198a1", "grid": "#30363d",
        "blue": "#338ced", "orange": "#e76624", "grey": "#59636e",
    },
}
FONT = "-apple-system,BlinkMacSystemFont,'Segoe UI','Noto Sans',Helvetica,Arial,sans-serif"
W = 760


def fmt(n):
    return f"{n:,.0f}"


def nice_ticks(v, most=5):
    """Round tick values from 0 that cover v in at most `most` steps."""
    if v <= 0:
        return [0, 1]
    mag = 10 ** (len(str(int(v))) - 1) if v >= 1 else 1
    for m in (0.1, 1, 10):
        for base in (1, 2, 2.5, 5):
            step = base * mag * m
            n = -(-v // step)
            if n <= most:
                return [step * i for i in range(int(n) + 1)]
    return [0, v]


class Svg:
    def __init__(self, theme, height, title):
        self.t = THEMES[theme]
        self.h = height
        self.parts = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{height}" viewBox="0 0 {W} {height}" '
            f'font-family="{FONT}" font-size="12" role="img" aria-label="{escape(title)}">',
            f"<title>{escape(title)}</title>",
            f'<rect width="{W}" height="{height}" fill="{self.t["surface"]}"/>',
        ]

    def text(self, x, y, s, color="text", anchor="start", size=12, weight=400):
        self.parts.append(
            f'<text x="{x:.1f}" y="{y:.1f}" fill="{self.t[color]}" text-anchor="{anchor}" '
            f'font-size="{size}" font-weight="{weight}">{escape(str(s))}</text>'
        )

    def line(self, x1, y1, x2, y2, color="grid", width=1, dash=None):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        self.parts.append(
            f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{self.t[color]}" stroke-width="{width}"{d}/>'
        )

    def bar(self, x, y, w, h, color, tip, round_end=True):
        """Horizontal bar, 4px rounded at the data end, square at the baseline."""
        if w <= 0:
            return
        r = min(4, w / 2, h / 2) if round_end else 0
        p = (f"M{x:.1f},{y:.1f} h{w - r:.1f} a{r},{r} 0 0 1 {r},{r} v{h - 2 * r:.1f} "
             f"a{r},{r} 0 0 1 -{r},{r} h-{w - r:.1f} z")
        self.parts.append(f'<path d="{p}" fill="{self.t[color]}"><title>{escape(tip)}</title></path>')

    def legend(self, items, y=14):
        x = 0
        for label, color in items:
            self.parts.append(f'<rect x="{x}" y="{y - 9}" width="10" height="10" rx="2" fill="{self.t[color]}"/>')
            self.text(x + 15, y, label, "muted")
            x += 30 + len(label) * 6.4

    def done(self):
        return "\n".join(self.parts + ["</svg>"])


def hbars(theme, title, rows, series, label_w=220, row_h=26, value_fmt=fmt):
    """Horizontal bars. rows: [(label, [v1, v2, ...])]; series: [(name, colour)].
    One series: plain bars. Several: grouped bars with a legend on top."""
    top = 30 if len(series) > 1 else 8
    sub = len(series)
    bar_h = 14 if sub == 1 else 10
    group_h = max(row_h, sub * (bar_h + 2) + 8)
    height = top + len(rows) * group_h + 26
    s = Svg(theme, height, title)
    if sub > 1:
        s.legend(series)
    ticks = nice_ticks(max((v for _, vs in rows for v in vs), default=1))
    vmax = ticks[-1]
    x0, x1 = label_w, W - 70
    for tv in ticks:
        gx = x0 + (x1 - x0) * tv / vmax
        s.line(gx, top - 4, gx, height - 22)
        s.text(gx, height - 8, value_fmt(tv), "muted", "middle", 11)
    for r, (label, vals) in enumerate(rows):
        gy = top + r * group_h
        s.text(label_w - 10, gy + group_h / 2 + 4, label, "text", "end")
        for k, v in enumerate(vals):
            y = gy + (group_h - sub * (bar_h + 2)) / 2 + k * (bar_h + 2)
            w = (x1 - x0) * v / vmax
            s.bar(x0, y, w, bar_h, series[k][1], f"{label} · {series[k][0]}: {value_fmt(v)}")
            s.text(x0 + w + 6, y + bar_h - 2, value_fmt(v), "muted", "start", 11)
    s.line(x0, top - 4, x0, height - 22, "muted")
    return s.done()


def split_bar(theme, title, parts):
    """One 100 % bar split into parts [(label, value, colour)], 2px gap between fills."""
    total = sum(v for _, v, _ in parts) or 1
    height = 92
    s = Svg(theme, height, title)
    s.legend([(f"{label}: {v / total * 100:.1f} % ({fmt(v)} lines)", c) for label, v, c in parts])
    x, y, h = 0.0, 30, 26
    for k, (label, v, c) in enumerate(parts):
        w = (W - 2 * (len(parts) - 1)) * v / total
        s.bar(x, y, w, h, c, f"{label}: {fmt(v)} lines ({v / total * 100:.1f} %)", round_end=k == len(parts) - 1)
        x += w + 2
    s.text(0, 80, f"{fmt(total)} non-empty lines in total", "muted", "start", 11)
    return s.done()


def lines_chart(theme, title, xs, series, x_labels):
    """Line chart on one axis. xs: positions 0..1; series: [(name, colour, [values])]."""
    height = 300
    top, bottom, left, right = 30, height - 30, 60, W - 110
    s = Svg(theme, height, title)
    s.legend([(n, c) for n, c, _ in series])
    ticks = nice_ticks(max((v for _, _, vs in series for v in vs), default=1))
    vmax = ticks[-1]
    for tv in ticks:
        gy = bottom - (bottom - top) * tv / vmax
        s.line(left, gy, right, gy)
        s.text(left - 8, gy + 4, fmt(tv), "muted", "end", 11)
    for pos, label in x_labels:
        gx = left + (right - left) * pos
        s.line(gx, bottom, gx, bottom + 4, "muted")
        s.text(gx, bottom + 18, label, "muted", "middle", 11)
    s.line(left, bottom, right, bottom, "muted")
    for name, color, vals in series:
        pts = [(left + (right - left) * x, bottom - (bottom - top) * v / vmax) for x, v in zip(xs, vals)]
        d = " ".join(f"{'M' if i == 0 else 'L'}{x:.1f},{y:.1f}" for i, (x, y) in enumerate(pts))
        s.parts.append(f'<path d="{d}" fill="none" stroke="{s.t[color]}" stroke-width="2" stroke-linejoin="round"/>')
        lx, ly = pts[-1]
        s.parts.append(f'<circle cx="{lx:.1f}" cy="{ly:.1f}" r="4" fill="{s.t[color]}" stroke="{s.t["surface"]}" stroke-width="2"/>')
        s.text(lx + 8, ly + 4, f"{name}: {fmt(vals[-1])}", "text", "start", 11)
    return s.done()
