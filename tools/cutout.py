"""Rigid cut-out animation (Flash style) from one image per fighter: art/sprites/<id>/baseline.png.

Every part is a clean piece of the original art moved whole (rotation / scale / one affine), never bent pixel by
pixel, so nothing smears:  head (+hair, hat), torso, upper arms, forearms (+sleeves, hands), feet, the skirt
(hakama / robe: one piece that leans and stretches with the stance), the weapon. Parts overlap a little at the
joints and are drawn far-to-near so the seams stay hidden. Joints come from ViTPose (tools/detect_pose.py), poses
from the rig library (tools/rig2d.py) as turns relative to its idle, so idle is exactly the baseline art.

  python tools/cutout.py render <id> [--only k1,k2]   -> art/cutout/<id>/*.png
  python tools/cutout.py pack <id>                    -> assets/sprites/<id>/atlas_N.webp + meta.json (js/sprites.js)
  python tools/cutout.py sheet <id>                   -> art/cutout/<id>/_sheet.png
"""
import json
import math
import sys
import time
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rig2d  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art" / "sprites"
OUT = ROOT / "art" / "cutout"
ROSTER = {r["id"]: r for r in json.loads((ROOT / "tools" / "_cache" / "roster.json").read_text(encoding="utf-8"))}
S = rig2d.SIZE
N_TRANS, N_IDLE, N_WALK = 11, 24, 40          # 10 in-betweens per transition
PACK_SCALE, PAGE = 0.75, 4096          # (best quality over size, per the user)

# ---- per-fighter data from the user's feedback ------------------------------------------------------------------
# weapons marked on the normalised baseline: polyline + widths; solid = broad blade clear of the body
MARKS = {
    "natsuko": dict(pts=[(230, 525), (700, 840), (910, 980)], w=[16, 26, 60], solid=True),
    "haruki": dict(pts=[(272, 688), (702, 510)], w=[18, 18]),
    "sachiko": dict(pts=[(478, 602), (540, 380), (598, 166)], w=[30, 40, 44]),
    "shogen": dict(pts=[(476, 766), (444, 666), (228, 422)], w=[14, 12, 10]),
    "chihaya": dict(pts=[(645, 548), (588, 628), (720, 690), (862, 730)], w=[30, 40, 46, 30], solid=True),
    "mitsue": dict(pts=[(337, 632), (412, 555)], w=[16, 16]),
    "tamotsu": dict(pts=[(525, 485), (600, 360)], w=[22, 22]),
}
# sheathed swords stay at the hip; a painted blade is drawn for the moves (draw, strike, sheathe)
SHEATH = {"rensei": [(522, 632), (662, 708)], "shizue": [(548, 532), (584, 460)], "sayo": [(308, 630), (108, 788)],
          "yasurugi": [(532, 590), (632, 676)]}
DRAWN = {"rensei": "katana", "shizue": "katana", "sayo": "katana", "yasurugi": "katana", "mitsue": "tanto"}
PAINTED = {"gendo": ("bo", "jitte")}           # the user: Gendo fights with a capped bo and a jitte
SCALE_FIX = {"natsuko": (0.86, 40)}
LEGS = {"sachiko", "chihaya", "yosai"}          # legs visible below the clothes: thighs and shins move on their own           # (scale, lift px): her crouching art hides her feet


def wrap(a):
    return (a + math.pi) % (2 * math.pi) - math.pi


def ang(v):
    return math.atan2(v[1], v[0])


def rot(v, t):
    c, s = math.cos(t), math.sin(t)
    return np.array([c * v[0] - s * v[1], s * v[0] + c * v[1]])


def seg_dist(P, a, b):
    ab = b - a
    t = np.clip(((P - a) @ ab) / max(1e-6, ab @ ab), 0, 1)
    return np.linalg.norm(P - (a + t[:, None] * ab), axis=1), t


def poly_dist(P, pts, widths):
    best = np.full(len(P), np.inf); wid = np.zeros(len(P))
    for (a0, w0), (b0, w1) in zip(zip(pts[:-1], widths[:-1]), zip(pts[1:], widths[1:])):
        d, t = seg_dist(P, np.asarray(a0, float), np.asarray(b0, float))
        m = d < best
        best[m] = d[m]; wid[m] = (w0 + (w1 - w0) * t)[m]
    return best, wid


