"""Reference images for the 3D fighters (Hunyuan3D input): one isolated, complete figure per image, front view,
relaxed A-pose, no weapon, transparent background -- two layers per fighter, the same person in both:
  outfit  the fighter's full clothing and armor
  base    the lowest layer: simple white chest wraps and plain cloth shorts (what tears reveal)
SDXL on ComfyUI (8188) with IPAdapter locked to the fighter's baseline + ControlNet OpenPose (front A-pose).

  python tools/gen_refs3d.py queue <id|all> [seed ...]     -> ComfyUI jobs (front of the queue)
  python tools/gen_refs3d.py sync                           -> art/ref3d/<id>_<layer>_<seed>.png (RGBA)
  python tools/gen_refs3d.py sheet                          -> art/ref3d/_sheet.png
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_sprites as gs  # noqa: E402  (ComfyUI plumbing, prompts)
import rig2d  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
from workdir import stage  # noqa: E402
OUT = stage("ref3d")             # on E: while working (tools/workdir.py)
COMFY_OUT = gs.COMFY_OUT.parent / "showdown_ref3d"
SEEDS = (7, 77)

STYLE = ("masterpiece, best quality, very aesthetic, full body, solo, one single person, front view, standing "
         "straight, symmetrical A-pose, arms relaxed slightly away from the body, empty open hands, looking at viewer, "
         "feet slightly apart, whole figure visible from head to feet, plain white background, simple background, "
         "anime style, clean lineart, cel shading, even soft lighting")
NEG = (gs.NEG + ", weapon, sword, spear, staff, club, bow, holding, dynamic pose, action pose, side view, "
       "three quarter view, cropped feet, shadow on floor, character sheet, reference sheet, turnaround, "
       "multiple views, two people, three people, duplicate, clones, lineup")
BASE = ("bare arms, bare shoulders, bare legs, barefoot, wearing only plain white cloth chest wraps (sarashi bandages "
        "wound around the chest and stomach) and plain white cloth shorts, modest martial arts undergarments, "
        "no kimono, no robe, no jacket, natural skin tone")
BASE_NEG = ", kimono, robe, hakama, jacket, coat, sleeves, armor, dress, skirt, cape, sash"
BASE_SEEDS = (8, 88, 9, 99)


def strip_weapon(desc):
    out = []
    for part in desc.split(", "):
        if any(w in part for w in ("holding", "wielding", "barehanded", "fists raised", "quiver", "weapon")):
            continue
        out.append(part)
    return ", ".join(out)


def look(desc):
    """The person (sex, age, build, face, hair) without the clothes, for the base layer."""
    keep = []
    for part in desc.split(", "):
        p = part.lower()
        if any(w in p for w in ("kimono", "hakama", "armor", "robe", "obi", "scarf", "sash", "gauntlet", "plates",
                                "shoulder", "skirt", "collar", "trim", "quiver", "pouch", "gourd", "hat", "holding",
                                "wielding", "barehanded", "fists", "sleeve", "leggings", "boots", "weapon")):
            continue
        keep.append(part)
    return ", ".join(keep)


def a_pose_guide():
    """OpenPose (COCO-18) for a front A-pose, sized to the sprite frame's figure."""
    cx, top = 512, 170
    H = 760                                              # nose to ankles
    J = {"nose": (cx, top), "neck": (cx, top + 0.13 * H), "rsho": (cx - 0.13 * H, top + 0.15 * H),
         "lsho": (cx + 0.13 * H, top + 0.15 * H), "relb": (cx - 0.19 * H, top + 0.33 * H), "lelb": (cx + 0.19 * H, top + 0.33 * H),
         "rwri": (cx - 0.24 * H, top + 0.5 * H), "lwri": (cx + 0.24 * H, top + 0.5 * H),
         "rhip": (cx - 0.07 * H, top + 0.5 * H), "lhip": (cx + 0.07 * H, top + 0.5 * H),
         "rkne": (cx - 0.08 * H, top + 0.75 * H), "lkne": (cx + 0.08 * H, top + 0.75 * H),
         "rank": (cx - 0.09 * H, top + H), "lank": (cx + 0.09 * H, top + H),
         "reye": (cx - 0.03 * H, top - 0.02 * H), "leye": (cx + 0.03 * H, top - 0.02 * H),
         "rear": (cx - 0.06 * H, top), "lear": (cx + 0.06 * H, top)}
    im = Image.new("RGB", (1024, 1024), (0, 0, 0)); d = ImageDraw.Draw(im)
    xy = [J[k] for k in rig2d.ORDER]
    for i, (a, b) in enumerate(rig2d.LIMBS):
        d.line([xy[a - 1], xy[b - 1]], fill=tuple(int(c * 0.6) for c in rig2d.COLORS[i]), width=10)
    for i, p in enumerate(xy):
        d.ellipse([p[0] - 6, p[1] - 6, p[0] + 6, p[1] + 6], fill=tuple(rig2d.COLORS[i]))
    return im


