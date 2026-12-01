"""Fit Mitsue's original lower garment (Pillow, NumPy, OpenCV). Use Python -X utf8."""
import argparse
import json
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

import rig2d
from cutout import ROSTER, plan

ROOT = Path(__file__).resolve().parents[1]
ACTOR = "mitsue"
ART = ROOT / "assets" / "sprites3d" / ACTOR
PREVIEW = ("idle", "walk~05", "walk~15", "walk~25", "crouch", "kick", "heavy_s", "block")
WAIST = 520


def ease(x, lo, hi):
    p = np.clip((x - lo) / (hi - lo), 0, 1)
    return p * p * (3 - 2 * p)


def leg_span(pose):
    actor = ROSTER[ACTOR]
    joints, _ = rig2d.solve(pose, actor["weapon"], actor["build"])
    return max(np.linalg.norm(joints["l" + joint] - joints["r" + joint]) for joint in ("kne", "ank"))


def fit_hem(outfit, base, crop_top, pose):
    h, w = outfit.shape[:2]
    r, g, b, alpha = outfit.astype(np.float32).transpose(2, 0, 1)
    robe = (b > g + 4) & (r < b + 8) & (r > .55 * b)
    amount = 18 * (1 - ease(leg_span(pose), .30, .75))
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
        smoothed = cv2.GaussianBlur(deltas[i, :, None], (1, 13), 2.3).ravel()
        for row, delta in enumerate(np.minimum(deltas[i], smoothed)):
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


def bake(destination):
    if destination.resolve() == ART.resolve():
        raise ValueError("Bake to a separate directory using unmodified source pages")
    meta = json.loads((ART / "meta.json").read_text())
    poses = dict(plan(ACTOR))
    destination.mkdir(parents=True, exist_ok=True)
    for page, file in enumerate(meta["pages"]):
        with Image.open(ART / file) as dressed, Image.open(ART / meta["basePages"][page]) as covered:
            atlas = np.array(dressed.convert("RGBA"))
            base = np.array(covered.convert("RGBA"))
        changes = 0
        for key, (pg, x, y, w, h, _, oy) in meta["frames"].items():
            if pg != page:
                continue
            crop = np.s_[y:y+h, x:x+w]
            original = atlas[crop]
            backing = base[crop]
            fitted = fit_hem(original, backing, oy, poses[key])
            assert np.array_equal(fitted[:max(0, WAIST - oy)], original[:max(0, WAIST - oy)]), key
            assert not np.any((fitted[:, :, 3] < 128) & (original[:, :, 3] >= 128) &
                              (backing[:, :, 3] >= 24)), key
            changes += not np.array_equal(fitted, original)
            atlas[crop] = fitted
        Image.fromarray(atlas).save(destination / file, lossless=True, method=5, exact=True)
        print(f"{file}: {changes} fitted frames")


def make_preview(destination):
    meta = json.loads((ART / "meta.json").read_text())
    poses = dict(plan(ACTOR))
    card = Image.new("RGB", (4 * 290, 2 * 240), "#383940")
    label = ImageDraw.Draw(card)
    for i, key in enumerate(PREVIEW):
        page, x, y, w, h, _, oy = meta["frames"][key]
        crop = (x, y, x + w, y + h)
        with Image.open(ART / meta["pages"][page]) as dressed, Image.open(ART / meta["basePages"][page]) as covered:
            original = np.array(dressed.crop(crop).convert("RGBA"))
            base = np.array(covered.crop(crop).convert("RGBA"))
        fitted = fit_hem(original, base, oy, poses[key])
        assert np.array_equal(fitted[:max(0, WAIST - oy)], original[:max(0, WAIST - oy)])
        print(f"{key:10s} {leg_span(poses[key]):.3f} {np.count_nonzero(np.any(fitted != original, axis=2)):5d} edited pixels")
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
    cli.add_argument("--bake", action="store_true", help="Write fitted atlas pages instead of a comparison image")
    args = cli.parse_args()
    (bake if args.bake else make_preview)(args.destination)
