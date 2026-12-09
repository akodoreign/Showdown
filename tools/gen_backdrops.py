"""Painted stage backdrops (SDXL on ComfyUI, port 8188) with a depth map for 2.5D parallax in js/backdrop.js.

Each stage is ONE wide painting framed from a fixed reference camera (REF below, matching the fight camera's
home position). A synthetic depth guide (flat ground plane + far horizon) fixes the horizon and the fighters'
foot line in the composition; Depth Anything V2 then measures the finished painting, calibrated so the painted
ground lies exactly on the game's floor plane. The shader re-projects the painting for the moving camera, so the
foreground ground stays under the fighters' feet while the far scenery scrolls slower, like layered 2D stages.

  python tools/gen_backdrops.py paint <id|all> [seed ...]   queue paintings -> art/backdrops/<id>_<seed>.png (via sync)
  python tools/gen_backdrops.py sync                         copy finished paintings from ComfyUI's output folder
  python tools/gen_backdrops.py sheet                        contact sheet of all candidates (art/backdrops/_sheet.png)
  python tools/gen_backdrops.py pick <id> <seed> [--horizon r]   depth + pack -> assets/stages/<id>.webp, <id>_depth.png
                                                             (r: horizon row 0..1 when the automatic fit is off)
  python -X utf8 tools/gen_backdrops.py layers <id|all>       export rigid scenery layers from the selected paintings
"""
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_sprites as gs  # noqa: E402  (ComfyUI plumbing)

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art" / "backdrops"
OUT = ROOT / "assets" / "stages"
COMFY_OUT = gs.COMFY_OUT.parent / "showdown_bg"
DEPTH_PY = r"C:\AI\comfy-3d\venv\Scripts\python.exe"     # has torch + transformers (Depth Anything V2)

# Reference camera + image frame (keep in sync with js/backdrop.js)
REF = dict(x=0.0, y=1.7, z=9.0, tx=1.32, top=0.57, bot=-0.53)   # image spans tan x in [-tx, tx], tan y in [bot, top]
W0, H0 = 1536, 640          # first pass (2.4 : 1, an SDXL bucket)
HIRES = 1.75                # second pass -> 2688 x 1120
K_INV = 2.0                 # depth encoding: byte = 255 * min(1, K_INV / distance)

STYLE = ("masterpiece, best quality, very aesthetic, scenery, no humans, fighting game stage background, wide "
         "panorama, hand-painted 1990s arcade background art, painterly, richly detailed, atmospheric perspective, "
         "feudal japan, level eye-height rectilinear view, straight walls and plumb verticals across the frame, "
         "flat open ground filling the lower half of the picture, landmarks in the distance")
NEG = ("people, person, character, 1girl, 1boy, animal close-up, text, logo, watermark, signature, ui, frame, border, "
       "lowres, worst quality, blurry, jpeg artifacts, aerial view, top-down view, isometric, diorama, floating island, "
       "(fishbowl lens:1.25), (fisheye:1.25), barrel distortion, ultra-wide lens distortion, bent walls, "
       "bowed verticals, curved horizon, tilted horizon, split screen")
