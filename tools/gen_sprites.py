"""Shared fighter data and ComfyUI (SDXL, port 8188) plumbing.

The per-frame SDXL sprite pipeline that used to live here is retired: fighters are animated by tools/cutout.py
(and the 3D pass). Still used: DESC / NEG prompts, frames_for / pose_name (the frame list), and the ComfyUI
helpers req / upload / graph / queue (tools/gen_refs3d.py, tools/gen_backdrops.py).
"""
import json
import sys
import time
import uuid
import urllib.parse
import urllib.request
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rig2d  # noqa: E402

API = "http://127.0.0.1:8188"
COMFY_OUT = Path(r"C:\AI\StabilityMatrix\Images\Text2Img\showdown")   # where SaveImage writes (prefix showdown/...)
ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art" / "sprites"
BUSTS = ROOT / "assets" / "busts"
ROSTER = {r["id"]: r for r in json.loads((ROOT / "tools" / "_cache" / "roster.json").read_text())}
PACK = 768            # packed frame size (sharp at the close fight camera)
CKPT = "waiIllustriousSDXL_v170.safetensors"

STYLE = ("masterpiece, best quality, very aesthetic, full body, solo, fighting game character sprite, anime style, "
         "90s arcade fighting game art, cel shading, clean lineart, feudal japan, plain white background, simple background")
NEG = ("lowres, worst quality, bad anatomy, bad hands, extra digits, extra limbs, extra arms, multiple weapons, "
       "cropped, out of frame, head out of frame, feet out of frame, text, signature, watermark, multiple views, "
       "multiple characters, scenery, detailed background, floor, shadow, frame, border, nsfw, from behind, back view, "
       "chibi, super deformed, close-up, portrait")
