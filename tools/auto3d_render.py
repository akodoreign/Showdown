"""After tools/auto3d.py has the meshes: rig, render and pack every fighter with an outfit mesh (one at a time, the GPU
to Blender alone). Each finished fighter appears in the game at once (js/sprites.js prefers assets/sprites3d/<id>).
Log: tools/_cache/auto3d_render.log.   python tools/auto3d_render.py
"""
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
LOG = TOOLS / "_cache" / "auto3d_render.log"
MESH_LOG = TOOLS / "_cache" / "auto3d.log"
PY = sys.executable
IDS = [r["id"] for r in json.loads((TOOLS / "_cache" / "roster.json").read_text(encoding="utf-8"))]


def log(*a):
    line = time.strftime("%H:%M:%S ") + " ".join(str(x) for x in a)
    print(line, flush=True)
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def has_outfit(cid):
    return any((ROOT / "art" / "mesh3d").glob(f"{cid}_outfit_*.glb")) or \
        any(Path(r"E:\showdown_work\mesh3d").glob(f"{cid}_outfit_*.glb"))


def main():
    log("waiting for the mesh pipeline")
    while "auto3d done" not in (MESH_LOG.read_text(encoding="utf-8") if MESH_LOG.exists() else ""):
        time.sleep(300)
    for cid in IDS:
        if not has_outfit(cid):
            log(cid, "no outfit mesh, keeps its cut-out sprites"); continue
        for step in (["build", cid], ["pack", cid]):
            t0 = time.time()
            r = subprocess.run([PY, str(TOOLS / "render3d.py"), *step], capture_output=True, text=True)
            tail = (r.stdout + r.stderr).strip().splitlines()[-2:]
            log(cid, step[0], "ok" if r.returncode == 0 else f"FAILED ({r.returncode})", f"{time.time() - t0:.0f}s", tail)
            if r.returncode != 0:
                break
    log("auto3d_render done")


if __name__ == "__main__":
    main()
