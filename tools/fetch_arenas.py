"""Download finished Hunyuan3D arena GLBs (prompt ids in art/arena_jobs.jsonl) into assets/arenas/<arena>.glb."""
import json, urllib.request, urllib.parse
from pathlib import Path
API = "http://127.0.0.1:8189"
ROOT = Path(__file__).resolve().parent.parent
out = ROOT / "assets" / "arenas"; out.mkdir(parents=True, exist_ok=True)
for line in (ROOT / "art" / "arena_jobs.jsonl").read_text().splitlines():
    j = json.loads(line); pid = j["job"]["prompt_id"]
    h = json.load(urllib.request.urlopen(API + "/history/" + pid, timeout=30)).get(pid)
    if not h: print(j["arena"], "pending"); continue
    if h["status"]["status_str"] != "success": print(j["arena"], "FAILED", h["status"]); continue
    f = h["outputs"]["20"]["files"][0]
    data = urllib.request.urlopen(API + "/view?" + urllib.parse.urlencode(f), timeout=120).read()
    (out / (j["arena"] + ".glb")).write_bytes(data); print(j["arena"], len(data) // 1024, "KB")
