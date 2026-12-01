"""Fit the original lower garments (Pillow, NumPy, OpenCV). Use Python -X utf8."""
import argparse
import json
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

import rig2d
from cutout import ROSTER, plan

ROOT = Path(__file__).resolve().parents[1]
ACTORS = ("mitsue", "tamotsu", "sachiko")
PREVIEW = ("idle", "walk~05", "walk~15", "walk~25", "crouch", "kick", "heavy_s", "block")
WAIST = 520


def ease(x, lo, hi):
    p = np.clip((x - lo) / (hi - lo), 0, 1)
    return p * p * (3 - 2 * p)


def leg_span(actor_id, pose):
    actor = ROSTER[actor_id]
    joints, _ = rig2d.solve(pose, actor["weapon"], actor["build"])
    return max(np.linalg.norm(joints["l" + joint] - joints["r" + joint]) for joint in ("kne", "ank"))


def fit_hem(actor_id, outfit, base, crop_top, pose):
    h, w = outfit.shape[:2]
    r, g, b, alpha = outfit.astype(np.float32).transpose(2, 0, 1)
    if actor_id == "sachiko":
        robe = (r > g + 24) & (b > g - 8) & (b < g + 16)
    else:
        robe = (b > g + 4) & (r < b + 8) & (r > .55 * b)
    strength = {"mitsue": 18, "tamotsu": 16, "sachiko": 13}[actor_id]
    amount = strength * (1 - ease(leg_span(actor_id, pose), .30, .75))
    y = np.arange(h, dtype=np.float32) + crop_top
    amount = amount * ease(y, WAIST, 587) * (1 - ease(y, 656, 686))
    x, yy = np.meshgrid(np.arange(w, dtype=np.float32), np.arange(h, dtype=np.float32))
    warp = x.copy()
    edges = np.zeros((2, h), dtype=np.int32)
    widths = np.ones((2, h), dtype=np.int32)
    deltas = np.zeros((2, h), dtype=np.float32)
    for row, limit in enumerate(amount):
        if limit < .5:
            continue
        visible = np.flatnonzero(alpha[row] >= 32)
        covered = np.flatnonzero(base[row, :, 3] >= 24)
        if len(visible) < 20:
            continue
        for i, (side, edge) in enumerate(((1, visible[0]), (-1, visible[-1]))):
            width = min(52, len(visible) // 3)
            inward = edge + side * np.arange(width)
            fabric = robe[row, inward] | (alpha[row, inward] < 32)
            width = np.flatnonzero(~fabric)[0] if not fabric.all() else width
            if width < 9 or not robe[row, edge]:
                continue
            clearance = limit if not len(covered) else side * (covered[0 if side == 1 else -1] - edge) - 3
            delta = min(limit, clearance, width * .32)
            if delta < .5:
                continue
            edges[i, row], widths[i, row], deltas[i, row] = edge, width, delta
    for i, side in enumerate((1, -1)):
        # Fade inward displacement before a boot, armor plate, or trim interrupts the fabric.
        contour = deltas[i].copy()
        for rows, step in ((range(1, h), 1), (range(h - 2, -1, -1), -1)):
            for row in rows:
                contour[row] = min(contour[row], contour[row - step] + .45)
        smoothed = cv2.GaussianBlur(contour[:, None], (1, 17), 3).ravel()
        for row, delta in enumerate(np.minimum(contour, smoothed)):
            if delta < .25:
                continue
            edge, width = edges[i, row], widths[i, row]
            d = side * (x[row] - edge)
            warp[row] -= side * delta * (1 - ease(d, 0, width - 1)) * (d >= -2)
    source = outfit.astype(np.float32) / 255
    source[:, :, :3] *= source[:, :, 3:]
    mapped = cv2.remap(source, warp, yy, cv2.INTER_LINEAR)
    mapped[:, :, :3] /= np.maximum(mapped[:, :, 3:], 1 / 255)
    changed = np.abs(warp - x) > .01
    exposes_base = (alpha >= 128) & (base[:, :, 3] >= 24) & (mapped[:, :, 3] < .5)
    changed &= ~exposes_base
    result = outfit.copy()
    result[changed] = np.uint8(np.clip(mapped[changed] * 255 + .5, 0, 255))
    return result


def bake(actor_id, art, destination):
    if destination.resolve() == art.resolve():
        raise ValueError("Bake to a separate directory using unmodified source pages")
    meta = json.loads((art / "meta.json").read_text())
    if "hemFit" in meta:
        raise ValueError(f"{art}: source atlas already has a hem fit")
    poses = dict(plan(actor_id))
    destination.mkdir(parents=True, exist_ok=True)
    patches = []
    for page, file in enumerate(meta["pages"]):
        with Image.open(art / file) as dressed, Image.open(art / meta["basePages"][page]) as covered:
            atlas = np.array(dressed.convert("RGBA"))
            base = np.array(covered.convert("RGBA"))
        patch = np.zeros_like(atlas)
        rects = []
        for key, (pg, x, y, w, h, _, oy) in meta["frames"].items():
            if pg != page or key not in poses:
                continue
            crop = np.s_[y:y+h, x:x+w]
            original = atlas[crop]
            backing = base[crop]
            fitted = fit_hem(actor_id, original, backing, oy, poses[key])
            assert np.array_equal(fitted[:max(0, WAIST - oy)], original[:max(0, WAIST - oy)]), key
            assert not np.any((fitted[:, :, 3] < 128) & (original[:, :, 3] >= 128) &
                              (backing[:, :, 3] >= 24)), key
            rows, cols = np.nonzero(np.any(fitted != original, axis=2))
            if rows.size:
                l, t, r, b = map(int, (cols.min(), rows.min(), cols.max() + 1, rows.max() + 1))
                patch[y+t:y+b, x+l:x+r] = fitted[t:b, l:r]
                rects.append([x + l, y + t, r - l, b - t])
        entry = None
        if rects:
            name = f"hem_{page}.webp"
            output = destination / name
            Image.fromarray(patch).save(output, lossless=True, method=5)
            with Image.open(output) as encoded:
                decoded = np.array(encoded.convert("RGBA"))
            assert np.array_equal(decoded[:, :, 3], patch[:, :, 3]), file
            visible = patch[:, :, 3] != 0
            assert np.array_equal(decoded[visible], patch[visible]), file
            entry = {"page": name, "rects": rects}
        patches.append(entry)
        print(f"{file}: {len(rects)} fitted frames", flush=True)
    meta["hemFit"] = patches
    (destination / "meta.json").write_text(json.dumps(meta))


def make_preview(actor_id, art, destination):
    meta = json.loads((art / "meta.json").read_text())
    poses = dict(plan(actor_id))
    card = Image.new("RGB", (4 * 290, 2 * 240), "#383940")
    label = ImageDraw.Draw(card)
    for i, key in enumerate(PREVIEW):
        page, x, y, w, h, _, oy = meta["frames"][key]
        crop = (x, y, x + w, y + h)
        with Image.open(art / meta["pages"][page]) as dressed, Image.open(art / meta["basePages"][page]) as covered:
            original = np.array(dressed.crop(crop).convert("RGBA"))
            base = np.array(covered.crop(crop).convert("RGBA"))
        fitted = fit_hem(actor_id, original, base, oy, poses[key])
        assert np.array_equal(fitted[:max(0, WAIST - oy)], original[:max(0, WAIST - oy)])
        print(f"{key:10s} {leg_span(actor_id, poses[key]):.3f} {np.count_nonzero(np.any(fitted != original, axis=2)):5d} edited pixels")
        for j, pixels in enumerate((original, fitted)):
            im = Image.fromarray(pixels)
            im.thumbnail((140, 212))
            u, v = i % 4 * 290 + j * 145, i // 4 * 240
            card.paste(im, (u + (145 - im.width) // 2, v + 214 - im.height), im)
            label.text((u + 4, v + 219), f"{key}: {'fit' if j else 'original'}")
    card.save(destination)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("destination", type=Path)
    cli.add_argument("--actor", choices=ACTORS, default="mitsue")
    cli.add_argument("--bake", action="store_true", help="Write lossless hem patches and a manifest")
    args = cli.parse_args()
    art = ROOT / "assets" / "sprites3d" / args.actor
    (bake if args.bake else make_preview)(args.actor, art, args.destination)