def mids(j):
    j = {k: np.asarray(v[:2], float) for k, v in j.items()}
    j["pelvis"] = (j["lhip"] + j["rhip"]) / 2
    j["neck"] = (j["lsho"] + j["rsho"]) / 2
    j["ankles"] = (j["lank"] + j["rank"]) / 2
    j["knees"] = (j["lkne"] + j["rkne"]) / 2
    return j


def rig_pose(cid, pose):
    r = ROSTER[cid]
    p = pose if isinstance(pose, dict) else rig2d.pose_for(r["weapon"], pose)
    pts, seg = rig2d.solve(p, r["weapon"], r.get("build", 1))
    y = rig2d.YAW
    j = {k: np.array(rig2d.project(v)) for k, v in pts.items()}
    dz = {k: v[2] * math.cos(y) - v[0] * math.sin(y) for k, v in pts.items()}
    sg = (np.array(rig2d.project(seg[0])), np.array(rig2d.project(seg[1]))) if seg else None
    sdz = (((seg[0][2] + seg[1][2]) / 2) * math.cos(y) - ((seg[0][0] + seg[1][0]) / 2) * math.sin(y)) if seg else 0
    return mids(j), dz, sg, sdz


# ---- painted weapons ---------------------------------------------------------------------------------------------
def _canvas(pts, pad=40, up=2):
    P_ = np.array(pts)
    x0, y0 = np.maximum(0, P_.min(0) - pad).astype(int)
    x1, y1 = np.minimum(S, P_.max(0) + pad).astype(int)
    im = Image.new("RGBA", (max(2, (x1 - x0) * up), max(2, (y1 - y0) * up)), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im), (lambda q: (float((q[0] - x0) * up), float((q[1] - y0) * up))), (x0, y0, x1, y1)


def _band(d, P, a, b, w, fill, edge=(20, 16, 14, 255), up=2):
    u = (b - a) / max(1e-6, np.linalg.norm(b - a)); n = np.array([-u[1], u[0]]) * w / 2
    d.polygon([P(a + n), P(b + n), P(b - n), P(a - n)], fill=fill, outline=edge, width=2 * up)


def _finish(im, box):
    x0, y0, x1, y1 = box
    L = np.zeros((S, S, 4), np.float32)
    L[y0:y1, x0:x1] = np.asarray(im.resize((x1 - x0, y1 - y0), Image.LANCZOS)).astype(np.float32)
    return L


def paint_sword(butt, tip, kind):
    L = float(np.linalg.norm(tip - butt))
    u = (tip - butt) / max(1e-6, L); n = np.array([-u[1], u[0]])
    hilt = (0.27 if kind == "katana" else 0.38) * L
    bw, hw = (13.0, 15.0) if kind == "katana" else (11.0, 13.0)
    im, d, P, box = _canvas([butt, tip])
    guard = butt + u * hilt
    curve = lambda t: guard + (tip - guard) * t + n * (0.022 * L * 4 * t * (1 - t))   # a gentle sori
    ts = np.linspace(0, 1, 24)
    back = [curve(t) + n * bw * (1 - 0.65 * t ** 3) / 2 for t in ts]
    edge = [curve(t) - n * bw * (1 - 0.65 * t ** 3) / 2 for t in ts]
    d.polygon([P(q) for q in back + edge[::-1]], fill=(182, 194, 212, 255), outline=(25, 25, 35, 255), width=6)
    d.line([P(curve(t) - n * bw * 0.22) for t in np.linspace(0.02, 0.97, 16)], fill=(242, 246, 252, 255), width=5)
    _band(d, P, butt, guard, hw, (38, 28, 34, 255), (15, 10, 12, 255))
    for t in np.linspace(0.12, 0.88, 6 if kind == "katana" else 4):
        c = butt + (guard - butt) * t
        d.polygon([P(c + u * 5), P(c + n * hw * 0.32), P(c - u * 5), P(c - n * hw * 0.32)], fill=(205, 165, 70, 255))
    g = P(guard); r = hw * 1.9
    d.ellipse([g[0] - r, g[1] - r, g[0] + r, g[1] + r], fill=(196, 150, 52, 255), outline=(60, 40, 10, 255), width=4)
    return _finish(im, box)


def paint_bo(a, b):
    L = np.linalg.norm(b - a); u = (b - a) / max(1e-6, L)
    im, d, P, box = _canvas([a, b])
    _band(d, P, a, b, 14, (132, 88, 48, 255))
    _band(d, P, a + u * 3, b - u * 3, 4, (176, 128, 80, 255), (176, 128, 80, 255))
    for e, sg in ((a, 1), (b, -1)):
        _band(d, P, e, e + u * 26 * sg, 17, (70, 72, 84, 255))
        _band(d, P, e + u * 4 * sg, e + u * 22 * sg, 4, (150, 155, 170, 255), (150, 155, 170, 255))
    return _finish(im, box)


