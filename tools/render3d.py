"""3D fighters: Hunyuan3D GLB -> rig -> cel-shaded frames in the exact cut-out framing -> atlases (outfit + base).

  python tools/render3d.py build <id> [--layer outfit|base|both] [--glb PATH] [--from prep|detect|rig|render]
                                      [--only k1,k2] [--test] [--no-finish]
  python tools/render3d.py pack <id> [--test]          -> assets/sprites3d/<id>/ (atlas_N.webp + base_N.webp + meta.json)
  python tools/render3d.py sheet <id> [--layer L] [--test]
  (internal) C:\\AI\\comfy-3d\\venv\\Scripts\\python.exe -I tools/render3d.py detect <work>   ViTPose on the prep views

Stages per layer (work folder <render>/<id>_<layer>/_work, frames in <render>/<id>_<layer>/<frame>.png):
  prep   Blender: import, axes + scale normalised, four ortho views          (tools/blender/fighter3d.py prep)
  detect comfy-3d venv: ViTPose on the views, picks the front                 (this file, detect)
  rig    Blender: joints lifted to 3-D through the mesh, armature, heat weights on a voxel proxy -> data transfer
  render Blender: every frame of cutout.plan(id) posed from rig2d, cel bands + inverted-hull outline, RGBA PNG
<render> is workdir.stage("render3d") on E: while working; finish("render3d") moves it into art/render3d.
--test writes under <render>/_test (any GLB, e.g. a human from the RPG, posed as <id>) and packs to
<render>/_test/sprites3d/<id> instead of assets/.
"""
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
sys.path.insert(0, str(TOOLS))
BLENDER = Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "Blender" / "blender-5.3.0-windows-x64" / "blender.exe"
COMFY_PY = Path(r"C:\AI\comfy-3d\venv\Scripts\python.exe")
SCRIPT = TOOLS / "blender" / "fighter3d.py"
LAYERS = ("outfit", "base")
VITPOSE = "usyd-community/vitpose-plus-large"
COCO = ["nose", "leye", "reye", "lear", "rear", "lsho", "rsho", "lelb", "relb", "lwri", "rwri",
        "lhip", "rhip", "lkne", "rkne", "lank", "rank"]


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


def render_root(test=False):
    from workdir import stage
    r = stage("render3d")
    return r / "_test" if test else r


def layer_dir(cid, layer, test=False):
    return render_root(test) / f"{cid}_{layer}"


def frames_dir(cid, layer, test=False):
    """Frames of a layer: on E: while working, in art/render3d once finished."""
    d = layer_dir(cid, layer, test)
    if (d / "frames.json").exists():
        return d
    return ROOT / "art" / "render3d" / ("_test" if test else "") / f"{cid}_{layer}"


def find_glb(cid, layer):
    from workdir import stage
    for base in (stage("mesh3d"), ROOT / "art" / "mesh3d"):
        jobs = json.loads((base / "jobs.json").read_text()) if (base / "jobs.json").exists() else {}
        cands = sorted(base.glob(f"{cid}_{layer}_*.glb"), key=lambda p: (p.stem in jobs, p.stat().st_mtime))
        if cands:
            return cands[-1]
    return None


def blender(*args):
    cmd = [str(BLENDER), "-b", "--factory-startup", "--python", str(SCRIPT), "--", *map(str, args)]
    t0 = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    keep = [l for l in p.stdout.splitlines() if l.startswith("[fighter3d]") or "Error" in l or "Traceback" in l]
    for l in keep:
        print("   ", l, flush=True)
    if p.returncode != 0 or any("Traceback" in l for l in p.stdout.splitlines() + p.stderr.splitlines()):
        print(p.stdout[-4000:], p.stderr[-4000:])
        raise SystemExit(f"blender {args[0]} failed ({p.returncode})")
    log(f"blender {args[0]} done in {time.time() - t0:.0f}s")


# ------------------------------------------------------------------------------------------ rig data per frame
def to_b(v):
    """rig2d space (x fwd, y up, z = the rig's near/left side) -> Blender (x fwd, -z, y up)."""
    return [float(v[0]), float(-v[2]), float(v[1])]


def mat_b(R):
    import numpy as np
    M = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)
    return (M @ np.asarray(R) @ M.T).tolist()


# the rig's near side ('l', +z) is the figure's anatomical right in a true (unmirrored) render facing screen right
SIDE = {"l": "R", "r": "L"}