WALL_NEG = NEG.removeprefix("people, person, character, 1girl, 1boy, ") + (
    ", close-up people, foreground soldiers, foreground obstacles, diagonal walkway, wall receding into a vanishing "
    "point, road into the distance, buildings blocking the horizon, oversized foreground sentries, lettering"
)
TOMB_NEG = NEG + ", skulls, gore, blood splatter, corpses, bones on the floor, modern objects, readable writing, sky, clouds"
STAGES = {
    "kaiu_wall": (
        "perfect side-on east-to-west view from atop an immense feudal Japanese defensive wall facing the Shadowlands; "
        "(long straight horizontal stone battlement walk, runs from the left edge to the right edge:1.45), "
        "empty flat broad charcoal flagstone fighting platform fills lower 46 percent of the picture, "
        "low continuous waist-high dark granite crenellated stone parapet across the center, "
        "a few deep crab-blue and red heraldic banners and braziers tucked behind the parapet; "
        "beyond the wall a vast cursed enemy valley below the horizon, tiny opposing forces in distant silhouette, "
        "siege camps and scattered fires, black mountain ridges, layered purple storm clouds, rich blood orange dusk "
        "at the horizon, deep indigo sky, cool slate-gray ash falling through the valley; "
        "readable gentle warm light on the unobstructed foreground floor, epic painted video game environment"
    ),
    "kakita_garden": "elegant dueling garden of a noble court, raked white sand courtyard, cherry blossom trees in full "
                     "bloom, falling petals, koi pond, stone lanterns, graceful white and pale blue pavilion, soft "
                     "spring sky, flat raked sand foreground",
    "dragon_monastery": "wide flat grey flagstone courtyard filling the lower half of the picture, mountain monastery terrace above a sea of clouds, tall green-roofed pagoda in the distance, gnarled pine trees, distant snowy peaks, prayer flags, morning light",
    "lion_ford": "japanese army war camp beside a wide river, rows of white jinmaku camp curtains and tents, tall golden yellow nobori banners with lion crests, wooden palisade, distant hills, bright afternoon sun, flat sandy riverbank foreground",
    "phoenix_temple": "temple courtyard of the sacred flame, vermilion lacquered temple halls with golden roof "
                      "ornaments, giant bronze brazier with roaring fire, phoenix statues, red and orange sunset sky, "
                      "flat stone courtyard foreground",
    "scorpion_rooftops": "tiled rooftops of a crowded city at night, countless glowing red paper lanterns, full moon, "
                         "distant castle silhouette, dark purple night sky, wide flat dark tiled rooftop terrace "
                         "foreground",
    "unicorn_steppe": "vast open grassland steppe camp, round felt tents, herds of horses in the far distance, purple "
                      "banners on tall poles, huge sky with towering clouds, golden grass foreground",
    "river_bridge": "quiet herb-growing village by a clear river, red arched wooden bridge, thatched farmhouses, bamboo "
                    "groves, green hills, morning mist, flat packed-earth riverside path foreground",
    "tomb_of_iuchiban": "wide flat level floor of worn grey-green granite slabs with a grid of thin carved channels "
        "filling the lower half of the picture, a large inlaid jade seal circle in the floor, a colonnade of massive "
        "square stone pillars with green jade seal plaques and hanging jade chains, iron lanterns with green flames, "
        "behind the pillars one very long two-storey stone hallway seen from the side running across the whole picture, "
        "lined with wall blade slots, hanging pendulum blades, rows of dart holes, fire vents and spike grates, an arch "
        "in the middle of the hallway opening onto a giant carved stone door with four empty mask-shaped sockets and a "
        "chained sarcophagus, vaulted cavern ceiling with hanging roots, a thin shaft of pale light from a crack above, "
        "deep blood red haze, cold jade green and deep blood red palette, ominous ancient underground tomb",
    "squid_shrine": "wide flat wet grey stone shore with tide pools filling the lower half of the picture, a small red torii gate standing in the sea far away, little shrine on a distant rocky islet, sheer cliffs, pirate junk ships at anchor on the horizon, bright blue sky, white clouds",
    "plains_of_thunder": "wide flat cracked dark earth battlefield filling the lower half of the picture, broken torii gate in the distance, dead twisted trees, abandoned broken spears and banners, faint glowing green taint in the earth, purple lightning storm clouds, night",
}
SEEDS = (111, 222, 333)


SPAN = REF["top"] - REF["bot"]   # vertical extent of every frame in tan units; "top" is chosen per painting


def ground_rows(h, top=REF["top"]):
    """tan(y) of each image row and the ground distance it shows (inf above the horizon)."""
    ty = top - (np.arange(h) + 0.5) / h * SPAN
    dist = np.where(ty < -1e-4, REF["y"] / np.maximum(1e-4, -ty), np.inf)
    return ty, dist


def depth_guide(w=W0, h=H0):
    """MiDaS-style guide (near = white): the floor plane up to the horizon, a soft band of far scenery above it."""
    _, dist = ground_rows(h)
    row = np.where(np.isfinite(dist), np.clip(K_INV * 2.2 / np.where(np.isfinite(dist), dist, 1), 0, 1) ** 0.6, 0)
    g = np.repeat(row[:, None], w, 1)
    hz = int(REF["top"] / (REF["top"] - REF["bot"]) * h)
    band = np.zeros_like(g)
    band[int(hz * 0.45):hz] = 0.12                                 # distant hills / buildings sit on the horizon
    g = np.maximum(g, band)
    return Image.fromarray((g * 255).astype(np.uint8)).convert("RGB").filter(ImageFilter.GaussianBlur(3))