def paint_jitte(hand, direction):
    u = direction / max(1e-6, np.linalg.norm(direction)); n = np.array([-u[1], u[0]])
    butt, tip = hand - u * 34, hand + u * 112
    im, d, P, box = _canvas([butt, tip, hand + n * 20])
    _band(d, P, hand + u * 6, tip, 9, (104, 110, 124, 255))
    _band(d, P, hand + u * 10, tip - u * 4, 3, (190, 196, 210, 255), (190, 196, 210, 255))
    root = hand + u * 22
    _band(d, P, root, root + n * 11, 7, (96, 100, 112, 255))
    _band(d, P, root + n * 11, root + n * 11 + u * 36, 7, (96, 100, 112, 255))
    _band(d, P, butt, hand + u * 8, 11, (150, 32, 32, 255))
    q = P(butt); d.ellipse([q[0] - 12, q[1] - 12, q[0] + 12, q[1] + 12], outline=(70, 72, 84, 255), width=4)
    return _finish(im, box)


# ---- the cut-out figure ------------------------------------------------------------------------------------------
class Figure:
    def __init__(self, cid):
        self.cid = cid
        im = np.asarray(Image.open(ART / cid / "baseline.png").convert("RGBA")).astype(np.float32)
        j = mids(json.loads((ART / cid / "joints.json").read_text()))
        if j["nose"][0] < j["neck"][0] - 4:                    # face right, like the rig
            im = im[:, ::-1].copy(); w = im.shape[1]
            sw = lambda k: ("l" + k[1:]) if k[0] == "r" else ("r" + k[1:]) if k[0] == "l" else k
            j = mids({sw(k): [w - 1 - v[0], v[1]] for k, v in j.items() if k not in ("pelvis", "neck", "ankles", "knees")})
        R0, _, seg0, _ = rig_pose(cid, "idle")
        blen = lambda J: (np.linalg.norm(J["neck"] - J["pelvis"]) + sum(
            np.linalg.norm(J[s + "hip"] - J[s + "kne"]) + np.linalg.norm(J[s + "kne"] - J[s + "ank"]) for s in "rl") / 2)
        fix, lift = SCALE_FIX.get(cid, (1.0, 0))
        k = blen(R0) / max(1.0, blen(j)) * fix
        M = np.array([[k, 0, R0["ankles"][0] - k * j["ankles"][0]], [0, k, R0["ankles"][1] - k * j["ankles"][1] - lift]])
        self.img = cv2.warpAffine(im, M.astype(np.float32), (S, S), flags=cv2.INTER_AREA if k < 1 else cv2.INTER_CUBIC,
                                  borderValue=(0, 0, 0, 0))
        self.j = {n: M[:, :2] @ v + M[:, 2] for n, v in j.items()}
        self.R0, self.seg0 = R0, seg0
        self.T = float(np.linalg.norm(self.j["neck"] - self.j["pelvis"]))
        self.cut()

    # -- cut the art into rigid parts (labels per pixel) --
    def cut(self):
        a = self.img[..., 3]; J = self.j; T = self.T
        ys, xs = np.nonzero(a > 6)
        P = np.stack([xs, ys], 1).astype(float)
        d = lambda u, v: seg_dist(P, J[u], J[v])[0]
        lab = np.full(len(P), "", object)
        # weapon (marked) or sheath (marked, stays on the hip)
        self.weapon = None
        mk = MARKS.get(self.cid)
        if mk:
            m = self.grow(self.mark_mask(P, ys, xs, mk), ys, xs, 3)
            lab[m] = "weapon"
            pts = [np.asarray(q, float) for q in mk["pts"]]
            best = min(((seg_dist(J[s + "wri"][None], a0, b0)[0][0], s, a0 + (b0 - a0) * seg_dist(J[s + "wri"][None], a0, b0)[1][0])
                        for s in "rl" for a0, b0 in zip(pts[:-1], pts[1:])), key=lambda x: x[0])
            dw, side, grip = best
            held = dw < 0.35 * T
            pivot = grip if held else pts[0]
            self.weapon = dict(side=side, pivot=pivot, held=held, dir=(pts[-1] - pivot))
        if self.cid in SHEATH:
            m = self.mark_mask(P, ys, xs, dict(pts=SHEATH[self.cid], w=[16, 14]))
            lab[m & (lab == "")] = "sheath"
        # head: above the neck (minus raised arms)
        arm = {s: np.minimum(d(s + "sho", s + "elb"), d(s + "elb", s + "wri")) for s in "rl"}
        neck_y = J["neck"][1]
        torso_d = d("pelvis", "neck")
        for s in "rl":
            up_d, lo_d = d(s + "sho", s + "elb"), d(s + "elb", s + "wri")
            near = (arm[s] < 0.34 * T) & (arm[s] < torso_d * 0.8) & (lab == "")
            other = arm["l" if s == "r" else "r"]
            near &= arm[s] <= other
            lab[near & (lo_d < up_d)] = s + "fore"
            lab[near & (lo_d >= up_d)] = s + "upper"
        lab[(lab == "") & (P[:, 1] < neck_y + 0.04 * T)] = "head"
        # legs: only for fighters whose legs show (boots, leggings, bare shins); thigh and shin as rigid parts
        if self.cid in LEGS:
            for s in "rl":
                th, sh = d(s + "hip", s + "kne"), d(s + "kne", s + "ank")
                o = "l" if s == "r" else "r"
                mine = np.minimum(th, sh) < np.minimum(d(o + "hip", o + "kne"), d(o + "kne", o + "ank"))
                below = P[:, 1] > J["pelvis"][1] + 0.25 * T
                lab[(lab == "") & mine & below & (sh < 0.22 * T) & (sh <= th)] = s + "shin"
                lab[(lab == "") & mine & below & (th < 0.22 * T) & (th < sh)] = s + "thigh"
            # below the knees everything belongs to a leg (boots, wide trousers): the nearest one
            knee_y = min(J["rkne"][1], J["lkne"][1]) - 0.05 * T
            rest = (lab == "") & (P[:, 1] > knee_y)
            dr = np.minimum(d("rhip", "rkne"), d("rkne", "rank")); dl_ = np.minimum(d("lhip", "lkne"), d("lkne", "lank"))
            for s, mine in (("r", dr <= dl_), ("l", dl_ < dr)):
                lab[rest & mine] = s + "shin"
        # the skirt: everything below the waist; the torso: the rest
        waist = J["pelvis"][1] - 0.12 * T
        lab[(lab == "") & (P[:, 1] >= waist)] = "skirt"
        lab[lab == ""] = "torso"
        lab[lab == "sheath"] = "skirt"            # the sheath rides the hips
        self.parts = {}
        for name in set(lab):
            m = lab == name
            if name == "torso":            # the torso reaches past the waist and covers the seam with the skirt
                m = m | ((lab == "skirt") & (P[:, 1] < waist + 0.12 * T))
            L = np.zeros_like(self.img); L[ys[m], xs[m]] = self.img[ys[m], xs[m]]
            if name == "torso":            # ...fading out at its lower edge
                band = (P[:, 1] >= waist + 0.06 * T) & m
                L[ys[band], xs[band], 3] *= np.clip(1 - (P[band, 1] - (waist + 0.06 * T)) / (0.06 * T), 0, 1)
            self.parts[name] = L
        # fill behind the parts that move away from the torso (arms, weapon): inpaint inside the body outline
        hole = np.zeros(a.shape, np.uint8)
        moving = np.isin(lab, ["rupper", "rfore", "lupper", "lfore", "weapon"])
        inside = moving & (torso_d < 0.42 * T)
        hole[ys[inside], xs[inside]] = 255
        for base in ("torso", "skirt"):
            B = self.parts.get(base)
            if B is None or not hole.any():
                continue
            mine = hole.copy()
            if base == "torso":
                mine[int(waist):] = 0
            else:
                mine[:int(waist)] = 0
            if not mine.any():
                continue
            rgb = np.clip(B[..., :3], 0, 255).astype(np.uint8)
            fill = cv2.inpaint(rgb, (((mine > 0) | (B[..., 3] < 8)) * 255).astype(np.uint8), 11, cv2.INPAINT_NS)
            B[..., :3] = np.where(mine[..., None] > 0, fill, B[..., :3])
            B[..., 3] = np.where(mine > 0, 255, B[..., 3])
        # overlap at the joints: each limb part grows a little toward its parent so seams never open
        for name in ("rupper", "lupper", "rfore", "lfore", "head", "rshin", "lshin", "rthigh", "lthigh"):
            L = self.parts.get(name)
            if L is not None:
                al = cv2.dilate((L[..., 3] > 8).astype(np.uint8), np.ones((5, 5), np.uint8))
                grow = (al > 0) & (L[..., 3] < 8) & (self.img[..., 3] > 8)
                L[grow] = self.img[grow]

    def grow(self, m, ys, xs, px):
        """A pixel mask grown by px into the art's soft edges."""
        g = np.zeros(self.img.shape[:2], np.uint8)
        g[ys[m], xs[m]] = 1
        g = cv2.dilate(g, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * px + 1, 2 * px + 1)))
        return g[ys, xs] > 0

    def mark_mask(self, P, ys, xs, mk):
        a = self.img[..., 3]
        pts = [np.asarray(q, float) for q in mk["pts"]]
        dl, wid = poly_dist(P, pts, mk["w"])
        r = int(round(max(mk["w"]) * 0.6 + 4))
        solid = (a > 96).astype(np.uint8)
        opened = cv2.morphologyEx(solid, cv2.MORPH_OPEN, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * r + 1, 2 * r + 1)))
        band = dl < wid * 0.5 + 16
        thin = (solid[ys, xs] > 0) & (opened[ys, xs] == 0)
        m2 = np.zeros(a.shape, np.uint8)
        m2[ys[band & thin], xs[band & thin]] = 1
        m2[ys[dl < wid * 0.15], xs[dl < wid * 0.15]] = 1
        k = max(3, int(max(mk["w"]) * 0.5) | 1)
        m2 = cv2.morphologyEx(m2, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k)))
        m = (m2[ys, xs] > 0) & band
        if mk.get("solid"):
            body = np.min([seg_dist(P, self.j[u], self.j[v])[0] for u, v in
                           (("pelvis", "neck"), ("rhip", "rkne"), ("lhip", "lkne"), ("rkne", "rank"), ("lkne", "lank"))], axis=0)
            m |= (dl < wid * 0.5) & ((body > 0.3 * self.T) | (dl < wid * 0.2))
        return m

    # -- pose the parts --
    def joints_for(self, R1):
        """The fighter's joints for a rig pose: the rig's turn since idle, applied to the fighter's own bones."""
        R0, J0 = self.R0, self.j
        sw = self.weapon and self.weapon["side"] != ("l" if ROSTER[self.cid]["weapon"] == "yumi" else "r")

        def bone(u, v, ru=None, rv=None, reach=False):
            ru, rv = ru or u, rv or v
            r0, r1 = R0[rv] - R0[ru], R1[rv] - R1[ru]
            k = float(np.clip(np.linalg.norm(r1) / max(1e-6, np.linalg.norm(r0)), 0.6, 1.3))
            rest = J0[v] - J0[u]
            delta = wrap(ang(r1) - ang(r0))
            a = ang(rest) + delta
            if reach:                     # strikes reach the rig's real direction
                lam = min(1.0, abs(delta) / math.radians(40))
                a += wrap(ang(r1) - a) * lam
            return np.array([math.cos(a), math.sin(a)]) * np.linalg.norm(rest) * k
        out = {"pelvis": J0["pelvis"] + (R1["pelvis"] - R0["pelvis"])}
        out["neck"] = out["pelvis"] + bone("pelvis", "neck")
        tor = wrap(ang(out["neck"] - out["pelvis"]) - ang(J0["neck"] - J0["pelvis"]))
        out["nose"] = out["neck"] + bone("neck", "nose")
        for s in "rl":
            out[s + "sho"] = out["neck"] + rot(J0[s + "sho"] - J0["neck"], tor)
            out[s + "hip"] = out["pelvis"] + (J0[s + "hip"] - J0["pelvis"])
        for s in "rl":
            rs = ("l" if s == "r" else "r") if sw else s
            out[s + "elb"] = out[s + "sho"] + bone(s + "sho", s + "elb", rs + "sho", rs + "elb", True)
            out[s + "wri"] = out[s + "elb"] + bone(s + "elb", s + "wri", rs + "elb", rs + "wri", True)
            out[s + "kne"] = out[s + "hip"] + bone(s + "hip", s + "kne")
            out[s + "ank"] = out[s + "kne"] + bone(s + "kne", s + "ank")
        floor0 = max(J0["lank"][1], J0["rank"][1]) - max(R0["lank"][1], R0["rank"][1])
        rig_low = max(R1["lank"][1], R1["rank"][1])
        if abs(rig_low - max(R0["lank"][1], R0["rank"][1])) < 18:          # grounded: feet on the floor line
            dy = rig_low + floor0 - max(out["lank"][1], out["rank"][1])
            out = {k: v + np.array([0, dy]) for k, v in out.items()}
        out["ankles"] = (out["lank"] + out["rank"]) / 2
        out["knees"] = (out["lkne"] + out["rkne"]) / 2
        return out, sw

    @staticmethod
    def rigid(a0, b0, a1, b1, stretch=True):
        """2x3 affine taking the segment a0->b0 onto a1->b1 (rotation, length stretch along the bone only)."""
        d0, d1 = b0 - a0, b1 - a1
        l0, l1 = np.linalg.norm(d0), np.linalg.norm(d1)
        th = ang(d1) - ang(d0)
        k = float(np.clip(l1 / max(1e-6, l0), 0.75, 1.3)) if stretch else 1.0
        e = d0 / max(1e-6, l0)
        A = np.array([[math.cos(th), -math.sin(th)], [math.sin(th), math.cos(th)]]) @ (np.eye(2) + (k - 1) * np.outer(e, e))
        return np.hstack([A, (a1 - A @ a0)[:, None]])

    def render(self, pose):
        R1, dz, seg, sdz = rig_pose(self.cid, pose)
        J0 = self.j
        J, sw = self.joints_for(R1)
        z = lambda ks: float(np.mean([dz[k] for k in ks]))
        rs = lambda s: ("l" if s == "r" else "r") if sw else s
        L = []                                        # (depth, part name, 2x3 affine) or (depth, painted layer)
        # skirt: about the hips: follow the pelvis, lean toward where the feet went, squash a little in a crouch,
        # widen a little in a wide stance, turn a little with the legs -- all bounded, so robes stay robes
        h0 = J0["ankles"] - J0["pelvis"]; h1 = J["ankles"] - J["pelvis"]
        sy = float(np.clip(h1[1] / max(1e-6, h0[1]), 0.72, 1.05))
        spread0 = abs(J0["lank"][0] - J0["rank"][0]) + 1; spread1 = abs(J["lank"][0] - J["rank"][0]) + 1
        sx = float(np.clip(1 + 0.35 * (spread1 / spread0 - 1), 0.92, 1.22))
        lean = float(np.clip((h1[0] - h0[0]) / max(1e-6, h0[1]), -0.35, 0.35))
        turn = float(np.clip(wrap(ang(h1) - ang(h0)), -0.2, 0.2)) * 0.4
        A = np.array([[sx, lean], [0, sy]]) @ np.array([[math.cos(turn), -math.sin(turn)], [math.sin(turn), math.cos(turn)]])
        Ms = np.hstack([A, (J["pelvis"] - A @ J0["pelvis"])[:, None]])
        L.append((z(["rhip", "lhip"]) - 0.02, "skirt", Ms))
        L.append((z(["neck", "rhip", "lhip"]), "torso", self.rigid(J0["pelvis"], J0["neck"], J["pelvis"], J["neck"], False)))
        L.append((z(["neck"]) + 0.01, "head", self.rigid(J0["neck"], J0["nose"], J["neck"], J["nose"], False)))
        for s in "rl":
            L.append((dz[s + "kne"] - 0.01, s + "thigh", self.rigid(J0[s + "hip"], J0[s + "kne"], J[s + "hip"], J[s + "kne"])))
            L.append((dz[s + "ank"] - 0.005, s + "shin", self.rigid(J0[s + "kne"], J0[s + "ank"], J[s + "kne"], J[s + "ank"])))
            zz = z([rs(s) + "sho", rs(s) + "elb", rs(s) + "wri"])
            L.append((zz + 0.02, s + "upper", self.rigid(J0[s + "sho"], J0[s + "elb"], J[s + "sho"], J[s + "elb"])))
            L.append((zz + 0.025, s + "fore", self.rigid(J0[s + "elb"], J0[s + "wri"], J[s + "elb"], J[s + "wri"])))
        painted = []
        if self.weapon and seg is not None:
            w = self.weapon
            d1, d0 = seg[1] - seg[0], self.seg0[1] - self.seg0[0]
            delta = wrap(ang(d1) - ang(d0)); lam = min(1.0, abs(delta) / math.radians(40))
            ra = ang(w["dir"])
            th = delta + wrap(ang(d1) - (ra + delta)) * lam
            A = np.array([[math.cos(th), -math.sin(th)], [math.sin(th), math.cos(th)]])
            off = w["pivot"] - J0[w["side"] + "wri"]
            hilt = J[w["side"] + "wri"] + (off if w["held"] else off * (1 - lam))
            L.append((sdz + 0.03, "weapon", np.hstack([A, (hilt - A @ w["pivot"])[:, None]])))
        if seg is not None:
            shift = J["rwri"] - R1["rwri"]
            kind = DRAWN.get(self.cid)
            if kind:
                d1, d0 = seg[1] - seg[0], self.seg0[1] - self.seg0[0]
                swing = abs(wrap(ang(d1) - ang(d0)))
                moved = np.linalg.norm((seg[0] + seg[1] - self.seg0[0] - self.seg0[1]) / 2)
                if swing > math.radians(22) or moved > 60:           # drawn for the move, sheathed when calm
                    if kind == "tanto":
                        u = d1 / max(1e-6, np.linalg.norm(d1))
                        painted.append((sdz + 0.03, paint_sword(J["rwri"] - u * 38, J["rwri"] + u * 150, "tanto")))
                    else:
                        painted.append((sdz + 0.03, paint_sword(seg[0] + shift, seg[1] + shift, "katana")))
            if PAINTED.get(self.cid):
                painted.append((sdz + 0.03, paint_bo(seg[0] + shift, seg[1] + shift)))
                painted.append((z(["lsho", "lelb", "lwri"]) + 0.03, paint_jitte(J["lwri"], J["lwri"] - J["lelb"])))
        out = np.zeros((S, S, 4), np.float32)
        items = [(dd, self.parts[n], M) for dd, n, M in L if n in self.parts] + [(dd, P_, None) for dd, P_ in painted]
        for _, src_img, M in sorted(items, key=lambda x: x[0]):
            layer = src_img if M is None else cv2.warpAffine(src_img, np.float32(M), (S, S), flags=cv2.INTER_CUBIC,
                                                             borderValue=(0, 0, 0, 0))
            a = layer[..., 3:4] / 255.0
            out[..., :3] = layer[..., :3] * a + out[..., :3] * (1 - a)
            out[..., 3:4] = 255 * a + out[..., 3:4] * (1 - a)
        return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8), "RGBA")


