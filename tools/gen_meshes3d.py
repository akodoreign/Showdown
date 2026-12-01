"""3D fighters from the approved references (tools/gen_refs3d.py) on the local Hunyuan3D service (port 8189, one job
at a time on the GPU). Modern density, per the user: the service's workflow is fetched and raised to
~100k triangles (octree 512) with a 4096 texture baked from 1024 renders.

  python tools/gen_meshes3d.py queue <id>_<layer>_<seed> ...     queue approved references (no wait)
  python tools/gen_meshes3d.py fetch                              download finished GLBs -> art/mesh3d/<name>.glb
Job ids are kept in art/mesh3d/jobs.json.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from workdir import stage  # noqa: E402
REF = stage("ref3d")             # references and meshes live on E: while working (tools/workdir.py)
OUT = stage("mesh3d")
API = "http://127.0.0.1:8189"
FACES, OCTREE, TEX, RENDER = 100000, 512, 4096, 1024


def req(path, data=None, ctype="application/json"):
    r = urllib.request.Request(API + path, data=data)
    if data is not None:
        r.add_header("Content-Type", ctype)
    with urllib.request.urlopen(r, timeout=120) as f:
        return json.load(f)


def jobs():
    p = OUT / "jobs.json"
    return json.loads(p.read_text()) if p.exists() else {}


def cmd_queue(names):
    OUT.mkdir(parents=True, exist_ok=True)
    J = jobs()
    for name in names:
        if name in J:
            print("already queued", name); continue
        img = REF / f"{name}.png"
        b = uuid.uuid4().hex
        body = (f'--{b}\r\nContent-Disposition: form-data; name="image"; filename="sd3d_{name}.png"\r\n'
                f"Content-Type: image/png\r\n\r\n").encode() + img.read_bytes() + f"\r\n--{b}--\r\n".encode()
        up = req("/upload/image", body, "multipart/form-data; boundary=" + b)
        image = "/".join(filter(None, (up.get("subfolder"), up["name"])))
        g = req("/codex/workflow?" + urllib.parse.urlencode({"mode": "textured", "image": image}))
        g["4"]["inputs"]["seed"] = 1234
        g["5"]["inputs"]["octree_resolution"] = OCTREE
        g["6"]["inputs"]["max_facenum"] = FACES
        if "8" in g:
            g["8"]["inputs"]["texture_size"] = TEX
            g["8"]["inputs"]["render_size"] = RENDER
        if "10" in g:
            g["10"]["inputs"]["seed"] = 1234
        g["20"]["inputs"]["filename_prefix"] = "showdown3d/" + name
        pid = req("/prompt", json.dumps({"prompt": g, "client_id": uuid.uuid4().hex}).encode())["prompt_id"]
        J[name] = pid
        (OUT / "jobs.json").write_text(json.dumps(J, indent=1))
        print("queued", name, pid, flush=True)


def cmd_fetch():
    J = jobs(); n = 0
    for name, pid in J.items():
        dst = OUT / f"{name}.glb"
        if dst.exists():
            continue
        h = req("/history/" + pid).get(pid)
        if not h:
            continue
        if h["status"]["status_str"] != "success":
            print("FAILED", name, json.dumps(h["status"])[:300]); continue
        for f in h["outputs"].get("20", {}).get("files", []):
            with urllib.request.urlopen(API + "/view?" + urllib.parse.urlencode(f), timeout=120) as r:
                dst.write_bytes(r.read())
            print("fetched", name, dst.stat().st_size // 1024, "KB"); n += 1
    print(n, "new meshes;", sum(1 for k in J if (OUT / f"{k}.glb").exists()), "/", len(J), "done")


if __name__ == "__main__":
    {"queue": lambda: cmd_queue(sys.argv[2:]), "fetch": cmd_fetch}[sys.argv[1]]()
