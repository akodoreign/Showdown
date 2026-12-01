"""Tailor the original outfit atlases (Pillow, NumPy, OpenCV). Use Python -X utf8."""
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
HAIR_PREVIEW = ("idle", "walk~15", "crouch", "heavy_s", "hit", "jump", "kick", "victory")
WAIST = 520


def ease(x, lo, hi):
    p = np.clip((x - lo) / (hi - lo), 0, 1)
    return p * p * (3 - 2 * p)


def solve(actor_id, pose):
    actor = ROSTER[actor_id]
    joints, _ = rig2d.solve(pose, actor["weapon"], actor["build"])
    return joints


def leg_span(joints):
    return max(np.linalg.norm(joints["l" + joint] - joints["r" + joint]) for joint in ("kne", "ank"))


def mitsue_tail(base, crop_left, crop_top, joints):
    head_x, head_y = np.asarray(rig2d.project(joints["neck"])) * .75
    y, x = np.indices(base.shape[:2])
    dx, dy = x + crop_left - head_x, y + crop_top - head_y
    r, g, b, a = base.astype(np.int16).transpose(2, 0, 1)
    rear = (dx < -48 + 24 * ease(dy, 36, 93)) & (dy > -43) & (dy < 155)
    raised = (dx > 46 - 12 * ease(dy, 22, 43)) & (dy > -28) & (dy < 91)
    behind_shoulder = rear | raised
    dark_hair = (np.maximum.reduce([r, g, b]) < 90) & (r <= b + 8) & (g >= r - 5)
    seeds = np.uint8(behind_shoulder & dark_hair & (a > 64))
    count, labels, stats, _ = cv2.connectedComponentsWithStats(seeds, connectivity=8)
    tail = np.zeros_like(seeds)
    for label in range(1, count):
        if stats[label, cv2.CC_STAT_AREA] >= 22:
            tail[labels == label] = 1
    # Keep bright flecks baked into the loose strands with the tail, not with the skin.
    kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (7, 7))
    extension = cv2.morphologyEx(tail, cv2.MORPH_CLOSE, kernel)
    extension |= cv2.dilate(tail, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (5, 5)))
    pale_tip = ((dx < -60) | (dx > 54)) & ((r - g < 23) | (a < 160))
    cut = behind_shoulder & (a > 0) & ((tail != 0) | ((extension != 0) & (dark_hair | pale_tip)))
    if not cut.any():
        return cut
    _, strands, stats, _ = cv2.connectedComponentsWithStats(np.uint8((a > 0) & ~cut), connectivity=8)
    nearby = cv2.dilate(np.uint8(cut), cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (11, 11))) != 0
    for label in np.unique(strands[nearby & behind_shoulder]):
        if label == 0 or stats[label, cv2.CC_STAT_AREA] > 1700:
            continue
        fragment = strands == label
        if np.all(behind_shoulder[fragment]):
            cut |= fragment
    return cut


def fit_outfit(actor_id, outfit, base, crop_top, joints):
    h, w = outfit.shape[:2]
    r, g, b, alpha = outfit.astype(np.float32).transpose(2, 0, 1)
    if actor_id == "sachiko":
        robe = (r > g + 24) & (b > g - 8) & (b < g + 16)
    else:
        robe = (b > g + 4) & (r < b + 8) & (r > .55 * b)
    strength = {"mitsue": 18, "tamotsu": 16, "sachiko": 13}[actor_id]
    y = np.arange(h, dtype=np.float32) + crop_top
    amount = strength * (1 - ease(leg_span(joints), .30, .75))
    amount = amount * ease(y, WAIST, 587) * (1 - ease(y, 656, 686))
    fabric = robe.copy()
    if actor_id == "mitsue":
        hip = (joints["lhip"] + joints["rhip"]) * .5
        waist_y = rig2d.project(hip)[1] * .75
        rel = y - waist_y
        sash = 10 * ease(rel, -35, -13) * (1 - ease(rel, 9, 29))
        sleeves = 8 * ease(rel, -93, -68) * (1 - ease(rel, -37, -17))
        amount = np.maximum(amount, np.maximum(sash, sleeves))
        coat = (r > g + 35) & (b > g + 9) & (b < r - 15)
        trim = (r > 140) & (r > b + 5) & (r < b + 35) & (b > g + 9)
        fabric[y < WAIST] = (coat | ((robe | trim) & (rel[:, None] > -37)))[y < WAIST]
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
            strip = fabric[row, inward] | (alpha[row, inward] < 32)
            width = np.flatnonzero(~strip)[0] if not strip.all() else width
            if width < 9 or not fabric[row, edge]:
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
    changed &= fabric | (alpha < 32)
    exposes_base = (alpha >= 128) & (base[:, :, 3] >= 24) & (mapped[:, :, 3] < .5)
    changed &= ~exposes_base
    result = outfit.copy()
    result[changed] = np.uint8(np.clip(mapped[changed] * 255 + .5, 0, 255))
    return result


def add_rect(patch, rects, fitted, delta, x, y):
    rows, cols = np.nonzero(delta)
    if not rows.size:
        return
    l, t, r, b = map(int, (cols.min(), rows.min(), cols.max() + 1, rows.max() + 1))
    patch[y+t:y+b, x+l:x+r] = fitted[t:b, l:r]
    rects.append([x + l, y + t, r - l, b - t])