# ---- what to draw --------------------------------------------------------------------------------------------
def keys_for(cid):
    import gen_sprites as gs
    return [k for k in gs.frames_for(cid) if k not in ("idle3", "idle4", "walk5", "walk6", "walk7", "walk8")]


def ease(t):
    return t * t * (3 - 2 * t)


def plan(cid):
    import gen_sprites as gs
    W = ROSTER[cid]["weapon"]
    P = lambda k: dict(rig2d.pose_for(W, gs.pose_name(cid, k)))
    keys = keys_for(cid)
    jobs = [(k, P(k)) for k in keys]
    for i in range(N_IDLE):
        jobs.append((f"idle~{i:02d}", rig2d.blend(P("idle"), P("idle2"), 0.5 - 0.5 * math.cos(2 * math.pi * i / N_IDLE))))
    seq = ["walk1", "walk2", "walk3", "walk4"]
    for i in range(N_WALK):
        u = i / N_WALK * 4; a = int(u) % 4
        jobs.append((f"walk~{i:02d}", rig2d.blend(P(seq[a]), P(seq[(a + 1) % 4]), ease(u - int(u)))))
    pairs = set()
    for k in keys:
        if k.endswith("_w") and k[:-2] + "_s" in keys:
            pairs |= {("idle", k), (k, k[:-2] + "_s"), (k[:-2] + "_s", "idle")}
    for k, base in (("light", "idle"), ("kick", "idle"), ("cr_light", "crouch"), ("cr_heavy", "crouch"),
                    ("j_attack", "jump"), ("block", "idle"), ("cblock", "crouch"), ("hit", "idle"),
                    ("crouch", "idle"), ("jump", "idle"), ("victory", "idle")):
        if k in keys:
            pairs |= {(base, k), (k, base)}
    for a, b in sorted(pairs):
        for i in range(1, N_TRANS):
            jobs.append((f"{a}>{b}~{i}", rig2d.blend(P(a), P(b), ease(i / N_TRANS))))
    return jobs