DESC = {
    "natsuko": "1girl, young female samurai scout, tanned skin, brown hair in a high ponytail, red headband, dark iron "
               "lamellar armor with red lacing over a navy blue kimono, dark navy hakama, holding a long yari spear",
    "rensei": "1boy, slender young male samurai duelist, pale skin, white hair tied high, blue eyes, pale blue kimono, "
              "light blue hakama, holding a katana with a red hilt",
    "gendo": "1boy, male samurai magistrate, messy black hair with a grey streak, round gold glasses, dark green kimono "
             "with gold crests, olive inner kimono, dark green hakama, dual wielding a katana and a short wakizashi",
    "shizue": "1girl, tall female samurai tactician, brown bob hair, red headband with a bow, golden yellow and black "
              "lamellar armor with gold flower crests, holding a katana",
    "haruki": "1boy, young male shugenja priest, messy brown hair, orange robes with gold phoenix pattern, blue under "
              "kimono, holding a long wooden bo staff",
    "mitsue": "1girl, female shinobi, long straight black hair, red eyes, sly smile, crimson kimono with black and gold "
              "obi, red neck scarf, black hakama, holding a tanto dagger",
    "tamotsu": "1boy, bearded middle-aged man, face visible, brown hair topknot, lavender silk robe with small white fur "
               "collar, gold trim, quiver at hip, holding one long japanese yumi bow",
    "sayo": "1girl, small young ronin herbalist, tanned skin, long brown hair, (wide light tan woven straw conical hat:1.2), patched brown kimono, "
            "green obi, herb pouch, holding a plain katana",
    "yosai": "1boy, lean athletic young monk, shaved head, blue swirling tattoos on head and forearms, closed light blue "
             "monk robe with black belt, bare shins with tattoos, barehanded martial artist, fists raised",
    "sachiko": "1girl, (holding a huge black iron-studded tetsubo war club in both hands:1.4), sturdy muscular female samurai, tan skin, brown bob hair, red headband, matte dark navy lamellar "
               "o-yoroi armor plates laced with red silk cords, large square iron shoulder guards, armored skirt plates, "
               "dark hakama, red gauntlets, sake gourd at hip, heavy club weapon",
    "yasurugi": "1boy, calm expressionless male samurai, grey-brown hair in a ponytail, grey-blue kimono, dark hakama, "
                "holding a katana",
    "shogen": "1boy, old male samurai general, wild grey hair, thick grey beard, red lacquered samurai armor with gold "
              "trim over a black kimono, holding a katana",
    "akuro": "1boy, menacing tattooed monk, long shaggy black hair, dark green robe with gold crest, dark tattoos on "
             "arms, barehanded martial artist, fists",
    "chihaya": "1girl, quick slender female pirate, black ponytail, white kimono, red obi, red under-collar, dark "
               "leggings, holding a short kodachi sword",
    "katsuo": "1boy, tall male pirate sorcerer, long straight black hair, cold eyes, white robes, dark red sash, "
              "holding a long nodachi sword",
}
PHRASE = {
    "idle": "fighting stance", "idle2": "fighting stance, breathing", "walk1": "walking forward", "walk2": "walking forward",
    "walk3": "walking forward", "walk4": "walking forward", "walk5": "walking forward", "walk6": "walking forward",
    "walk7": "walking forward", "walk8": "walking forward", "idle3": "fighting stance, breathing",
    "idle4": "fighting stance", "crouch": "crouching low, ready", "jump": "jumping, knees tucked",
    "block": "guarding, blocking", "cblock": "crouching guard", "hit": "recoiling in pain, hurt expression",
    "down": "knocked down, lying on the ground on back, defeated", "victory": "victory pose, triumphant, confident smile",
    "light": "quick slash", "med_w": "winding up a horizontal slash", "med_s": "horizontal slash, motion lines",
    "heavy_w": "raising weapon overhead", "heavy_s": "powerful downward slash, motion lines", "kick": "front kick, one knee raised, leg extended forward at waist height",
    "cr_light": "crouching low slash", "cr_heavy": "low sweeping attack", "j_attack": "jumping downward slash",
    "grab_w": "reaching out to grab", "grab_s": "throwing an opponent over shoulder",
    "super_w": "gathering power, glowing aura, intense expression", "super_s": "ultimate attack, glowing aura, motion lines",
}
ANIM_PHRASE = {
    "iai": "iaijutsu quick draw", "sheathe": "hand on sheathed sword, focused", "evade": "evasive sidestep",
    "rising": "rising upward slash, leaping", "throw": "throwing", "cast": "casting a spell, open palm, magic",
    "slam": "slamming weapon into the ground", "pray": "praying, meditating", "remedy": "drinking medicine",
    "thrust": "lunging thrust", "lunge": "lunging stab", "flurry": "rapid flurry of strikes", "spin": "spinning attack",
    "vanish": "crouching into the shadows", "lob": "underhand throw", "openarms": "arms open wide, singing",
    "command": "pointing forward, commanding", "roar": "roaring battle cry", "study": "adjusting glasses, studying",
    "point": "pointing accusingly", "charm": "holding up a charm", "pounce": "pouncing like a tiger",
    "breath": "breathing fire", "palm": "palm strike", "uppercut": "rising uppercut", "spinup": "spinning upward",
    "flip": "acrobatic flip", "draw": "drawing a bow", "grab": "grabbing", "heavy": "powerful overhead strike",
}
BASE = ["idle", "idle2", "walk1", "walk2", "walk3", "walk4", "crouch", "jump", "block", "cblock", "hit",
        "victory", "light", "med_w", "med_s", "heavy_w", "heavy_s", "kick", "cr_light", "cr_heavy", "j_attack",
        "grab_w", "grab_s", "super_w", "super_s"]
EXTRA_FRAMES = ["idle3", "idle4", "walk5", "walk6", "walk7", "walk8"]   # in-betweens for the idle / walk loops
BASE += EXTRA_FRAMES


def frames_for(cid):
    r = ROSTER[cid]
    out = list(BASE)
    for sp in r["specials"]:
        for s in ("_w", "_s"):
            n = sp["anim"] + s
            if n not in out:
                out.append(n)
    return out


def pose_name(cid, frame):
    if frame.startswith("super_"):
        anim = ROSTER[cid]["super"]["anim"]
        cand = anim + frame[5:]
        lib = rig2d.LIBS[rig2d.CLASS[ROSTER[cid]["weapon"]]]
        return cand if (cand in lib or cand in rig2d.A) else frame
    return frame


def phrase(frame):
    if frame in PHRASE:
        return PHRASE[frame]
    anim, _, ph = frame.rpartition("_")
    return ANIM_PHRASE.get(anim, "attacking") + (", winding up" if ph == "w" else ", motion lines")


# ------------------------------------------------------------------ ComfyUI plumbing
def req(path, data=None, ctype="application/json"):
    r = urllib.request.Request(API + path, data=data)
    if data is not None:
        r.add_header("Content-Type", ctype)
    for attempt in range(6 if data is None else 1):
        try:
            with urllib.request.urlopen(r, timeout=600) as f:
                return json.load(f)
        except (TimeoutError, OSError):
            if attempt == 5:
                raise
            time.sleep(5)