def write_patch(destination, name, patch, rects):
    if not rects:
        return None
    output = destination / name
    Image.fromarray(patch).save(output, lossless=True, method=5)
    with Image.open(output) as encoded:
        decoded = np.array(encoded.convert("RGBA"))
    assert np.array_equal(decoded[:, :, 3], patch[:, :, 3]), name
    visible = patch[:, :, 3] != 0
    assert np.array_equal(decoded[visible], patch[visible]), name
    return {"page": name, "rects": rects}


def bake(actor_id, art, destination):
    if destination.resolve() == art.resolve():
        raise ValueError("Bake to a separate directory using unmodified source pages")
    meta = json.loads((art / "meta.json").read_text())
    if "hemFit" in meta:
        raise ValueError(f"{art}: source atlas already has a hem fit")
    poses = dict(plan(actor_id))
    destination.mkdir(parents=True, exist_ok=True)
    patches, base_patches = [], []
    for page, file in enumerate(meta["pages"]):
        with Image.open(art / file) as dressed, Image.open(art / meta["basePages"][page]) as covered:
            atlas = np.array(dressed.convert("RGBA"))
            base = np.array(covered.convert("RGBA"))
        patch = np.zeros_like(atlas)
        base_patch = np.zeros_like(base) if actor_id == "mitsue" else None
        rects, base_rects = [], []
        for key, (pg, x, y, w, h, ox, oy) in meta["frames"].items():
            if pg != page or key not in poses:
                continue
            crop = np.s_[y:y+h, x:x+w]
            original = atlas[crop]
            backing = base[crop]
            joints = solve(actor_id, poses[key])
            fitted = fit_outfit(actor_id, original, backing, oy, joints)
            protected_top = min(WAIST, rig2d.project((joints["lhip"] + joints["rhip"]) * .5)[1] * .75 - 93) if actor_id == "mitsue" else WAIST
            assert np.array_equal(fitted[:max(0, int(protected_top) - oy)], original[:max(0, int(protected_top) - oy)]), key
            assert not np.any((fitted[:, :, 3] < 128) & (original[:, :, 3] >= 128) &
                              (backing[:, :, 3] >= 24)), key
            delta = np.any(fitted != original, axis=2)
            if base_patch is not None:
                tail = mitsue_tail(backing, ox, oy, joints)
                clipped = backing.copy()
                clipped[tail] = 0
                add_rect(base_patch, base_rects, clipped, tail, x, y)
                # The outfit can occlude the hair; only trim matching hair in that pass.
                same = np.max(np.abs(original[:, :, :3].astype(np.int16) - backing[:, :, :3]), axis=2) < 24
                exposed_tail = tail & same & (original[:, :, 3] > 0)
                fitted[exposed_tail] = 0
                add_rect(patch, rects, fitted, exposed_tail, x, y)
            add_rect(patch, rects, fitted, delta, x, y)
        patches.append(write_patch(destination, f"hem_{page}.webp", patch, rects))
        if base_patch is not None:
            base_patches.append(write_patch(destination, f"hair_{page}.webp", base_patch, base_rects))
        print(f"{file}: {len(rects)} outfit rectangles, {len(base_rects)} covered hairstyles", flush=True)
    meta["hemFit"] = patches
    if base_patches:
        meta["baseFit"] = base_patches
    (destination / "meta.json").write_text(json.dumps(meta))


def make_preview(actor_id, art, destination, covered=False):
    meta = json.loads((art / "meta.json").read_text())
    poses = dict(plan(actor_id))
    card = Image.new("RGB", (4 * 290, 2 * 240), "#383940")
    label = ImageDraw.Draw(card)
    for i, key in enumerate(HAIR_PREVIEW if covered else PREVIEW):
        page, x, y, w, h, ox, oy = meta["frames"][key]
        crop = (x, y, x + w, y + h)
        with Image.open(art / meta["pages"][page]) as dressed, Image.open(art / meta["basePages"][page]) as backing:
            original = np.array(dressed.crop(crop).convert("RGBA"))
            base = np.array(backing.crop(crop).convert("RGBA"))
        joints = solve(actor_id, poses[key])
        if covered:
            original = base
            fitted = base.copy()
            fitted[mitsue_tail(base, ox, oy, joints)] = 0
        else:
            fitted = fit_outfit(actor_id, original, base, oy, joints)
        delta = np.any(fitted != original, axis=2)
        print(f"{key:10s} {leg_span(joints):.3f} {delta.sum():5d} edited pixels, {delta[:max(0, WAIST - oy)].sum():5d} above hem")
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
    cli.add_argument("--source", type=Path, help="Directory holding the unmodified atlas and manifest")
    cli.add_argument("--covered", action="store_true", help="Preview Mitsue's covered hairstyle instead of the outfit")
    cli.add_argument("--bake", action="store_true", help="Write lossless hem patches and a manifest")
    args = cli.parse_args()
    art = args.source or ROOT / "assets" / "sprites3d" / args.actor
    if args.covered and (args.bake or args.actor != "mitsue"):
        cli.error("--covered is only supported for Mitsue previews")
    if args.bake:
        bake(args.actor, art, args.destination)
    else:
        make_preview(args.actor, art, args.destination, args.covered)