def frame_data(p, weapon, build):
    import numpy as np
    import rig2d
    pts, _ = rig2d.solve(p, weapon, build)
    r = math.radians
    Rh = rig2d.Rz(-r(p["hp"]))
    Rc = Rh @ (rig2d.Ry(r(p["twist"])) @ rig2d.Rx(r(p["tilt"])) @ rig2d.Rz(-r(p["lean"])))
    Rhd = Rc @ (rig2d.Ry(r(p["head"][1])) @ rig2d.Rz(-r(p["head"][0])))
    Rf = rig2d.Rz(r(p["fall"]))
    out = {"pel": to_b((pts["lhip"] + pts["rhip"]) / 2)}
    for c, s in SIDE.items():
        for b in ("sho", "elb", "wri", "hip", "kne", "ank"):
            out[f"{b}.{s}"] = to_b(pts[c + b])
    low = min(pts["lank"][1], pts["rank"][1])
    return {"pts": out, "Rh": mat_b(Rf @ Rh), "Rc": mat_b(Rf @ Rc), "Rhd": mat_b(Rf @ Rhd), "Rfall": mat_b(Rf),
            "grounded": bool(low < 0.05 + 0.06 and not p["fall"]), "rig_arm": 0.58, "rig_leg": 0.9}


def rig_constants(cid):
    import numpy as np
    import rig2d
    from cutout import ROSTER
    r = ROSTER[cid]
    pts, _ = rig2d.solve(rig2d.pose_for(r["weapon"], "idle"), r["weapon"], r.get("build", 1))
    pel = (pts["lhip"] + pts["rhip"]) / 2
    sho = (pts["lsho"] + pts["rsho"]) / 2
    blen = float(np.linalg.norm(sho - pel) + 0.9)          # cutout.Figure: torso + leg (0.45 + 0.45)
    stand = rig2d.solve(rig2d.P(), r["weapon"], r.get("build", 1))[0]   # straight standing: the rest hip height
    return {"blen": blen, "rest_pel_z": float((stand["lhip"][1] + stand["rhip"][1]) / 2)}


def write_job(cid, work, only=None):
    import rig2d
    from cutout import ROSTER, plan, fname
    r = ROSTER[cid]
    rc = json.loads((work / "rig.json").read_text())
    jobs = [(n, p) for n, p in plan(cid) if not only or n in only]
    frames = []
    for n, p in jobs:
        fd = frame_data(p, r["weapon"], r.get("build", 1))
        fd.update(name=n, file=fname(n), rest_pel_z=rc["rest_pel_z"])
        frames.append(fd)
    job = {"id": cid, "yaw": rig2d.YAW, "frames": frames}
    path = work / ("job_only.json" if only else "job.json")
    path.write_text(json.dumps(job))
    return path, [n for n, _ in jobs]


# ------------------------------------------------------------------------------------------ detect (comfy venv)
def cmd_detect(work):
    import numpy as np
    import torch
    from PIL import Image
    from transformers import AutoProcessor, VitPoseForPoseEstimation
    info = json.loads((work / "views.json").read_text())
    proc = AutoProcessor.from_pretrained(VITPOSE)
    model = VitPoseForPoseEstimation.from_pretrained(VITPOSE).to("cuda")
    views, score = {}, {}
    for v in info["views"]:
        im = Image.open(work / v["png"]).convert("RGBA")
        a = np.asarray(im)[..., 3]
        ys, xs = np.nonzero(a > 128)
        x0, y0, x1, y1 = xs.min(), ys.min(), xs.max(), ys.max()
        pad = 0.05 * (y1 - y0)
        box = [[float(x0 - pad), float(y0 - pad), float((x1 - x0) + 2 * pad), float((y1 - y0) + 2 * pad)]]
        flat = Image.new("RGB", im.size, (255, 255, 255)); flat.paste(im, mask=im.split()[3])
        inp = proc(flat, boxes=[box], return_tensors="pt").to("cuda")
        with torch.no_grad():
            out = model(**inp, dataset_index=torch.tensor([0], device="cuda"))
        res = proc.post_process_pose_estimation(out, boxes=[box])[0][0]
        kp, sc = res["keypoints"].cpu().numpy(), res["scores"].cpu().numpy()
        j = {n: [float(kp[i][0]), float(kp[i][1]), float(sc[i])] for i, n in enumerate(COCO)}
        views[str(v["angle"])] = j
        face = np.mean([j[n][2] for n in ("nose", "leye", "reye")])
        body = np.mean([j[n][2] for n in COCO[5:]])
        width = (j["lsho"][0] - j["rsho"][0]) + (j["lhip"][0] - j["rhip"][0])   # front view: their right on image left
        score[v["angle"]] = float(face + 0.5 * body + (0.3 if width > 0.15 * (x1 - x0) else -0.5))
    del model
    torch.cuda.empty_cache()
    best = max(score, key=score.get)
    prior = 270                                       # Hunyuan3D GLBs face -Y after import
    front = best if score[best] > score.get(prior, -9) + 0.15 else prior
    (work / "joints2d.json").write_text(json.dumps({"views": views, "scores": score, "front_angle": front}, indent=1))
    print("front", front, {k: round(v, 2) for k, v in score.items()}, flush=True)


