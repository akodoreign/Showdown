"""The user's own 3D fighters (art/True3d/<id>/: base body, layered outfit, weapons) -> rigged, dressed, armed,
cel-shaded frames in the cut-out framing -> atlases the game loads (assets/sprites3d/<id>/).

  python tools/true3d.py build <id> [--from prep|detect|rig|render] [--to STAGE] [--only k1,k2,prefix*]
  python tools/true3d.py pack <id>                  -> assets/sprites3d/<id>/ (atlas_N.webp outfit, base_N.webp body)
  python tools/true3d.py sheet <id>                 contact sheet of the key poses (outfit + base rows)
  python tools/true3d.py seq <id> <name-prefix>     strip of consecutive frames (smoothness check), e.g. 'idle>heavy_w'
  python tools/true3d.py finish                     move the finished work from E: into art/true3d (run when no build runs)

Stages (Blender script tools/blender/true3d.py; work in E:\\showdown_work\\true3d\\<id>\\_work):
  prep    import body + clothing + weapons, scale 1 / the roster's sprite scale (the game multiplies it back: true
          height in the arena), front view of the body
  detect  ViTPose on the front view (comfy-3d venv; this file's detect command)
  rig     joints, armature, body weights, clothes bound to the same armature, skin under clothes masked
  render  every frame of cutout.plan(id): outfit pass + base pass (frames in <id>/outfit, <id>/base)
Frames are poses interpolated in rig space (rig2d.blend of the key poses, eased), so every in-between is a real 3-D
pose: no image blending.
"""
import json
import math

import numpy as np
import os
import subprocess
import sys
import time
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
sys.path.insert(0, str(TOOLS))
BLENDER = Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "Blender" / "blender-5.3.0-windows-x64" / "blender.exe"
COMFY_PY = Path(r"C:/AI/comfy-3d/venv/Scripts/python.exe")     # ViTPose lives in this venv
VITPOSE = "usyd-community/vitpose-plus-large"
COCO = ["nose", "leye", "reye", "lear", "rear", "lsho", "rsho", "lelb", "relb", "lwri", "rwri",
        "lhip", "rhip", "lkne", "rkne", "lank", "rank"]
SCRIPT = TOOLS / "blender" / "true3d.py"
SRC = ROOT / "art" / "True3d"
STAGES = ("prep", "detect", "rig", "render")


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


def gpu_free_mb():
    try:
        out = subprocess.run(["nvidia-smi", "--query-gpu=memory.free", "--format=csv,noheader,nounits"],
                             capture_output=True, text=True).stdout
        return int(out.split()[0])
    except Exception:
        return None


# ------------------------------------------------------------------------------------------ detect (comfy venv)
def cmd_detect(work):
    """ViTPose on the front view of the body (runs in the comfy-3d venv) -> joints2d.json + joints_front.png."""
    import numpy as np
    import torch
    from PIL import Image, ImageDraw
    from transformers import AutoProcessor, VitPoseForPoseEstimation
    info = json.loads((work / "views.json").read_text())
    v = info["views"][0]
    proc = AutoProcessor.from_pretrained(VITPOSE)
    model = VitPoseForPoseEstimation.from_pretrained(VITPOSE).to("cuda")
    im = Image.open(work / v["png"]).convert("RGBA")
    ys, xs = np.nonzero(np.asarray(im)[..., 3] > 128)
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
    (work / "joints2d.json").write_text(json.dumps({"views": {"0": j}, "front_angle": 0}, indent=1))
    bg = Image.new("RGBA", im.size, "white"); bg.alpha_composite(im)
    d = ImageDraw.Draw(bg)
    for n, (x, y, c) in j.items():
        col = (0, 160, 0) if n[0] == "l" else (220, 0, 0) if n[0] == "r" else (0, 0, 220)
        d.ellipse([x - 6, y - 6, x + 6, y + 6], outline=col, width=3)
        d.text((x + 8, y - 6), f"{n} {c:.2f}", fill=col)
    bg.convert("RGB").save(work / "joints_front.png")
    print("joints", round(float(np.mean(sc)), 3), flush=True)


def work_root():
    from workdir import stage
    return stage("true3d")


def fighter_dir(cid):
    """Frames of a fighter: on E: while working, in art/true3d once finished."""
    d = work_root() / cid
    if (d / "frames.json").exists() or (d / "_work").exists():
        return d
    return ROOT / "art" / "true3d" / cid