def graph(guide, pos, seed, prefix, negative=NEG):
    w2, h2 = int(W0 * HIRES) // 64 * 64, int(H0 * HIRES) // 64 * 64
    return {
        "1": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": gs.CKPT}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": pos}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": negative}},
        "8": {"class_type": "ControlNetLoader", "inputs": {"control_net_name": "controlnet-union-sdxl-1.0-promax.safetensors"}},
        "9": {"class_type": "SetUnionControlNetType", "inputs": {"control_net": ["8", 0], "type": "depth"}},
        "10": {"class_type": "LoadImage", "inputs": {"image": guide}},
        "11": {"class_type": "ControlNetApplyAdvanced", "inputs": {"positive": ["6", 0], "negative": ["7", 0],
               "control_net": ["9", 0], "image": ["10", 0], "strength": 0.8, "start_percent": 0.0, "end_percent": 0.6}},
        "15": {"class_type": "EmptyLatentImage", "inputs": {"width": W0, "height": H0, "batch_size": 1}},
        "16": {"class_type": "KSampler", "inputs": {"model": ["1", 0], "positive": ["11", 0], "negative": ["11", 1],
               "latent_image": ["15", 0], "seed": seed, "steps": 28, "cfg": 6.0, "sampler_name": "dpmpp_2m",
               "scheduler": "karras", "denoise": 1.0}},
        "17": {"class_type": "LatentUpscale", "inputs": {"samples": ["16", 0], "upscale_method": "bislerp",
               "width": w2, "height": h2, "crop": "disabled"}},
        "18": {"class_type": "KSampler", "inputs": {"model": ["1", 0], "positive": ["6", 0], "negative": ["7", 0],
               "latent_image": ["17", 0], "seed": seed + 1, "steps": 22, "cfg": 5.5, "sampler_name": "dpmpp_2m",
               "scheduler": "karras", "denoise": 0.5}},
        "19": {"class_type": "VAEDecodeTiled", "inputs": {"samples": ["18", 0], "vae": ["1", 2], "tile_size": 1024,
               "overlap": 64, "temporal_size": 64, "temporal_overlap": 8}},
        "21": {"class_type": "SaveImage", "inputs": {"images": ["19", 0], "filename_prefix": prefix}},
    }


def cmd_paint(ids, seeds):
    gu = gs.upload(depth_guide(), "sd_bg_guide.png")
    n = 0
    for sid in ids:
        for s in seeds:
            if any(COMFY_OUT.glob(f"{sid}_{s}_*.png")):
                continue
            style = STYLE.replace("no humans, ", "") if sid == "kaiu_wall" else STYLE
            gs.queue(graph(gu, f"{style}, {STAGES[sid]}", s, f"showdown_bg/{sid}_{s}",
                           WALL_NEG if sid == "kaiu_wall" else TOMB_NEG if sid == "tomb_of_iuchiban" else NEG))
            n += 1
    print(n, "paintings queued")


def cmd_sync():
    ART.mkdir(parents=True, exist_ok=True)
    n = 0
    for f in sorted(COMFY_OUT.glob("*.png")) if COMFY_OUT.exists() else []:
        name = f.name.rsplit("_", 2)[0]
        out = ART / f"{name}.png"
        if not out.exists() or out.stat().st_mtime < f.stat().st_mtime:
            Image.open(f).convert("RGB").save(out); n += 1
    print("synced", n)


def cmd_sheet():
    ims = sorted(p for p in ART.glob("*_*.png") if not p.name.startswith("_") and "_depth" not in p.name)
    cols = 3; tw, th = 640, 267
    sheet = Image.new("RGB", (tw * cols, th * ((len(ims) + cols - 1) // cols)), "black")
    for i, p in enumerate(ims):
        t = Image.open(p).convert("RGB").resize((tw, th))
        ImageDraw.Draw(t).text((6, 4), p.stem, fill=(255, 40, 40))
        sheet.paste(t, (i % cols * tw, i // cols * th))
    sheet.save(ART / "_sheet.png"); print(ART / "_sheet.png", len(ims))


DEPTH_SCRIPT = r'''
import sys, numpy as np
from PIL import Image
from transformers import pipeline
import os  # DEPTH_DEVICE=-1 runs on the CPU (when the GPU is busy, e.g. with the local LLM)
p = pipeline("depth-estimation", model="depth-anything/Depth-Anything-V2-Base-hf", device=int(os.environ.get("DEPTH_DEVICE", "0")))
im = Image.open(sys.argv[1]).convert("RGB")
d = np.asarray(p(im)["predicted_depth"].squeeze().cpu().numpy(), dtype=np.float32)
np.save(sys.argv[2], d)
'''


def blur(a, sigma):
    """Separable Gaussian blur of a float array (edge-padded)."""
    r = int(3 * sigma)
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2); k /= k.sum()
    p = np.pad(a, r, mode="edge")
    p = np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), 0, p)
    return np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), 1, p)


