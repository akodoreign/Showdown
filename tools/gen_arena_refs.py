"""Generate arena diorama concept PNGs via the local SDXL ComfyUI (port 8188)."""
import json, sys, time, uuid, urllib.request, urllib.parse
from pathlib import Path
API = "http://127.0.0.1:8188"
OUT = Path(__file__).resolve().parent.parent / "art" / "arena_refs" / "raw"
OUT.mkdir(parents=True, exist_ok=True)
CKPT = "waiIllustriousSDXL_v170.safetensors"
BASE = ("masterpiece, best quality, isometric 3d diorama, miniature game arena on a thick square stone platform base, "
        "feudal japan, {}, wide flat open stage floor, open front edge, scenery props and walls along the back and sides only, richly detailed, "
        "single object, centered, full view, entire platform visible, studio lighting, plain pure white background, no people")
NEG = "animal, crab, bird, creature, monster, statue of animal, people, person, character, girl, boy, text, watermark, cropped, cut off, frame, border, multiple views, sky background, scenery background, dark background, blurry, lowres"
ARENAS = {
 "kaiu_wall":      "top walkway of a massive grey stone fortress wall, tall crenellations at the back, iron fire braziers, red war banners with black crests, weapon racks",
 "kakita_garden":  "noble dueling garden, pale blue lacquered wooden veranda at the back, raked white sand floor, pink cherry blossom trees, stone lanterns",
 "dragon_monastery":"mountain monastery terrace, green tiled pagoda gate at the back, stone steps, gnarled pine trees, prayer flags, mossy boulders",
 "lion_ford":      "army war camp at a river ford, golden yellow war banners, command tent at the back, wooden palisade stakes, shallow water at one side",
 "phoenix_temple": "temple courtyard, orange and vermilion lacquered shrine hall at the back, large sacred fire brazier, red torii gate, glowing embers",
 "scorpion_rooftops":"night city rooftop, dark blue-black tiled roofs, curved roof ridge, red paper lanterns on strings, crimson cloth banners, chimneys",
 "unicorn_steppe": "nomad steppe camp, purple and white felt yurts at the back, wooden hitching posts, saddles, tall golden grass, rope fence",
 "river_bridge":   "riverside village, arched red wooden footbridge at the back over a stream, bamboo grove, herb drying racks, baskets of herbs",
 "squid_shrine":   "pirate cove shrine on a rocky sea islet, small white wooden shrine, weathered sea torii, wrecked rowboat, fishing nets, sea foam",
 "plains_of_thunder":"tainted battlefield ruins, broken black torii, jagged purple-black rock spires, dead twisted trees, torn banners, glowing green jade crystals",
}
def req(path, data=None):
    r = urllib.request.Request(API + path, data=data)
    if data is not None: r.add_header("Content-Type", "application/json")
    with urllib.request.urlopen(r, timeout=120) as f: return json.load(f)
def graph(prompt, seed):
    return {
     "1": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": CKPT}},
     "2": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": prompt}},
     "3": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": NEG}},
     "4": {"class_type": "EmptyLatentImage", "inputs": {"width": 1024, "height": 1024, "batch_size": 1}},
     "5": {"class_type": "KSampler", "inputs": {"model": ["1", 0], "positive": ["2", 0], "negative": ["3", 0], "latent_image": ["4", 0],
            "seed": seed, "steps": 28, "cfg": 6.0, "sampler_name": "euler_ancestral", "scheduler": "normal", "denoise": 1.0}},
     "6": {"class_type": "VAEDecode", "inputs": {"samples": ["5", 0], "vae": ["1", 2]}},
     "7": {"class_type": "SaveImage", "inputs": {"images": ["6", 0], "filename_prefix": "rokugan_showdown/arena"}},
    }
def run(name, seed):
    pid = req("/prompt", json.dumps({"prompt": graph(BASE.format(ARENAS[name]), seed), "client_id": uuid.uuid4().hex}).encode())["prompt_id"]
    while True:
        h = req("/history/" + pid).get(pid)
        if h:
            if h["status"]["status_str"] != "success": raise RuntimeError(h["status"])
            f = h["outputs"]["7"]["images"][0]
            data = urllib.request.urlopen(API + "/view?" + urllib.parse.urlencode(f), timeout=60).read()
            (OUT / f"{name}_{seed}.png").write_bytes(data); print(name, seed, "ok", flush=True); return
        time.sleep(2)
if __name__ == "__main__":
    names = sys.argv[1:] or list(ARENAS)
    for n in names:
        for seed in (101, 202):
            run(n, seed)
