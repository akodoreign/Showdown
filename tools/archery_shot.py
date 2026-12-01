"""Repose Tamotsu's original paired atlas art for Horse-Archer's Shot (Pillow, numpy, OpenCV).

Run after packing Tamotsu: python tools/archery_shot.py
Only the archery pages and their manifest entries are generated.
"""
import json
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / "assets" / "sprites3d" / "tamotsu"
# Landmarks in the original open-arm render, relative to its crop, not to the packed page.
SPINE = [(3, 51), (20, 57), (60, 68), (92, 73), (150, 74), (206, 70), (250, 71),
         (284, 72), (324, 74), (350, 74), (380, 70), (402, 66), (434, 57), (454, 51)]
SIZE = (360, 640)


def separate(tile):
    """Lift the painted yumi off the rear hand; restore only the narrow stripe it occluded."""
    src = np.asarray(tile)
    if tile.size != (239, 629):
        raise ValueError(f"Unexpected Tamotsu source crop {tile.size}; re-register the shot landmarks")
    yy, xx = np.indices(src.shape[:2])
    center = np.interp(yy, *zip(*SPINE))
    radius = np.interp(yy, [3, 16, 92, 283, 286, 323, 326, 395, 454], [1, 2, 3.8, 3.8, 5, 5, 3.6, 3, 1])
    dist = np.abs(xx-center)
    limb = (yy >= 3) & (yy <= 454)
    bow = src.copy()
    bow[:, :, 3] = np.minimum(src[:, :, 3], (np.clip(radius+.6-dist, 0, 1)*255).astype('uint8'))*limb
    erase = np.uint8(limb & ((dist < radius+2) | (np.abs(xx-50.7) < 2.4)))
    # Above his topknot there is only equipment; do not inpaint an imaginary silhouette there.
    erase[:257] = 1
    restored = np.dstack([cv2.inpaint(src[:, :, i], erase, 4, cv2.INPAINT_TELEA) for i in range(4)])
    restored[:257] = 0
    result = Image.new("RGBA", SIZE)
    result.paste(Image.fromarray(restored), (0, 0))
    return result, Image.fromarray(bow)


def arm_warp(image, draw, recoil):
    # Pin the face, robe and shoulder. Move sleeve, wrist and fingers together on the leading arm.
    source = np.float32([(114, 267), (114, 313), (119, 342), (129, 374), (142, 389),
                         (157, 353), (177, 342), (184, 317), (203, 298), (207, 284),
                         (106, 247), (277, 247), (301, 382), (176, 401)])
    ready = np.float32([(0, 0)]*5 + [(-7, 7), (-15, 11), (-28, 17), (-42, 23), (-42, 24)] + [(0, 0)]*4)
    full = np.float32([(0, 0)]*5 + [(17, -19), (20, -23), (25, -5), (28, 10), (28, 13)] + [(0, 0)]*4)
    delta = ready*(1-draw) + full*draw
    delta[5:10, 0] += 3*recoil
    dest = source+delta
    # An inverse thin-plate warp is continuous across the bent elbow and the edge of the sleeve.
    def kernel(a, b):
        r = ((a[:, None]-b[None, :])**2).sum(axis=2)
        return r*np.log(np.maximum(r, 1e-10))
    n = len(dest)
    v = np.column_stack((np.ones(n), dest))
    coeff = np.linalg.solve(np.block([[kernel(dest, dest), v], [v.T, np.zeros((3, 3))]]),
                            np.vstack((-delta, np.zeros((3, 2)))))
    x, y = np.meshgrid(np.arange(109, 300), np.arange(245, 400))
    q = np.column_stack((x.ravel(), y.ravel())).astype('float32')
    offset = kernel(q, dest)@coeff[:n] + np.column_stack((np.ones(len(q)), q))@coeff[n:]
    fade = np.clip(np.minimum.reduce([(q[:, 0]-109)/10, (299-q[:, 0])/15, (q[:, 1]-245)/15, (399-q[:, 1])/16]), 0, 1)
    mapping = (q + offset*fade[:, None]).astype('float32').reshape(*x.shape, 2)
    patch = cv2.remap(np.asarray(image), mapping, None, cv2.INTER_LINEAR)
    out = image.copy()
    out.paste(Image.fromarray(patch), (109, 245))
    return out, tuple(dest[8])