def overlay(work):
    """_work/joints_front.png: the detected joints on the chosen front view (for review)."""
    from PIL import Image, ImageDraw
    det = json.loads((work / "joints2d.json").read_text())
    a = det["front_angle"]
    im = Image.open(work / f"view_{a:03d}.png").convert("RGBA")
    bg = Image.new("RGBA", im.size, "white"); bg.alpha_composite(im)
    d = ImageDraw.Draw(bg)
    for n, (x, y, c) in det["views"][str(a)].items():
        col = (0, 160, 0) if n[0] == "l" else (220, 0, 0) if n[0] == "r" else (0, 0, 220)
        d.ellipse([x - 6, y - 6, x + 6, y + 6], outline=col, width=3)
        d.text((x + 8, y - 6), f"{n} {c:.2f}", fill=col)
    bg.convert("RGB").save(work / "joints_front.png")


def gpu_free_mb():
    try:
        out = subprocess.run(["nvidia-smi", "--query-gpu=memory.free", "--format=csv,noheader,nounits"],
                             capture_output=True, text=True).stdout
        return int(out.split()[0])
    except Exception:
        return None


# ------------------------------------------------------------------------------------------ build
STAGES = ("prep", "detect", "rig", "render")


def build_layer(cid, layer, glb, start="prep", only=None, test=False):
    d = layer_dir(cid, layer, test)
    work = d / "_work"
    work.mkdir(parents=True, exist_ok=True)
    i0 = STAGES.index(start)
    if i0 <= 0:
        log(cid, layer, "prep", glb)
        blender("prep", glb, work)
    if i0 <= 1:
        free = gpu_free_mb()
        while free is not None and free < 2500:
            log(f"GPU busy ({free} MB free), waiting for ViTPose room"); time.sleep(60); free = gpu_free_mb()
        p = subprocess.run([str(COMFY_PY), "-I", str(Path(__file__).resolve()), "detect", str(work)],
                           capture_output=True, text=True, cwd=str(ROOT))
        if p.returncode:
            print(p.stdout[-3000:], p.stderr[-3000:]); raise SystemExit("detect failed")
        log(cid, layer, "detect:", p.stdout.strip().splitlines()[-1])
        overlay(work)
    if i0 <= 2:
        (work / "rig.json").write_text(json.dumps(rig_constants(cid)))
        blender("rig", work)
    job, names = write_job(cid, work, only)
    blender("render", work, job, d)
    if not only:
        (d / "frames.json").write_text(json.dumps(names))
    if only:
        job.unlink()


def cmd_build(cid, args):
    layers = LAYERS if args.layer == "both" else (args.layer,)
    only = args.only.split(",") if args.only else None
    for layer in layers:
        glb = Path(args.glb) if args.glb and len(layers) == 1 else find_glb(cid, layer)
        if glb is None and args.start == "prep":
            log(f"no GLB for {cid}_{layer} (looked in E:\\showdown_work\\mesh3d and art/mesh3d)"); continue
        build_layer(cid, layer, glb, args.start, only, args.test)
    if not only and not args.no_finish:
        from workdir import finish
        log("moved to", finish("render3d"))