def gs_bust(cid):
    """The neutral dialogue bust on white, as the identity reference for the base layer."""
    b = Image.open(gs.BUSTS / cid / "neutral.png").convert("RGBA")
    bg = Image.new("RGBA", (1024, 1024), (255, 255, 255, 255))
    b = b.resize((int(b.width * 1024 / b.height), 1024))
    bg.alpha_composite(b, ((1024 - b.width) // 2, 0))
    return bg.convert("RGB")


def figures(path, strict=False):
    """How many separate figures an RGBA reference holds (big alpha components): Hunyuan needs exactly one."""
    import cv2
    a = (np.asarray(Image.open(path).convert("RGBA"))[..., 3] > 128).astype(np.uint8)
    n, _, st, _ = cv2.connectedComponentsWithStats(a, connectivity=8)
    areas = sorted((st[i, cv2.CC_STAT_AREA] for i in range(1, n)), reverse=True)
    count = sum(1 for x in areas if areas and x >= 0.25 * areas[0])
    ys, xs = np.nonzero(a)
    if strict and len(xs) and (xs.max() - xs.min()) > 0.65 * (ys.max() - ys.min()):
        count = max(count, 2)                   # touching bare figures in a row: wider than one A-pose
    return count


def good(cid, layer, seeds):
    """The first seed whose reference exists and shows one figure, or None."""
    for s in seeds:
        p = OUT / f"{cid}_{layer}_{s}.png"
        if p.exists() and figures(p, strict=(layer == "base")) == 1:
            return p.stem
    return None


def cmd_queue(ids, seeds):
    pose = gs.upload(a_pose_guide(), "sd_ref3d_apose.png")
    n = 0
    for cid in ids:
        base = Image.open(gs.ART / cid / "baseline.png").convert("RGBA")
        flat = Image.new("RGBA", base.size, (255, 255, 255, 255)); flat.alpha_composite(base)
        ref = gs.upload(flat.convert("RGB"), f"sd_ref3d_base_{cid}.png")
        # the base layer takes its identity from the dialogue bust (face, hair), not the clothed baseline
        bust = gs.upload(gs_bust(cid), f"sd_ref3d_bust_{cid}.png")
        for layer, desc in (("outfit", strip_weapon(gs.DESC[cid])), ("base", look(gs.DESC[cid]) + ", " + BASE)):
            if layer == "base" and good(cid, "base", BASE_SEEDS):
                continue                                   # already has a usable single-figure base
            for s in (seeds if layer == "outfit" else BASE_SEEDS):
                if any(COMFY_OUT.glob(f"{cid}_{layer}_{s}_rgb_*.png")):
                    continue
                g = gs.graph(ref if layer == "outfit" else bust, pose, None, f"{STYLE}, {desc}", s,
                             0.75 if layer == "outfit" else 0.32, f"showdown_ref3d/{cid}_{layer}_{s}", "linear")
                g["7"]["inputs"]["text"] = NEG + (BASE_NEG if layer == "base" else "")
                gs.queue(g, front=True); n += 1
    print(n, "reference jobs queued")


def cmd_sync():
    OUT.mkdir(parents=True, exist_ok=True)
    n = 0
    for f in sorted(COMFY_OUT.glob("*_rgb_*.png")) if COMFY_OUT.exists() else []:
        name = f.name.rsplit("_rgb_", 1)[0]
        mask = f.with_name(f.name.replace("_rgb_", "_mask_"))
        if not mask.exists():
            continue
        out = OUT / f"{name}.png"
        if out.exists() and out.stat().st_mtime >= f.stat().st_mtime:
            continue
        im = Image.open(f).convert("RGB"); im.putalpha(Image.open(mask).convert("L")); im.save(out); n += 1
    print("synced", n)


def cmd_sheet():
    ims = sorted(OUT.glob("*_*_*.png"))
    cols = 8; tw = 220
    sheet = Image.new("RGB", (cols * tw, ((len(ims) + cols - 1) // cols) * (tw + 14)), "white")
    for i, p in enumerate(ims):
        im = Image.open(p).convert("RGBA"); bg = Image.new("RGBA", im.size, "white"); bg.alpha_composite(im)
        sheet.paste(bg.convert("RGB").resize((tw, tw)), (i % cols * tw, i // cols * (tw + 14) + 14))
        ImageDraw.Draw(sheet).text((i % cols * tw + 3, i // cols * (tw + 14)), p.stem, fill=(200, 0, 0))
    sheet.save(OUT / "_sheet.png"); print(OUT / "_sheet.png", len(ims))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "queue":
        arg = sys.argv[2] if len(sys.argv) > 2 else "all"
        cmd_queue(list(gs.ROSTER) if arg == "all" else arg.split(","), [int(x) for x in sys.argv[3:]] or SEEDS)
    elif cmd == "sync":
        cmd_sync()
    elif cmd == "sheet":
        cmd_sheet()
