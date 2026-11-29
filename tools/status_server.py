#!/usr/bin/env python3
"""Tiny status page for tools/build.py on :6767 (localhost + Tailscale)."""
import json
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT = 6767
STATE = Path.home() / ".cache/halloy-build/status.json"


def cpu_temp():
    for d in Path("/sys/class/hwmon").iterdir():
        try:
            if (d / "name").read_text().strip() == "coretemp":
                return int((d / "temp1_input").read_text()) / 1000
        except OSError:
            pass
    return None


def mem():
    info = {}
    for line in Path("/proc/meminfo").read_text().splitlines():
        k, v = line.split(":", 1)
        info[k] = int(v.split()[0])
    return round((info["MemTotal"] - info["MemAvailable"]) / 1048576, 1), round(info["MemTotal"] / 1048576, 1)


PAGE = """<!doctype html><html lang="no"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Halloy build</title>
<style>
:root{--navy:#003366;--deep:#0b1d33;--yellow:#ffcc00;--lime:#99cc00;--magenta:#cc0066;--text:#eef3f8;--dim:#9fb3c8}
*{box-sizing:border-box}
body{margin:0;background:var(--deep);color:var(--text);font-family:Verdana,Geneva,sans-serif;padding:16px}
.card{max-width:720px;margin:24px auto;background:var(--navy);border-radius:10px;padding:20px;border-top:4px solid var(--yellow)}
h1{margin:0 0 4px;font-size:20px}
.sub{color:var(--dim);font-size:13px;margin-bottom:18px}
.bar{height:26px;background:#0a2444;border-radius:13px;overflow:hidden;position:relative}
.fill{height:100%;width:0;background:var(--yellow);transition:width .6s}
.fill.ok{background:var(--lime)} .fill.failed{background:var(--magenta)}
.fill.over{background:repeating-linear-gradient(45deg,var(--yellow) 0 12px,#e6b800 12px 24px)}
.pct{position:absolute;inset:0;display:flex;align-items:center;justify-content:center;font-weight:bold;font-size:13px;color:#0b1d33}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:10px;margin:16px 0}
.k{color:var(--dim);font-size:11px;text-transform:uppercase;letter-spacing:.05em}
.v{font-size:17px;margin-top:2px}
.state{display:inline-block;padding:2px 10px;border-radius:10px;font-size:12px;font-weight:bold;color:#0b1d33;background:var(--yellow)}
.state.ok{background:var(--lime)} .state.failed{background:var(--magenta);color:#fff}
pre{background:#06162a;border-radius:6px;padding:10px;font-size:11px;max-height:260px;overflow:auto;white-space:pre-wrap;word-break:break-all;color:var(--dim)}
</style></head><body><div class="card">
<h1>Halloy (ScoutLink) build <span id="state" class="state">…</span></h1>
<div class="sub" id="current">waiting for status…</div>
<div class="bar"><div class="fill" id="fill"></div><div class="pct" id="pct"></div></div>
<div class="grid">
<div><div class="k">Elapsed</div><div class="v" id="elapsed">–</div></div>
<div><div class="k">Usual time</div><div class="v" id="eta">–</div></div>
<div><div class="k">Crates</div><div class="v" id="units">–</div></div>
<div><div class="k">CPU temp</div><div class="v" id="temp">–</div></div>
<div><div class="k">RAM</div><div class="v" id="mem">–</div></div>
</div>
<pre id="log"></pre></div>
<script>
const $=id=>document.getElementById(id);
const fmt=s=>s==null?"–":(s>=60?Math.floor(s/60)+"m "+Math.round(s%60)+"s":Math.round(s)+"s");
async function tick(){
 try{
  const r=await fetch("status.json",{cache:"no-store"});const d=await r.json();const b=d.build||{};
  $("temp").textContent=d.temp==null?"–":d.temp.toFixed(0)+" °C";
  $("mem").textContent=d.mem[0]+" / "+d.mem[1]+" GB";
  if(!b.state){$("state").textContent="idle";$("current").textContent="no build yet";return}
  const now=Date.now()/1000,end=b.finished||now,el=end-b.started;
  $("state").textContent=b.state;$("state").className="state "+b.state;
  $("current").textContent=b.current||"";
  $("elapsed").textContent=fmt(el);
  $("eta").textContent=b.expected_seconds?fmt(b.expected_seconds):"first run";
  $("units").textContent=b.units_done+(b.units_total?" / "+b.units_total:"");
  let p;const fill=$("fill");fill.className="fill";
  if(b.state!=="building"){p=100;fill.classList.add(b.state)}
  else{
   const up=b.units_total?b.units_done/b.units_total:0;
   const tp=b.expected_seconds?el/b.expected_seconds:0;
   p=Math.min(99,100*Math.max(up*0.5+tp*0.5,b.expected_seconds?tp:up));
   if(b.expected_seconds&&el>b.expected_seconds)fill.classList.add("over");
  }
  fill.style.width=p+"%";$("pct").textContent=b.state==="building"?Math.floor(p)+"%":(b.state==="ok"?"done":"failed (exit "+b.exit+")");
  document.title=(b.state==="building"?Math.floor(p)+"% ":b.state+" · ")+"Halloy build";
  const log=$("log"),stick=log.scrollTop+log.clientHeight>=log.scrollHeight-4;
  log.textContent=(b.log||[]).join("\\n");if(stick)log.scrollTop=log.scrollHeight;
 }catch(e){$("current").textContent="status unavailable"}
}
tick();setInterval(tick,1000);
</script></body></html>"""


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path.startswith("/status.json"):
            try:
                build = json.loads(STATE.read_text())
            except Exception:
                build = {}
            body = json.dumps({"build": build, "temp": cpu_temp(), "mem": mem()}).encode()
            ctype = "application/json"
        elif self.path in ("/", "/index.html"):
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def addrs():
    out = ["127.0.0.1"]
    try:
        ip = subprocess.run(["tailscale", "ip", "-4"], capture_output=True, text=True, timeout=5).stdout.split()
        out += ip[:1]
    except Exception:
        pass
    return out


if __name__ == "__main__":
    servers = [ThreadingHTTPServer((a, PORT), H) for a in addrs()]
    for s in servers[1:]:
        threading.Thread(target=s.serve_forever, daemon=True).start()
    print("serving on", ", ".join(f"http://{s.server_address[0]}:{PORT}" for s in servers), flush=True)
    servers[0].serve_forever()