def cmd_pick(sid, seed):
    src = ART / f"{sid}_{seed}.png"
    im = Image.open(src).convert("RGB")
    tmp = ART / "_depth_tmp.npy"; scr = ART / "_depth_tmp.py"
    scr.write_text(DEPTH_SCRIPT)
    subprocess.run([DEPTH_PY, "-I", str(scr), str(src), str(tmp)], check=True)
    disp = np.load(tmp); tmp.unlink(); scr.unlink()
    h, w = disp.shape
    disp = np.asarray(Image.fromarray(disp).resize((w, h)), dtype=np.float32)
    # horizon: on a flat floor disparity falls linearly to zero at the horizon row, so a line fitted to the bottom
    # rows (always floor in these compositions) finds where this painting's horizon really is; the stage's frame
    # is shifted to match it (SDXL does not always follow the composition guide)
    b = float(np.percentile(disp, 0.5))                              # the far end: sky / horizon = infinity
    cen = np.median(disp[:, int(w * 0.25):int(w * 0.75)], axis=1) - b
    fr = np.arange(int(h * 0.8), int(h * 0.97))
    sl, ic = np.polyfit(fr, cen[fr], 1)
    hr = float(np.clip(-ic / sl / h, 0.42, 0.62)) if sl > 0 else REF["top"] / SPAN
    if "--horizon" in sys.argv:          # set by eye when the fit is fooled (reflections, surf, tall grass)
        hr = float(sys.argv[sys.argv.index("--horizon") + 1])
    top = hr * SPAN
    _, dist = ground_rows(h, top)
    feet = int((top + REF["y"] / REF["z"]) / SPAN * h)
    rows = np.arange(feet, int(h * 0.97))
    a = float(np.median(cen[rows] * dist[rows]))                    # scale only, fitted on the floor rows
    print(f"{sid}_{seed}: horizon row {hr:.2f}, foot line {feet / h:.2f}")
    inv = np.clip((disp - b) / a, 1.0 / 400.0, 1.0 / 1.5)          # 1 / distance from the reference camera
    ginv = np.where(np.isfinite(dist), 1.0 / np.where(np.isfinite(dist), dist, 1.0), 0.0)[:, None]
    # floor nearer than SCENE_D is exact floor-plane geometry; everything farther (the rest of the floor and all the
    # scenery) sits at SCENE_D or beyond with a smoothed depth, so a +-3 m camera pan gives gentle layered parallax
    # instead of tearing at object edges
    SCENE_D = 25.0
    r_far = int((top + REF["y"] / SCENE_D) / SPAN * h)
    inv = blur(np.minimum(inv, 1.0 / SCENE_D), h / 40)
    inv[r_far:] = ginv[r_far:]
    q = np.clip(K_INV * inv, 0, 1)
    dimg = Image.fromarray((q * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5))
    OUT.mkdir(parents=True, exist_ok=True)
    im.save(OUT / f"{sid}.webp", "WEBP", quality=90, method=6)
    dimg.resize((w // 2, h // 2), Image.BILINEAR).save(OUT / f"{sid}_depth.png")
    meta_p = OUT / "stages.json"
    meta = json.loads(meta_p.read_text()) if meta_p.exists() else {}
    meta[sid] = {"seed": int(seed), "fit": [float(a), float(b)], "top": round(top, 4), "bot": round(top - SPAN, 4)}
    meta_p.write_text(json.dumps(meta, indent=1))
    print("stage", sid, seed, "fit", round(float(a), 3), round(float(b), 3))


def split_kakita(sid, painting):
    """Separate the garden's whole gate and wall from the canopy along the roof silhouette."""
    import cv2

    w, h = painting.size
    # Pixel landmarks in the selected panorama. Keep eaves, lanterns and their shadows with the wall.
    roof = [
        (0, 257), (1098, 256), (1105, 223), (1078, 224), (1040, 182), (1009, 151),
        (997, 132), (978, 96), (989, 96), (982, 73), (1021, 88), (1076, 97),
        (1146, 105), (1184, 104), (1200, 108), (1355, 110), (1487, 108), (1592, 104),
        (1650, 96), (1716, 85), (1768, 69), (1764, 91), (1773, 90), (1766, 105),
        (1751, 132), (1727, 148), (1697, 177), (1640, 231), (1629, 223), (1629, 255),
        (2020, 255), (2360, 256), (2688, 257), (2688, 1088), (0, 1088),
    ]
    alpha = Image.new("L", (w, h))
    ImageDraw.Draw(alpha).polygon([(round(x * w / 2688), round(y * h / 1088)) for x, y in roof], fill=255)
    middle = painting.copy()
    middle.putalpha(alpha.filter(ImageFilter.GaussianBlur(0.8)))
    middle.save(OUT / f"{sid}_middle.webp", quality=93, method=6)

    # Only the upper rows can show behind the wall. Reconstruct the covered canopy, including the
    # extra pixels revealed to the left and right as the two layers move at different rates.
    band = round(h * 0.29)
    colors = np.asarray(painting)[:band].copy()
    covered = np.asarray(alpha)[:band].copy()
    wall_row = round(h * 251 / 1088)
    covered[wall_row:] = 0
    covered = cv2.dilate(covered, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (63, 41)))
    for y, row in enumerate(covered[:wall_row]):
        coords = np.flatnonzero(row)
        if len(coords) and len(coords) < w:
            left, right = int(coords[0]), int(coords[-1])
            pick = np.arange(left, right + 1)
            period = max(1, right - left)
            mix = (pick - left)[:, None] / period
            left_x = np.clip(left - 12 - ((pick - left) * 0.65).astype(int), 0, w - 1)
            right_x = np.clip(right + 12 + ((right - pick) * 0.65).astype(int), 0, w - 1)
            left_sample = colors[y, left_x]
            right_sample = colors[y, right_x]
            if left == 0:
                left_sample = right_sample
            if right == w - 1:
                right_sample = left_sample
            # Carry nearby tree color into the masked strip. A narrow inpaint handles the roof edge.
            colors[y, left:right + 1] = np.round(left_sample * (1 - mix) + right_sample * mix)
    edge = covered - cv2.erode(covered, np.ones((11, 11), dtype=np.uint8))
    colors[:wall_row] = cv2.inpaint(colors[:wall_row], edge[:wall_row], 4, cv2.INPAINT_TELEA)
    # Extend vertically under the wall's tiled cap for the few pixels where the layers could reveal a gap.
    colors[wall_row:] = colors[2 * wall_row - band:wall_row][::-1]
    far = Image.new("RGB", (w, h), tuple(int(c) for c in colors[-1].mean(axis=0)))
    far.paste(Image.fromarray(colors), (0, 0))
    far.save(OUT / f"{sid}_far.webp", quality=93, method=6)
    return {"center": 0.57, "floor": 0.435, "middleFollow": 0.45, "farFollow": 0.12}


def cmd_layers(which):
    from stage_layers import PROFILES, export

    meta_file = OUT / "stages.json"
    stages = json.loads(meta_file.read_text(encoding="utf-8"))
    ids = [sid for sid in stages if sid in PROFILES or sid == "kakita_garden"] if which == "all" else [which]
    for sid in ids:
        stage = stages[sid]
        filename = PROFILES.get(sid, {}).get("source", f"{sid}_{stage['seed']}.png")
        painting = Image.open(ART / filename).convert("RGB")
        if sid == "kakita_garden":
            stage["layers"] = split_kakita(sid, painting)
        else:
            stage["layers"] = export(painting, PROFILES[sid],
                                     OUT / f"{sid}_middle.webp", OUT / f"{sid}_far.webp")
            if "source" in PROFILES[sid]:
                stage["layers"]["source"] = filename
        print("stage layers", sid, *painting.size, flush=True)
    meta_file.write_text(json.dumps(stages, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "paint":
        arg = sys.argv[2] if len(sys.argv) > 2 else "all"
        cmd_paint(list(STAGES) if arg == "all" else arg.split(","), [int(x) for x in sys.argv[3:]] or SEEDS)
    elif cmd == "sync":
        cmd_sync()
    elif cmd == "sheet":
        cmd_sheet()
    elif cmd == "pick":
        cmd_pick(sys.argv[2], sys.argv[3])
    elif cmd == "layers":
        cmd_layers(sys.argv[2])