def fname(n):
    return n.replace(">", "_to_") + ".png"


def cmd_render(cid, only=None):
    t0 = time.time()
    fig = Figure(cid)
    out = OUT / cid; out.mkdir(parents=True, exist_ok=True)
    jobs = [j for j in plan(cid) if not only or j[0] in only]
    for i, (name, p) in enumerate(jobs):
        fig.render(p).save(out / fname(name))
        if i % 50 == 0:
            print(f"{cid} {i + 1}/{len(jobs)} {time.time() - t0:.0f}s", flush=True)
    if not only:
        (out / "frames.json").write_text(json.dumps([n for n, _ in jobs]))
    print(f"{cid} rendered {len(jobs)} frames in {time.time() - t0:.0f}s", flush=True)


def cmd_pack(cid):
    src = OUT / cid
    names = json.loads((src / "frames.json").read_text())
    fs = int(S * PACK_SCALE)
    crops = []
    for n in names:
        im = Image.open(src / fname(n)).resize((fs, fs), Image.LANCZOS)
        bb = im.getchannel("A").point(lambda v: 255 if v > 10 else 0).getbbox() or (0, 0, 2, 2)
        bb = (max(0, bb[0] - 2), max(0, bb[1] - 2), min(fs, bb[2] + 2), min(fs, bb[3] + 2))
        crops.append((n, im.crop(bb), bb))
    pages, frames = [], {}
    page = None; x = y = shelf = 0
    for i in sorted(range(len(crops)), key=lambda i: -crops[i][1].height):
        n, c, bb = crops[i]
        if page is None or x + c.width > PAGE:
            x = 0; y += shelf; shelf = 0
        if page is None or y + c.height > PAGE:
            page = Image.new("RGBA", (PAGE, PAGE), (0, 0, 0, 0)); pages.append(page); x = y = shelf = 0
        page.paste(c, (x, y))
        frames[n] = [len(pages) - 1, x, y, c.width, c.height, bb[0], bb[1]]
        x += c.width + 2; shelf = max(shelf, c.height + 2)
    dst = ROOT / "assets" / "sprites" / cid; dst.mkdir(parents=True, exist_ok=True)
    for old in dst.glob("*.webp"):
        old.unlink()
    sizes = []
    for i, p in enumerate(pages):
        h = 1 << max(8, math.ceil(math.log2((p.getbbox() or (0, 0, 4, 4))[3])))
        p.crop((0, 0, PAGE, min(PAGE, h))).save(dst / f"atlas_{i}.webp", "WEBP", quality=92, method=6)
        sizes.append([PAGE, min(PAGE, h)])
    meta = {"atlas": True, "size": fs, "pages": [f"atlas_{i}.webp" for i in range(len(pages))], "pageSize": sizes,
            "anchor": [rig2d.FRAME_ROOT[0] / S, rig2d.FRAME_ROOT[1] / S], "metersPerFrame": S / rig2d.PPM,
            "nTrans": N_TRANS, "nIdle": N_IDLE, "nWalk": N_WALK, "frames": frames}
    (dst / "meta.json").write_text(json.dumps(meta))
    print("packed", cid, len(frames), "frames on", len(pages), "pages", flush=True)


