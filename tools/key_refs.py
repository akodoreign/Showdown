"""Cut the chosen arena concepts out of their white backdrop -> transparent PNG for Hunyuan3D."""
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent / "art" / "arena_refs"
PICKS = {
 "kaiu_wall": 202, "kakita_garden": 101, "dragon_monastery": 202, "lion_ford": 202, "phoenix_temple": 202,
 "scorpion_rooftops": 202, "unicorn_steppe": 404, "river_bridge": 202, "squid_shrine": 202, "plains_of_thunder": 202,
}
for name, seed in PICKS.items():
    im = Image.open(ROOT / "raw" / f"{name}_{seed}.png").convert("RGB")
    a = np.asarray(im).astype(np.int16)
    mx, mn = a.max(2), a.min(2)
    bgish = (mn > 205) & ((mx - mn) < 22)
    lab, _ = ndimage.label(bgish)
    edge = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))) - {0}
    bg = np.isin(lab, list(edge))
    fg = ~bg
    fg = ndimage.binary_opening(fg, iterations=2)
    lab2, n = ndimage.label(fg)
    if n > 1:  # keep the largest object only
        sizes = ndimage.sum(fg, lab2, range(1, n + 1)); fg = lab2 == (1 + int(np.argmax(sizes)))
    fg = ndimage.binary_fill_holes(fg)
    alpha = Image.fromarray((fg * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1))
    rgba = im.copy(); rgba.putalpha(alpha)
    bbox = alpha.getbbox(); rgba = rgba.crop(bbox)
    side = int(max(rgba.size) * 1.15); out = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    out.paste(rgba, ((side - rgba.width) // 2, (side - rgba.height) // 2), rgba)
    out.resize((1024, 1024), Image.LANCZOS).save(ROOT / f"{name}.png")
    print(name, bbox)