def upload(img, name):
    buf = BytesIO(); img.save(buf, "PNG")
    b = uuid.uuid4().hex
    body = (f'--{b}\r\nContent-Disposition: form-data; name="image"; filename="{name}"\r\nContent-Type: image/png\r\n\r\n'
            ).encode() + buf.getvalue() + f'\r\n--{b}\r\nContent-Disposition: form-data; name="overwrite"\r\n\r\ntrue\r\n--{b}--\r\n'.encode()
    u = req("/upload/image", body, "multipart/form-data; boundary=" + b)
    return "/".join(filter(None, (u.get("subfolder"), u["name"])))


WEAPON_CN = {"tetsubo": (1.15, 0.9)}   # (strength, end_percent) of the weapon guide; bulky weapons need a firmer push


def graph(ref, pose_img, weapon_img, pos, seed, ip_weight, prefix, ip_type="linear", ip_start=0.0, wcn=(0.9, 0.75)):
    g = {
        "1": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": CKPT}},
        "2": {"class_type": "IPAdapterModelLoader", "inputs": {"ipadapter_file": "ip-adapter-plus_sdxl_vit-h.safetensors"}},
        "3": {"class_type": "CLIPVisionLoader", "inputs": {"clip_name": "CLIP-ViT-H-14-laion2B-s32B-b79K.safetensors"}},
        "4": {"class_type": "LoadImage", "inputs": {"image": ref}},
        "5": {"class_type": "IPAdapterAdvanced", "inputs": {"model": ["1", 0], "ipadapter": ["2", 0], "image": ["4", 0],
              "weight": ip_weight, "weight_type": ip_type, "combine_embeds": "concat", "start_at": ip_start, "end_at": 1.0,
              "embeds_scaling": "V only", "clip_vision": ["3", 0]}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": pos}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": NEG}},
        "8": {"class_type": "ControlNetLoader", "inputs": {"control_net_name": "controlnet-union-sdxl-1.0-promax.safetensors"}},
        "9": {"class_type": "SetUnionControlNetType", "inputs": {"control_net": ["8", 0], "type": "openpose"}},
        "10": {"class_type": "LoadImage", "inputs": {"image": pose_img}},
        "11": {"class_type": "ControlNetApplyAdvanced", "inputs": {"positive": ["6", 0], "negative": ["7", 0],
               "control_net": ["9", 0], "image": ["10", 0], "strength": 1.15, "start_percent": 0.0, "end_percent": 1.0}},
        "15": {"class_type": "EmptyLatentImage", "inputs": {"width": 1024, "height": 1024, "batch_size": 1}},
        "16": {"class_type": "KSampler", "inputs": {"model": ["5", 0], "positive": ["11", 0], "negative": ["11", 1],
               "latent_image": ["15", 0], "seed": seed, "steps": 22, "cfg": 6.0, "sampler_name": "dpmpp_2m",
               "scheduler": "karras", "denoise": 1.0}},
        "17": {"class_type": "VAEDecode", "inputs": {"samples": ["16", 0], "vae": ["1", 2]}},
        "18": {"class_type": "LoadBackgroundRemovalModel", "inputs": {"bg_removal_name": "birefnet.safetensors"}},
        "19": {"class_type": "RemoveBackground", "inputs": {"bg_removal_model": ["18", 0], "image": ["17", 0]}},
        "20": {"class_type": "MaskToImage", "inputs": {"mask": ["19", 0]}},
        "21": {"class_type": "SaveImage", "inputs": {"images": ["17", 0], "filename_prefix": prefix + "_rgb"}},
        "22": {"class_type": "SaveImage", "inputs": {"images": ["20", 0], "filename_prefix": prefix + "_mask"}},
    }
    if weapon_img:
        g["12"] = {"class_type": "SetUnionControlNetType", "inputs": {"control_net": ["8", 0], "type": "hed/pidi/scribble/ted"}}
        g["13"] = {"class_type": "LoadImage", "inputs": {"image": weapon_img}}
        g["14"] = {"class_type": "ControlNetApplyAdvanced", "inputs": {"positive": ["11", 0], "negative": ["11", 1],
                   "control_net": ["12", 0], "image": ["13", 0], "strength": wcn[0], "start_percent": 0.0, "end_percent": wcn[1]}}
        g["16"]["inputs"]["positive"] = ["14", 0]
        g["16"]["inputs"]["negative"] = ["14", 1]
    return g


def queue(g, front=False):
    body = {"prompt": g, "client_id": uuid.uuid4().hex}
    if front:
        body["front"] = True
    return req("/prompt", json.dumps(body).encode())["prompt_id"]


def fetch(f):
    return Image.open(BytesIO(urllib.request.urlopen(API + "/view?" + urllib.parse.urlencode(f), timeout=120).read()))