# ------------------------------------------------------------------------------------------ pack / sheet
def cmd_pack(cid, test=False):
    """cutout.cmd_pack's atlas, with the base layer packed alongside: every frame is cropped by the union of its
    outfit and base boxes, so atlas_N.webp and base_N.webp share one layout (meta.frames)."""
    import rig2d
    from cutout import fname, PACK_SCALE, PAGE, N_TRANS, N_IDLE, N_WALK
    from PIL import Image
    S = rig2d.SIZE
    srcs = {l: frames_dir(cid, l, test) for l in LAYERS}
    srcs = {l: s for l, s in srcs.items() if (s / "frames.json").exists()}
    if "outfit" not in srcs:
        raise SystemExit(f"no rendered outfit frames for {cid}")
    names = json.loads((srcs["outfit"] / "frames.json").read_text())
    fs = int(S * PACK_SCALE)
    crops = []
    import weapons2d                                  # the fighter's weapon, drawn on each outfit frame (same framing)
    from cutout import plan
    poses = dict(plan(cid))

    def load(layer, n):
        im = Image.open(srcs[layer] / fname(n)).convert("RGBA")
        if layer == "outfit" and n in poses:
            im = weapons2d.composite(im, cid, poses[n])
        return im.resize((fs, fs), Image.LANCZOS)
    for n in names:
        ims = {l: load(l, n) for l, s in srcs.items() if (s / fname(n)).exists()}
        boxes = [im.getchannel("A").point(lambda v: 255 if v > 10 else 0).getbbox() for im in ims.values()]
        boxes = [b for b in boxes if b] or [(0, 0, 2, 2)]
        bb = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
        bb = (max(0, bb[0] - 2), max(0, bb[1] - 2), min(fs, bb[2] + 2), min(fs, bb[3] + 2))
        crops.append((n, {l: im.crop(bb) for l, im in ims.items()}, bb))
    pages = {l: [] for l in srcs}
    frames = {}
    x = y = shelf = 0
    npage = 0
    for i in sorted(range(len(crops)), key=lambda i: -(crops[i][2][3] - crops[i][2][1])):
        n, cs, bb = crops[i]
        w, h = bb[2] - bb[0], bb[3] - bb[1]
        if npage == 0 or x + w > PAGE:
            x = 0; y += shelf; shelf = 0
        if npage == 0 or y + h > PAGE:
            for l in pages:
                pages[l].append(Image.new("RGBA", (PAGE, PAGE), (0, 0, 0, 0)))
            npage += 1; x = y = shelf = 0
        for l, c in cs.items():
            pages[l][-1].paste(c, (x, y))
        frames[n] = [npage - 1, x, y, w, h, bb[0], bb[1]]
        x += w + 2; shelf = max(shelf, h + 2)
    dst = (render_root(True) / "sprites3d" / cid) if test else (ROOT / "assets" / "sprites3d" / cid)
    dst.mkdir(parents=True, exist_ok=True)
    for old in dst.glob("*.webp"):
        old.unlink()
    sizes, names_out = [], {"outfit": [], "base": []}
    for i in range(npage):
        bot = max(((pages[l][i].getbbox() or (0, 0, 4, 4))[3] for l in pages))
        h = min(PAGE, 1 << max(8, math.ceil(math.log2(bot))))
        sizes.append([PAGE, h])
        for l in pages:
            nm = f"{'atlas' if l == 'outfit' else 'base'}_{i}.webp"
            pages[l][i].crop((0, 0, PAGE, h)).save(dst / nm, "WEBP", quality=92, method=6)
            names_out[l].append(nm)
    meta = {"atlas": True, "size": fs, "pages": names_out["outfit"], "pageSize": sizes,
            "anchor": [rig2d.FRAME_ROOT[0] / S, rig2d.FRAME_ROOT[1] / S], "metersPerFrame": S / rig2d.PPM,
            "nTrans": N_TRANS, "nIdle": N_IDLE, "nWalk": N_WALK, "frames": frames,
            "layers": list(pages), "basePages": names_out["base"] or None, "render": "3d"}
    (dst / "meta.json").write_text(json.dumps(meta))
    log("packed", cid, len(frames), "frames on", npage, "pages x", len(pages), "layers ->", dst)


def cmd_sheet(cid, layer="outfit", test=False, keys=None):
    from cutout import fname
    from PIL import Image, ImageDraw
    keys = keys or ["idle", "walk1", "walk3", "crouch", "jump", "block", "hit", "light", "med_w", "med_s",
                    "heavy_w", "heavy_s", "kick", "cr_heavy", "j_attack", "super_s", "victory", "throw_s"]
    src = frames_dir(cid, layer, test)
    tw = 220
    sheet = Image.new("RGB", (tw * 9, (tw + 16) * 2), "white")
    for i, k in enumerate(keys[:18]):
        p = src / fname(k)
        if not p.exists():
            continue
        im = Image.open(p); bg = Image.new("RGBA", im.size, "white"); bg.alpha_composite(im)
        sheet.paste(bg.convert("RGB").crop((62, 100, 962, 1000)).resize((tw, tw), Image.LANCZOS),
                    (i % 9 * tw, i // 9 * (tw + 16) + 14))
        ImageDraw.Draw(sheet).text((i % 9 * tw + 3, i // 9 * (tw + 16)), k, fill=(200, 0, 0))
    out = src / "_sheet.png"
    sheet.save(out); print(out)


if __name__ == "__main__":
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["build", "pack", "sheet", "detect"])
    ap.add_argument("target")
    ap.add_argument("--layer", default="both")
    ap.add_argument("--glb")
    ap.add_argument("--from", dest="start", default="prep", choices=STAGES)
    ap.add_argument("--only")
    ap.add_argument("--test", action="store_true")
    ap.add_argument("--no-finish", action="store_true")
    a = ap.parse_args()
    if a.cmd == "detect":
        cmd_detect(Path(a.target))
    elif a.cmd == "build":
        cmd_build(a.target, a)
    elif a.cmd == "pack":
        cmd_pack(a.target, a.test)
    else:
        cmd_sheet(a.target, "outfit" if a.layer == "both" else a.layer, a.test)
