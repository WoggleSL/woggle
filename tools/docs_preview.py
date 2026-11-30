"""Live preview of Woggle's Markdown files on port 6769 (localhost + Tailscale).

Lists the Markdown files in the repo root (README.md first, including
local, uncommitted plans; upstream Halloy files are skipped). Pages refresh by themselves when a
file changes. Markdown is rendered in the browser with marked.
"""
import html
import os
import json
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
PORT = 6769
# Extra folder with design candidates (logos etc.) shown on the review page.
CANDIDATES = Path(os.environ.get("WOGGLE_REVIEW_DIR", "") or ROOT / "docs" / "candidates")
ICONS = ["scoutlink-cog.svg", "scoutlink-bolt.svg", "woggle-logs.svg", "woggle-menu.svg", "woggle-badge.svg", "woggle-flag.svg", "woggle-shield.svg"]


def files():
    found = sorted(ROOT.glob("*.md"), key=lambda f: (f.name != "README.md", f.name.lower()))
    skip = {"CHANGELOG.md", "CODE_SIGNING_POLICY.md", "PRIVACY.md", "SECURITY.md"}
    return [f for f in found if f.name not in skip]


def rel(path):
    return path.relative_to(ROOT).as_posix()


STYLE = """
:root{--navy:#0b2a4a;--deep:#071c33;--panel:#10355c;--yellow:#ffcc00;--lime:#99cc00;--magenta:#cc0066;--text:#eef3f8;--muted:#a9bdd3}
*{box-sizing:border-box}body{margin:0;background:var(--deep);color:var(--text);font:16px/1.6 Verdana,"DejaVu Sans",sans-serif}
header{background:var(--navy);border-bottom:3px solid var(--yellow);padding:12px 20px;display:flex;gap:16px;align-items:center;flex-wrap:wrap}
header b{color:var(--yellow);font-size:18px}header a{color:var(--text);text-decoration:none;padding:4px 10px;border-radius:6px;font-size:14px}
header a.on,header a:hover{background:var(--panel);color:var(--yellow)}
main{max-width:860px;margin:0 auto;padding:24px 20px 60px}
main a{color:var(--lime)}h1,h2,h3{color:var(--yellow);line-height:1.25}h2{border-bottom:1px solid var(--panel);padding-bottom:4px}
code{background:var(--panel);padding:1px 5px;border-radius:4px;font-size:.9em}pre{background:var(--navy);padding:12px;border-radius:8px;overflow:auto}pre code{background:none;padding:0}
table{border-collapse:collapse;width:100%;margin:12px 0;display:block;overflow:auto}th,td{border:1px solid var(--panel);padding:6px 10px;text-align:left;vertical-align:top}th{background:var(--navy);color:var(--yellow)}
blockquote{margin:12px 0;padding:8px 14px;border-left:4px solid var(--magenta);background:var(--navy);border-radius:0 8px 8px 0}
img{max-width:100%;border-radius:8px}.local{color:var(--magenta);font-size:12px;margin-left:4px}
"""


def tracked():
    r = subprocess.run(["git", "ls-files", "*.md", "docs"], cwd=ROOT, capture_output=True, text=True)
    return set(r.stdout.split())


def page(current):
    known = tracked()
    nav = '<a class="{}" href="/_review">Review</a>'.format("on" if current == "review" else "")
    nav += "".join(
        f'<a class="{"on" if f == current else ""}" href="/{html.escape(rel(f))}">{html.escape(rel(f))}'
        + ("" if rel(f) in known else '<span class="local">lokal</span>')
        + "</a>"
        for f in files()
    )
    if current == "review":
        return review_page(nav)
    source = json.dumps(current.read_text(encoding="utf-8")) if current else '"Ingen filer."'
    stamp = current.stat().st_mtime if current else 0
    return f"""<!doctype html><html lang="no"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Woggle docs</title>
<style>{STYLE}</style></head><body><header><b>Woggle docs</b>{nav}</header><main id="doc"></main>
<script src="https://cdn.jsdelivr.net/npm/marked@12.0.2/marked.min.js"></script>
<script>
document.getElementById('doc').innerHTML = marked.parse({source});
const stamp = {stamp};
setInterval(async () => {{
  try {{
    const r = await fetch('/_mtime?f=' + encodeURIComponent(location.pathname.slice(1)));
    if ((await r.text()) !== String(stamp)) location.reload();
  }} catch (e) {{}}
}}, 2000);
</script></body></html>"""