def cmd_sheet(cid, keys=None):
    keys = keys or ["idle", "walk1", "walk3", "crouch", "jump", "block", "hit", "light", "med_w", "med_s",
                    "heavy_w", "heavy_s", "kick", "cr_heavy", "j_attack", "super_s", "victory"]
    tw = 220
    sheet = Image.new("RGB", (tw * 9, (tw + 16) * 2), "white")
    for i, k in enumerate(keys[:18]):
        p = OUT / cid / fname(k)
        if not p.exists():
            continue
        im = Image.open(p); bg = Image.new("RGBA", im.size, "white"); bg.alpha_composite(im)
        sheet.paste(bg.convert("RGB").crop((62, 100, 962, 1000)).resize((tw, tw)), (i % 9 * tw, i // 9 * (tw + 16) + 14))
        ImageDraw.Draw(sheet).text((i % 9 * tw + 3, i // 9 * (tw + 16)), k, fill=(200, 0, 0))
    sheet.save(OUT / cid / "_sheet.png"); print(OUT / cid / "_sheet.png")


if __name__ == "__main__":
    cmd, cid = sys.argv[1], sys.argv[2]
    only = sys.argv[sys.argv.index("--only") + 1].split(",") if "--only" in sys.argv else None
    {"render": lambda: cmd_render(cid, only), "pack": lambda: cmd_pack(cid), "sheet": lambda: cmd_sheet(cid)}[cmd]()
