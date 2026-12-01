"""Weapons for the 3D fighters, drawn onto each rendered frame at pack time (tools/render3d.py cmd_pack).
The 3D renders share rig2d's framing exactly, so the pose's own weapon line (rig2d.solve -> project) places the weapon;
the pose's depth puts it in front of or behind the body. Painters: cutout.py's katana / tanto / bo / jitte plus a
yari, a studded tetsubo and a yumi. Fighters whose sword is sheathed draw it only for moves (cutout.DRAWN rule).
"""
import math

import numpy as np
from PIL import Image

import cutout
import rig2d

S = rig2d.SIZE


def _layer_from(im, box):
    return cutout._finish(im, box)


def paint_yari(butt, tip):
    """A long spear: dark wooden shaft, steel leaf blade with a ridge, a red tassel at the blade's root."""
    L = np.linalg.norm(tip - butt); u = (tip - butt) / max(1e-6, L); n = np.array([-u[1], u[0]])
    im, d, P, box = cutout._canvas([butt, tip])
    head = tip - u * 0.16 * L
    cutout._band(d, P, butt, head, 10, (92, 60, 36, 255))
    cutout._band(d, P, butt + u * 3, head, 3, (140, 98, 62, 255), (140, 98, 62, 255))
    blade = [head + n * 9, tip, head - n * 9, head - u * 10]
    d.polygon([P(q) for q in blade], fill=(196, 206, 222, 255), outline=(25, 25, 35, 255), width=4)
    d.line([P(head), P(tip - u * 6)], fill=(245, 248, 252, 255), width=3)
    for k in (-1, 1):
        d.line([P(head - u * 4), P(head - u * 22 + n * 7 * k)], fill=(190, 30, 30, 255), width=6)
    return _layer_from(im, box)


def paint_tetsubo(butt, tip):
    """A studded iron war club: thin grip, thickening body, rows of studs, a cap."""
    L = np.linalg.norm(tip - butt); u = (tip - butt) / max(1e-6, L); n = np.array([-u[1], u[0]])
    im, d, P, box = cutout._canvas([butt, tip], pad=50)
    grip = butt + u * 0.28 * L
    cutout._band(d, P, butt, grip, 14, (120, 30, 30, 255))
    body = [grip + n * 9, tip + n * 21, tip - n * 21, grip - n * 9]
    d.polygon([P(q) for q in body], fill=(46, 44, 50, 255), outline=(15, 14, 18, 255), width=5)
    for t in np.linspace(0.12, 0.92, 7):
        c = grip + (tip - grip) * t; w = 9 + 12 * t
        for k in (-0.55, 0.0, 0.55):
            q = P(c + n * w * k); r = 5
            d.ellipse([q[0] - r, q[1] - r, q[0] + r, q[1] + r], fill=(205, 180, 110, 255))
    cutout._band(d, P, tip - u * 10, tip, 46, (70, 68, 76, 255))
    return _layer_from(im, box)


def paint_yumi(grip, a, b):
    """A tall asymmetric yumi: lacquered limbs bowing away from the string, the grip a third from the bottom."""
    im, d, P, box = cutout._canvas([a, b, grip], pad=60)
    ax = (b - a) / max(1e-6, np.linalg.norm(b - a)); n = np.array([-ax[1], ax[0]])
    bulge = 0.1 * np.linalg.norm(b - a)
    tg = float(np.clip(np.dot(grip - a, b - a) / max(1e-6, np.dot(b - a, b - a)), 0.2, 0.5))
    grip = a + (b - a) * tg + n * bulge * math.sin(math.pi * tg)      # the grip sits on the wood, not the string
    pts = [a + (b - a) * t + n * bulge * math.sin(math.pi * t) for t in np.linspace(0, 1, 30)]
    d.line([P(q) for q in pts], fill=(30, 22, 20, 255), width=13, joint="curve")
    d.line([P(q) for q in pts], fill=(120, 40, 34, 255), width=8, joint="curve")
    d.line([P(a), P(b)], fill=(235, 230, 215, 255), width=3)
    cutout._band(d, P, grip - ax * 14, grip + ax * 14, 14, (210, 196, 160, 255))
    return _layer_from(im, box)


def frame_weapon(cid, params, drawn_rule=True):
    """(RGBA float layer, in_front) for one pose of one fighter, or (None, False)."""
    r = cutout.ROSTER[cid]
    wp = r["weapon"]
    R1, dz, seg, sdz = cutout.rig_pose(cid, params)
    if seg is None or wp == "fists":
        return None, False
    body_z = float(np.mean([dz["neck"], dz["rhip"], dz["lhip"]]))
    front = sdz > body_z
    butt, tip = seg
    if wp in ("katana", "nodachi", "kodachi", "tanto"):
        kind = cutout.DRAWN.get(cid, "katana" if wp != "tanto" else "tanto")
        if cid in cutout.DRAWN and drawn_rule:      # sheathed fighters draw the blade only for moves
            R0, _, seg0, _ = cutout.rig_pose(cid, "idle")
            d1, d0 = seg[1] - seg[0], seg0[1] - seg0[0]
            swing = abs(cutout.wrap(math.atan2(d1[1], d1[0]) - math.atan2(d0[1], d0[0])))
            moved = np.linalg.norm((seg[0] + seg[1] - seg0[0] - seg0[1]) / 2)
            if not (swing > math.radians(22) or moved > 60):
                return None, False
        return cutout.paint_sword(butt, tip, kind if kind == "tanto" else "katana"), front
    if wp == "bo":
        L = cutout.paint_bo(butt, tip)
        if cid in cutout.PAINTED:                    # Gendo: the jitte in the off hand as well
            J = cutout.paint_jitte(R1["lwri"], R1["lwri"] - R1["lelb"])
            a = J[..., 3:4] / 255.0
            L[..., :3] = J[..., :3] * a + L[..., :3] * (1 - a); L[..., 3:4] = 255 * a + L[..., 3:4] * (1 - a)
        return L, front
    if wp == "yari":
        return paint_yari(butt, tip), front
    if wp == "tetsubo":
        return paint_tetsubo(butt, tip), front
    if wp == "yumi":
        hand = R1["lwri"]                            # the grip sits on the bow, where it passes nearest the bow hand
        ab = tip - butt
        t = float(np.clip(np.dot(hand - butt, ab) / max(1e-6, np.dot(ab, ab)), 0.2, 0.5))
        return paint_yumi(butt + ab * t, butt, tip), front
    return None, False


def composite(frame_rgba, cid, params):
    """The rendered frame (PIL RGBA, SxS) with the fighter's weapon drawn in front of or behind the body."""
    W, front = frame_weapon(cid, params)
    if W is None:
        return frame_rgba
    body = np.asarray(frame_rgba.convert("RGBA")).astype(np.float32)
    top, bottom = (W, body) if front else (body, W)
    a = top[..., 3:4] / 255.0
    out = np.empty_like(body)
    out[..., :3] = top[..., :3] * a + bottom[..., :3] * (1 - a)
    out[..., 3:4] = 255 * a + bottom[..., 3:4] * (1 - a)
    return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8), "RGBA")