def review_page(nav):
    def tile(src, label, size):
        return (f'<figure><div class="tile" style="width:{size + 24}px;height:{size + 24}px">'
                f'<img src="{src}" width="{size}" height="{size}"></div><figcaption>{html.escape(label)}</figcaption></figure>')

    logo = tile("/assets/woggle-logo.svg", "current app logo", 160) + tile("/assets/woggle-logo.svg", "32 px", 32) + tile("/assets/woggle-logo.svg", "16 px", 16)
    cands = "".join(tile(f"/_cand/{f.name}", f.stem, 120) for f in sorted(CANDIDATES.glob("*.svg")) if len(f.stem) <= 3)
    icons = "".join(tile(f"/assets/{name}", f"{name} · 22 px", 22) + tile(f"/assets/{name}", "88 px", 88) for name in ICONS)
    shots = "".join(
        f'<figure><img class="shot" src="/{rel(f)}"><figcaption>{html.escape(f.name)}</figcaption></figure>'
        for f in sorted((ROOT / "docs" / "images").glob("*.png"))
    ) or "<p>No screenshots yet.</p>"
    stamp = max([f.stat().st_mtime for f in list(CANDIDATES.glob("*.svg")) + [ROOT / "assets" / n for n in ICONS] if f.exists()] or [0])
    return f"""<!doctype html><html lang="no"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Woggle review</title>
<style>{STYLE}
.row{{display:flex;flex-wrap:wrap;gap:14px;align-items:flex-end}}figure{{margin:0;text-align:center}}
figcaption{{font-size:12px;color:var(--muted);margin-top:4px}}
.tile{{background:#131a26;border-radius:10px;display:flex;align-items:center;justify-content:center}}
.tile img{{image-rendering:auto}}.shot{{max-width:100%;border:1px solid var(--panel)}}
main{{max-width:1100px}}</style></head><body><header><b>Woggle docs</b>{nav}</header><main>
<h2>App logo</h2><div class="row">{logo}</div>
<h2>Logo candidates</h2><div class="row">{cands}</div>
<h2>Button icons (sidebar colour)</h2><div class="row">{icons}</div>
<h2>Screenshots</h2><div class="row">{shots}</div>
</main><script>
const stamp = {stamp};
setInterval(async () => {{ try {{ const r = await fetch('/_mtime?f=_review'); if ((await r.text()) !== String(stamp)) location.reload(); }} catch (e) {{}} }}, 3000);
</script></body></html>"""


def review_stamp():
    files = list(CANDIDATES.glob("*.svg")) + [ROOT / "assets" / n for n in ICONS] + list((ROOT / "docs" / "images").glob("*.png"))
    return max([f.stat().st_mtime for f in files if f.exists()] or [0])


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send(self, body, kind="text/html; charset=utf-8", code=200):
        data = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def find(self, name):
        name = unquote(name).lstrip("/")
        return next((f for f in files() if rel(f) == name), None)

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/_review":
            return self.send(page("review"))
        if path.startswith("/_cand/"):
            target = (CANDIDATES / unquote(path[len("/_cand/"):])).resolve()
            if target.parent == CANDIDATES.resolve() and target.suffix == ".svg" and target.is_file():
                return self.send(target.read_text(), "image/svg+xml")
            return self.send("not found", "text/plain", 404)
        if path == "/_mtime":
            query = unquote(self.path.split("f=", 1)[-1]) if "f=" in self.path else ""
            if query == "_review":
                return self.send(str(max([f.stat().st_mtime for f in list(CANDIDATES.glob("*.svg")) + [ROOT / "assets" / n for n in ICONS] if f.exists()] or [0])), "text/plain")
            f = self.find(query) or (files()[0] if files() else None)
            return self.send(str(f.stat().st_mtime) if f else "0", "text/plain")
        if path in ("/", ""):
            first = next((f for f in files() if f.name == "README.md"), None) or (files() or [None])[0]
            return self.send(page(first))
        if path.startswith("/assets/") or path.startswith("/docs/images/"):
            target = (ROOT / unquote(path).lstrip("/")).resolve()
            if ROOT in target.parents and target.is_file():
                data = target.read_bytes()
                self.send_response(200)
                kind = {"png": "image/png", "svg": "image/svg+xml", "jpg": "image/jpeg", "gif": "image/gif"}
                self.send_header("Content-Type", kind.get(target.suffix[1:].lower(), "application/octet-stream"))
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
        f = self.find(path)
        if f is None:
            return self.send("not found", "text/plain", 404)
        self.send(page(f))


def serve(host):
    try:
        ThreadingHTTPServer((host, PORT), Handler).serve_forever()
    except OSError as error:
        print(f"{host}:{PORT}: {error}", flush=True)


if __name__ == "__main__":
    hosts = ["127.0.0.1"]
    r = subprocess.run(["tailscale", "ip", "-4"], capture_output=True, text=True)
    hosts += [ip for ip in r.stdout.split() if ip]
    threads = [Thread(target=serve, args=(h,), daemon=True) for h in hosts]
    for t in threads:
        t.start()
    print("docs preview on", ", ".join(f"http://{h}:{PORT}" for h in hosts), flush=True)
    for t in threads:
        t.join()