def pose(body, bow, draw, recoil, arrow):
    figure, (gx, gy) = arm_warp(body, draw, recoil)
    gx, gy = float(gx), float(gy)
    rear = (72-3*recoil, 310)
    # Pivot the photographed bow at its grip; the two string segments share one moving nock.
    matrix = cv2.getRotationMatrix2D((73, 309), -12*(1-draw), 1)
    matrix[:, 2] += [gx-73, gy-309]
    equipment = cv2.warpAffine(np.asarray(bow), matrix, SIZE, flags=cv2.INTER_LINEAR)
    upper, lower = (matrix@np.array([51, y, 1]) for y in (4, 453))
    nock = rear if arrow else (gx-22-9*recoil, gy)
    ink = Image.new("RGBA", (SIZE[0]*2, SIZE[1]*2))
    pen = ImageDraw.Draw(ink)
    def line(points, color, width):
        pen.line([(round(2*x), round(2*y)) for x, y in points], fill=color, width=width)
    line([upper, nock, lower], (227, 216, 201, 230), 3)
    if arrow:
        x, y = rear
        line([(x, y), (x+191, y)], (110, 75, 43), 5)
        line([(x, y-1), (x+185, y-1)], (216, 184, 125), 2)
        pen.polygon([(2*x, 2*y), (2*x+8, 2*y-8), (2*x+32, 2*y-4), (2*x+38, 2*y)], fill="#eee7d2")
        pen.polygon([(2*x+370, 2*y-5), (2*x+392, 2*y), (2*x+370, 2*y+5)], fill="#dbe4e6")
    figure.alpha_composite(ink.resize(SIZE, Image.Resampling.LANCZOS))
    figure.alpha_composite(Image.fromarray(equipment))
    return figure


def build():
    manifest = ART / "meta.json"
    meta = json.loads(manifest.read_text())
    page, x, y, w, h, ox, oy = meta["frames"]["super_s"]
    sources = []
    for key in ("pages", "basePages"):
        with Image.open(ART / meta[key][page]) as sheet:
            sources.append(separate(sheet.crop((x, y, x+w, y+h))))
    # The covered and dressed shots must carry exactly the same weapon.
    bow = sources[0][1]
    frames = [(f"bow_draw~{i}", i/8, 0, True) for i in range(9)]
    frames += [(f"bow_loose~{i}", 1-i/6, (1-i/6)*np.cos(i*1.6), False) for i in range(7)]
    files = ("archery.webp", "archery_base.webp")
    index = meta["pages"].index(files[0]) if files[0] in meta["pages"] else len(meta["pages"])
    sheets = [Image.new("RGBA", (4*SIZE[0], 4*SIZE[1])) for _ in sources]
    for i, (name, draw, recoil, arrow) in enumerate(frames):
        pair = [pose(body, bow, draw, recoil, arrow) for body, _ in sources]
        boxes = np.array([im.getbbox() for im in pair])
        l, t = np.maximum(0, boxes[:, :2].min(axis=0)-2)
        r, b = np.minimum(SIZE, boxes[:, 2:].max(axis=0)+2)
        px, py = i%4*SIZE[0], i//4*SIZE[1]
        for sheet, im in zip(sheets, pair):
            sheet.paste(im.crop((l, t, r, b)), (px, py))
        meta["frames"][name] = [index, px, py, int(r-l), int(b-t), int(ox+l), int(oy+t)]
    for key, file, sheet in zip(("pages", "basePages"), files, sheets):
        sheet.save(ART/file, lossless=True, method=5)
        if index == len(meta[key]):
            meta[key].append(file)
    if index == len(meta["pageSize"]):
        meta["pageSize"].append(list(sheets[0].size))
    manifest.write_text(json.dumps(meta))


if __name__ == "__main__":
    build()
