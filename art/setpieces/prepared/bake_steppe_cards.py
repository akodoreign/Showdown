"""Bake small native WebP atlases (4x3 tiles) from the pinned prepared Wan loops.

Run with Python + Pillow (WebP enabled) and ffmpeg on PATH. No runtime video decoder.
All crops use top-left source pixels; alpha is feathered for terrain/clouds and
luma-keyed for the hawk, so its quad does not duplicate the painted sky.
"""

import hashlib
import json
from pathlib import Path
import subprocess

from PIL import Image

OUT = Path(__file__).resolve().parent
TILES = 12
# kind, source crop (width, height, x, y), tile pixels, feather, max alpha
CARDS = (
    ("grass", (490, 260, 115, 343), (144, 76), 19, 126),
    ("hawk", (294, 213, 842, 157), (112, 82), 7, 190),
    # Sky only from the cloud/camp clip: the authored camp and its empty poles stay untouched.
    ("cloud_camp", (430, 272, 313, 93), (144, 90), 25, 89),
)


def feather(value):
    t = min(1, max(0, value))
    return t * t * (3 - 2 * t)


def bake(spec, loop):
    kind, crop, (width, height), edge, alpha = spec
    source = OUT / f"steppe_{kind}_loop.mp4"
    assert ("prepared/" + source.name) == loop["output"]
    with source.open("rb") as f:
        assert hashlib.file_digest(f, "sha256").hexdigest() == loop["output_sha256"]
    count = int(loop["output_ffprobe"]["streams"][0]["nb_read_frames"])
    indices = [i * count // TILES for i in range(TILES)]
    select = "+".join(f"eq(n,{i})" for i in indices)
    vf = f"select='{select}',crop={':'.join(map(str, crop))},scale={width}:{height}:flags=lanczos"
    raw = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-threads", "1", "-i", str(source),
        "-vf", vf, "-fps_mode", "passthrough", "-threads", "1", "-pix_fmt", "rgb24",
        "-f", "rawvideo", "pipe:1",
    ])
    size = width * height * 3
    assert len(raw) == size * TILES, (kind, len(raw))
    atlas = Image.new("RGBA", (4 * width, 3 * height))
    for i in range(TILES):
        pixels = Image.frombytes("RGB", (width, height), raw[i * size:(i + 1) * size])
        tile = Image.new("RGBA", pixels.size)
        mask_count = 0
        for y in range(height):
            for x in range(width):
                r, g, b = pixels.getpixel((x, y))
                fade = feather(min(x, width - 1 - x, y, height - 1 - y) / edge)
                if kind == "hawk":
                    # The bird is the only near-black object in this sky crop.
                    # Keep one muted hue and soften the antialiased silhouette.
                    fade *= feather((96 - (0.2126 * r + 0.7152 * g + 0.0722 * b)) / 59)
                    r, g, b = (63, 44, 55)
                tile.putpixel((x, y), (r, g, b, round(alpha * fade)))
                mask_count += fade > 0.2
        if kind == "hawk":
            assert 70 <= mask_count <= 720, (i, mask_count)
        atlas.paste(tile, (i % 4 * width, i // 4 * height))
    output = OUT / f"steppe_{kind}_card.webp"
    atlas.save(output, lossless=True, method=6, exact=True)
    print(output.name, atlas.size, "source frames", indices, hashlib.sha256(output.read_bytes()).hexdigest())


def main():
    loops = json.loads((OUT / "manifest.json").read_text(encoding="utf-8"))["loops"]
    for spec, loop in zip(CARDS, loops, strict=True):
        bake(spec, loop)


if __name__ == "__main__":
    main()
