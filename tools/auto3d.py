"""Unattended 3D fighter pipeline (runs for hours; log: tools/_cache/auto3d.log). One GPU model at a time.
  1. wait for ComfyUI (8188) to finish every reference job, sync them (tools/gen_refs3d.py)
  2. pick: outfit seed 7 (user-approved look), base: first base seed present (8, then 88)
  3. unload SDXL, start the Hunyuan3D service (8189) if it is down, wait until it answers
  4. queue every picked reference (tools/gen_meshes3d.py: ~100k triangles, 4096 texture), outfits first
  5. fetch finished GLBs every few minutes until all are in art/mesh3d/
Next step after this (by hand): Blender rig + cel-shaded sprite render (see PROGRESS.md, "3D fighters").
"""
import json
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
LOG = TOOLS / "_cache" / "auto3d.log"
PY = sys.executable
IDS = [r["id"] for r in json.loads((TOOLS / "_cache" / "roster.json").read_text(encoding="utf-8"))]


def log(*a):
    line = time.strftime("%H:%M:%S ") + " ".join(str(x) for x in a)
    print(line, flush=True)
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def get(url, data=None, timeout=60):
    r = urllib.request.Request(url, data=json.dumps(data).encode() if data is not None else None,
                               headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(r, timeout=timeout) as f:
        body = f.read()
        return json.loads(body) if body else {}


def comfy_busy():
    try:
        q = get("http://127.0.0.1:8188/queue", timeout=120)
        return len(q["queue_running"]) + len(q["queue_pending"])
    except Exception:
        return 0            # ComfyUI not answering: there are no reference jobs left to wait for


def run(*args):
    out = subprocess.run([PY, str(TOOLS / args[0]), *args[1:]], capture_output=True, text=True)
    log(">", " ".join(args), "|", (out.stdout + out.stderr).strip().splitlines()[-1:] or "")


def hunyuan_up():
    try:
        get("http://127.0.0.1:8189/queue", timeout=20); return True
    except Exception:
        return False


def main():
    log("auto3d start")
    # 1. references
    while True:
        n = comfy_busy()
        if n == 0:
            break
        log("ComfyUI busy:", n); time.sleep(180)
    time.sleep(30)
    run("gen_refs3d.py", "sync"); run("gen_refs3d.py", "sheet")
    # 2. picks
    sys.path.insert(0, str(TOOLS))
    import gen_refs3d as r                      # one-figure check: Hunyuan needs a single isolated figure
    picks = []
    for cid in IDS:
        for layer, seeds in (("outfit", (7, 77)), ("base", r.BASE_SEEDS)):
            g = r.good(cid, layer, seeds)
            if g:
                picks.append(g)
            else:
                log("NO usable single-figure reference:", cid, layer)
    log("picked", len(picks), picks)
    # 3. GPU hand-over: SDXL out, Hunyuan in
    try:
        # unload only: free_memory also flips ComfyUI into a RAM-pressure mode that reloads models from disk on the CPU
        get("http://127.0.0.1:8188/free", {"unload_models": True}); log("SDXL unloaded")
    except Exception as e:
        log("free 8188 failed", e)
    if not hunyuan_up():
        # started like this it comes up (a detached launch never did); its own output goes to start_manual.log
        subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", r"C:\AI\comfy-3d\start.ps1"],
                         stdout=open(r"C:\AI\comfy-3d\start_manual.log", "a"), stderr=subprocess.STDOUT)
        log("starting Hunyuan service")
        for _ in range(60):
            if hunyuan_up():
                break
            time.sleep(20)
    log("Hunyuan up:", hunyuan_up())
    # 4. queue meshes, outfits first
    picks.sort(key=lambda n: 0 if "_outfit_" in n else 1)
    run("gen_meshes3d.py", "queue", *picks)
    # 5. fetch until done (max ~6 h)
    for _ in range(72):
        run("gen_meshes3d.py", "fetch")
        from workdir import WORK
        jobs = json.loads((WORK / "mesh3d" / "jobs.json").read_text())
        if all((WORK / "mesh3d" / f"{k}.glb").exists() for k in jobs):
            break
        time.sleep(300)
    # 6. done on E: -> move into fightinggame/art on C:
    from workdir import finish
    for name in ("ref3d", "mesh3d"):
        log("moved to", finish(name))
    log("auto3d done")


if __name__ == "__main__":
    main()