def blender(*args):
    cmd = [str(BLENDER), "-b", "--factory-startup", "--python", str(SCRIPT), "--", *map(str, args)]
    t0 = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    for l in p.stdout.splitlines():
        if l.startswith("[fighter3d]") or "Error" in l or "Traceback" in l:
            print("   ", l, flush=True)
    if p.returncode != 0 or any("Traceback" in l for l in p.stdout.splitlines() + p.stderr.splitlines()):
        print(p.stdout[-5000:], p.stderr[-5000:])
        raise SystemExit(f"blender {args[0]} failed ({p.returncode})")
    log(f"blender {args[0]} done in {time.time() - t0:.0f}s")


# ------------------------------------------------------------------------------------------ per-frame rig data
def smooth01(e0, e1, x):
    t = min(1.0, max(0.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


def drawn_factor(cid, p, idle_pose):
    """Sheathed fighters (cutout.DRAWN): 0 = the sword in its scabbard, 1 = in the hand. The cut-outs switched at
    a 22 deg swing / 60 px move away from idle; here the same measure ramps smoothly so the draw is animated."""
    import cutout
    if cid not in cutout.DRAWN:
        return 1.0
    _, _, seg, _ = cutout.rig_pose(cid, p)
    _, _, seg0, _ = cutout.rig_pose(cid, idle_pose)
    d1, d0 = seg[1] - seg[0], seg0[1] - seg0[0]
    swing = abs(cutout.wrap(math.atan2(d1[1], d1[0]) - math.atan2(d0[1], d0[0])))
    moved = float(math.hypot(*((seg[0] + seg[1] - seg0[0] - seg0[1]) / 2)))
    return max(smooth01(math.radians(12), math.radians(30), swing), smooth01(35, 80, moved))


def to_b(v):
    """rig2d space (x fwd, y up, z = the rig's near side) -> Blender working space (x fwd, -z, y up)."""
    return [float(v[0]), float(-v[2]), float(v[1])]


def mat_b(R):
    import numpy as np
    M = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)
    return (M @ np.asarray(R) @ M.T).tolist()


SIDE = {"l": "R", "r": "L"}    # the rig's near side ('l') is the anatomical right of a figure facing screen right


def frame_data(p, weapon, build):
    """One pose of rig2d as joint targets + body rotations in Blender working space."""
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
    return {"pts": out, "Rh": mat_b(Rf @ Rh), "Rc": mat_b(Rf @ Rc), "Rhd": mat_b(Rf @ Rhd), "Rfall": mat_b(Rf),
            "rig_arm": 0.58, "rig_leg": 0.9}


def frame_extra(p, weapon, build):
    """Weapon line direction (Blender space, after the whole-body fall), grip weight, how grounded the feet are."""
    import numpy as np
    import rig2d
    r = math.radians
    bow = weapon == "yumi"
    d = rig2d.Ry(r(p["wy"] if not bow else -p["wy"])) @ rig2d.Rx(r(p["wb"])) @ rig2d.Rz(-r(p["wa"])) @ np.array([0, 1.0, 0])
    d = rig2d.Rz(r(p["fall"])) @ d
    pts, _ = rig2d.solve(p, weapon, build)
    low = min(pts["lank"][1], pts["rank"][1])
    ground = 0.0 if p["fall"] else 1.0 - smooth01(0.11, 0.22, float(low))
    W = rig2d.WEAPONS[weapon]
    return {"d": to_b(d), "gripW": float(p["gripW"]), "ground": ground,
            "twohand": bool(W[3] and not bow and weapon != "fists"),
            "legs_up": bool(max(p["fl"][1], p["fr"][1]) > 0.12 or p["fall"]),   # kick / jump: shins may show
            "fallen": bool(p["fall"]),                                            # knocked down: no face clamp
            "hand": "R" if bow else "L"}       # the weapon hand: rig 'r' (far side) = anatomical L; the bow in rig 'l'


# deg the face turns from the camera toward the opponent. Chihaya: her big ponytail mass carries face-coloured
# texture on its back (front projection in the source model); turned fully to camera it hides behind her head
FACE_OFF = {"chihaya": 2}
FACE_PITCH = {"chihaya": 3}                 # ... and level, or the forward tilt lifts that mass above her face


def rig_constants(cid):
    import rig2d
    from cutout import ROSTER
    r = ROSTER[cid]
    stand = rig2d.solve(rig2d.P(), r["weapon"], r.get("build", 1))[0]
    return {"rest_pel_z": float((stand["lhip"][1] + stand["rhip"][1]) / 2)}


def write_job(cid, work, only=None):
    import rig2d
    from cutout import ROSTER, plan, fname
    r = ROSTER[cid]
    rc = rig_constants(cid)
    jobs = [(n, p) for n, p in plan(cid) if not only or n in only or any(o.endswith("*") and n.startswith(o[:-1]) for o in only)]
    idle = dict(rig2d.pose_for(r["weapon"], "idle"))
    frames = []
    for n, p in jobs:
        fd = frame_data(p, r["weapon"], r.get("build", 1))
        fd.update(frame_extra(p, r["weapon"], r.get("build", 1)))
        fd.update(name=n, file=fname(n), rest_pel_z=rc["rest_pel_z"], drawn=drawn_factor(cid, p, idle))
        frames.append(fd)
    job = {"id": cid, "yaw": rig2d.YAW, "frames": frames, "face_off": FACE_OFF.get(cid, 15),
           "face_pitch": FACE_PITCH.get(cid, 20)}
    path = work / ("job_only.json" if only else "job.json")
    path.write_text(json.dumps(job))
    return path, [n for n, _ in jobs]


# ------------------------------------------------------------------------------------------ build
def cmd_build(cid, start="prep", only=None, to="render"):
    from cutout import ROSTER
    src = SRC / cid
    d = work_root() / cid
    work = d / "_work"
    work.mkdir(parents=True, exist_ok=True)
    (work / "src.json").write_text(json.dumps({"src": str(src)}))
    i0, i1 = STAGES.index(start), STAGES.index(to)
    scale = 1.0 / float(ROSTER[cid].get("scale", 1.0))
    if i0 <= 0 <= i1:
        log(cid, "prep", src, "scale %.4f" % scale)
        blender("prep", src, work, scale)
    if i0 <= 1 <= i1:
        free = gpu_free_mb()
        while free is not None and free < 2500:
            log(f"GPU busy ({free} MB free), waiting for ViTPose room"); time.sleep(60); free = gpu_free_mb()
        p = subprocess.run([str(COMFY_PY), "-I", str(Path(__file__).resolve()), "detect", str(work)],
                           capture_output=True, text=True, cwd=str(ROOT))
        if p.returncode:
            print(p.stdout[-3000:], p.stderr[-3000:]); raise SystemExit("detect failed")
        log(cid, "detect:", p.stdout.strip().splitlines()[-1])
    if i0 <= 2 <= i1:
        blender("rig", work)
    if i0 <= 3 <= i1:
        job, names = write_job(cid, work, only)
        blender("render", work, job, d)
        if not only:
            (d / "frames.json").write_text(json.dumps(names))
        else:
            job.unlink()


def cmd_finish():
    from workdir import finish
    log("moved to", finish("true3d"))


# ------------------------------------------------------------------------------------------ pack / sheets
def cmd_pack(cid):
    """cutout.cmd_pack's atlas with the base layer alongside: every frame is cropped by the union of its outfit and
    base boxes, so atlas_N.webp and base_N.webp share one layout (meta.frames)."""
    import rig2d
    from cutout import fname, PACK_SCALE, PAGE, N_TRANS, N_IDLE, N_WALK
    from PIL import Image
    S = rig2d.SIZE
    src = fighter_dir(cid)
    names = json.loads((src / "frames.json").read_text())
    fs = int(S * PACK_SCALE)
    crops = []
    for n in names:
        ims = {l: Image.open(src / l / fname(n)).convert("RGBA").resize((fs, fs), Image.LANCZOS) for l in ("outfit", "base")}
        boxes = [im.getchannel("A").point(lambda v: 255 if v > 10 else 0).getbbox() for im in ims.values()]
        boxes = [b for b in boxes if b] or [(0, 0, 2, 2)]
        bb = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
        bb = (max(0, bb[0] - 2), max(0, bb[1] - 2), min(fs, bb[2] + 2), min(fs, bb[3] + 2))
        crops.append((n, {l: im.crop(bb) for l, im in ims.items()}, bb))
    pages = {"outfit": [], "base": []}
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
    dst = ROOT / "assets" / "sprites3d" / cid
    dst.mkdir(parents=True, exist_ok=True)
    for old in list(dst.glob("*.webp")) + list(dst.glob("meta.json")):
        old.unlink()
    sizes, out = [], {"outfit": [], "base": []}
    for i in range(npage):
        bot = max(((pages[l][i].getbbox() or (0, 0, 4, 4))[3] for l in pages))
        h = min(PAGE, 1 << max(8, math.ceil(math.log2(bot))))
        sizes.append([PAGE, h])
        for l in pages:
            nm = f"{'atlas' if l == 'outfit' else 'base'}_{i}.webp"
            pages[l][i].crop((0, 0, PAGE, h)).save(dst / nm, "WEBP", quality=92, method=6)
            out[l].append(nm)
    meta = {"atlas": True, "size": fs, "pages": out["outfit"], "pageSize": sizes,
            "anchor": [rig2d.FRAME_ROOT[0] / S, rig2d.FRAME_ROOT[1] / S], "metersPerFrame": S / rig2d.PPM,
            "nTrans": N_TRANS, "nIdle": N_IDLE, "nWalk": N_WALK, "frames": frames,
            "layers": ["outfit", "base"], "basePages": out["base"], "render": "true3d"}
    if cid == "natsuko":
        meta["selectConfirm"] = "idle"  # her victory spear and sleeve cover her face
    (dst / "meta.json").write_text(json.dumps(meta))
    log("packed", cid, len(frames), "frames on", npage, "pages x 2 layers ->", dst)


LINEUP = ["yosai", "natsuko", "sachiko", "sayo", "tamotsu", "rensei", "gendo", "shizue", "haruki", "mitsue",
          "yasurugi", "shogen", "akuro", "chihaya", "katsuo"]    # order of the user's Showdown-4K-outfits-front.png


def cmd_compare(cid):
    """The fighter's figure from the user's lineup render next to the packed idle frame (same height, same ground)."""
    from PIL import Image, ImageDraw
    ref = Image.open(SRC / "Showdown-4K-outfits-front.png").convert("RGBA")
    i = LINEUP.index(cid)
    col, row = i % 5, i // 5
    y0 = (96, 784, 1472)[row]
    ref = ref.crop((col * 768 + 120, y0, col * 768 + 648, y0 + 610))
    fr = Image.open(fighter_dir(cid) / "outfit" / "idle.png").convert("RGBA").crop((160, 300, 720, 960))
    H, bg = 700, (42, 50, 66, 255)
    ref = ref.resize((int(ref.width * H / ref.height), H)); fr = fr.resize((int(fr.width * H / fr.height), H))
    W = Image.new("RGBA", (ref.width + fr.width + 20, H + 30), bg)
    W.alpha_composite(ref, (0, 30)); W.alpha_composite(fr, (ref.width + 20, 30))
    d = ImageDraw.Draw(W)
    d.text((8, 8), "user lineup (Showdown-4K-outfits-front.png)", fill="white")
    d.text((ref.width + 28, 8), "packed idle frame (3/4 fight camera)", fill="white")
    out = fighter_dir(cid) / "_compare_idle.png"
    W.convert("RGB").save(out); print(out)


def cmd_face(cid, keys=("idle", "heavy_s", "kick", "super_s")):
    """Face close-ups (head-centred crops from heads.json) next to the face in the user's lineup render."""
    from PIL import Image, ImageDraw
    from cutout import fname
    src = fighter_dir(cid)
    heads = json.loads((src / "heads.json").read_text())
    ref = Image.open(SRC / "Showdown-4K-outfits-front.png").convert("RGBA")
    i = LINEUP.index(cid)
    col, row = i % 5, i // 5
    y0 = (96, 784, 1472)[row]
    cell = ref.crop((col * 768, y0, col * 768 + 768, y0 + 610))
    a = np.asarray(cell)[..., :3].astype(int)
    bgc = a[5, 5]
    ys, xs = np.nonzero(np.abs(a - bgc).sum(2) > 40)
    top = ys.min()
    cx = int(np.median(xs[ys < top + 60]))
    T = 300
    tiles = [("lineup", cell.crop((cx - 70, top - 10, cx + 70, top + 130)).resize((T, T), Image.LANCZOS))]
    for k in keys:
        if k not in heads or not (src / "outfit" / fname(k)).exists():
            continue
        x, y, hs = heads[k]
        r = hs * 1.1
        im = Image.open(src / "outfit" / fname(k)).convert("RGBA").crop((int(x - r), int(y - r), int(x + r), int(y + r)))
        tiles.append((k, im.resize((T, T), Image.LANCZOS)))
    W = Image.new("RGBA", (T * len(tiles), T + 20), (42, 50, 66, 255))
    for j, (k, t) in enumerate(tiles):
        W.alpha_composite(t, (j * T, 20))
        ImageDraw.Draw(W).text((j * T + 4, 4), k, fill="white")
    out = src / "_face.png"
    W.convert("RGB").save(out); print(out)


def _tile(path, tw, box=(62, 60, 962, 960)):
    from PIL import Image
    im = Image.open(path)
    bg = Image.new("RGBA", im.size, (236, 232, 224, 255)); bg.alpha_composite(im)
    return bg.convert("RGB").crop(box).resize((tw, tw), Image.LANCZOS)


def cmd_sheet(cid, keys=None):
    from cutout import fname, keys_for
    from PIL import Image, ImageDraw
    keys = keys or [k for k in ["idle", "walk1", "walk3", "crouch", "jump", "block", "hit", "light", "med_w", "med_s",
                                "heavy_w", "heavy_s", "kick", "cr_heavy", "j_attack", "super_w", "super_s", "victory"]
                    if k in keys_for(cid)]
    keys = [k for k in keys if (fighter_dir(cid) / "outfit" / fname(k)).exists()]
    src = fighter_dir(cid)
    tw, n = 230, len(keys)
    sheet = Image.new("RGB", (tw * 9, (tw + 16) * 2 * math.ceil(n / 9)), "white")
    for i, k in enumerate(keys):
        for li, layer in enumerate(("outfit", "base")):
            p = src / layer / fname(k)
            if not p.exists():
                continue
            row = (i // 9) * 2 + li
            sheet.paste(_tile(p, tw), (i % 9 * tw, row * (tw + 16) + 14))
            ImageDraw.Draw(sheet).text((i % 9 * tw + 3, row * (tw + 16)), f"{k} ({layer})", fill=(200, 0, 0))
    out = src / "_sheet.png"
    sheet.save(out); print(out)


def cmd_seq(cid, prefix, step=1):
    """Consecutive frames of one transition / loop (key, in-betweens, key) side by side: popping shows at once."""
    from cutout import fname, plan
    from PIL import Image, ImageDraw
    names = [n for n, _ in plan(cid)]
    a, _, b = prefix.partition(">")
    if b:
        seq = [a] + [n for n in names if n.startswith(prefix + "~")] + [b]
    else:
        seq = sorted([n for n in names if n.startswith(prefix + "~")])
    seq = seq[::step]
    src = fighter_dir(cid)
    tw = 200
    cols = min(12, len(seq))
    sheet = Image.new("RGB", (tw * cols, (tw + 14) * math.ceil(len(seq) / cols)), "white")
    for i, n in enumerate(seq):
        p = src / "outfit" / fname(n)
        if p.exists():
            sheet.paste(_tile(p, tw), (i % cols * tw, i // cols * (tw + 14) + 14))
            ImageDraw.Draw(sheet).text((i % cols * tw + 3, i // cols * (tw + 14)), n[-14:], fill=(200, 0, 0))
    out = src / f"_seq_{prefix.replace('>', '_to_')}.png"
    sheet.save(out); print(out)


if __name__ == "__main__":
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["build", "pack", "sheet", "seq", "finish", "detect", "compare", "face"])
    ap.add_argument("target", nargs="?")
    ap.add_argument("prefix", nargs="?")
    ap.add_argument("--from", dest="start", default="prep", choices=STAGES)
    ap.add_argument("--to", default="render", choices=STAGES)
    ap.add_argument("--only")
    ap.add_argument("--keys", help="sheet: comma-separated frame names")
    a = ap.parse_args()
    if a.cmd == "detect":
        cmd_detect(Path(a.target))
    elif a.cmd == "build":
        cmd_build(a.target, a.start, a.only.split(",") if a.only else None, a.to)
    elif a.cmd == "pack":
        cmd_pack(a.target)
    elif a.cmd == "sheet":
        cmd_sheet(a.target, a.keys.split(",") if a.keys else None)
    elif a.cmd == "face":
        cmd_face(a.target)
    elif a.cmd == "compare":
        cmd_compare(a.target)
    elif a.cmd == "seq":
        cmd_seq(a.target, a.prefix)
    else:
        cmd_finish()
