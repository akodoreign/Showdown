"""Pose library + skeleton solver for the sprite pipeline.

Each pose is authored in body space (meters; facing +X, up +Y, +Z = the fighter's left), solved with 2-bone IK,
projected to a fixed 1024x1024 frame (root at FRAME_ROOT, 300 px per meter, a 3/4 turn toward the viewer) and
drawn as an OpenPose (COCO-18) guide plus a weapon scribble guide for ControlNet Union.
Every frame of every fighter shares the same anchor, so the keyed sprites line up in the game.
"""
import math
import numpy as np
from PIL import Image, ImageDraw

SIZE = 1024
PPM = 300.0
FRAME_ROOT = (430, 930)     # pixel of the root (ground between the feet)
YAW = math.radians(-35)

WEAPONS = {  # forward / backward extent from the weapon hand along the weapon, grip offset for the off hand
    'katana': (0.82, 0.24, 0.2, True), 'nodachi': (1.05, 0.3, 0.24, True), 'kodachi': (0.56, 0.16, 0, False),
    'tanto': (0.33, 0.12, 0, False), 'yari': (1.45, 0.75, 0.55, True), 'bo': (0.9, 0.9, 0.5, True),
    'tetsubo': (1.2, 0.3, 0.28, True), 'yumi': (1.22, 0.78, 0.12, True), 'fists': (0, 0, 0, False),
}
CLASS = {'katana': 'sword', 'nodachi': 'sword', 'kodachi': 'blade1', 'tanto': 'blade1', 'yari': 'pole', 'bo': 'pole',
         'tetsubo': 'club', 'yumi': 'bow', 'fists': 'fist'}

DEFAULT = dict(hx=0.0, hy=0.0, hp=0.0, lean=5.0, twist=-15.0, tilt=0.0, head=(0.0, 12.0), wh=(0.32, 1.12, -0.02),
               oh=(0.1, 1.08, 0.22), gripW=1.0, wa=42.0, wy=0.0, wb=0.0, fl=(-0.22, 0.05), fr=(0.22, 0.05),
               fall=0.0, py=0.0, px=0.0, owa=60.0)


def P(base=None, **kw):
    d = dict(DEFAULT if base is None else base)
    d.update(kw)
    return d


# ------------------------------------------------------------------ armed (two-handed sword) library
S = P(hy=-0.06, lean=6)
A = {
    'idle': S,
    'idle2': P(S, hy=-0.08, wh=(0.32, 1.1, -0.02), head=(4, 12)),
    'walk1': P(S, fl=(-0.05, 0.05), fr=(0.34, 0.05), hy=-0.08),
    'walk2': P(S, fl=(0.06, 0.16), fr=(0.12, 0.05), hy=-0.03),
    'walk3': P(S, fl=(0.28, 0.05), fr=(-0.12, 0.05), hy=-0.08),
    'walk4': P(S, fl=(0.1, 0.05), fr=(0.04, 0.16), hy=-0.03),
    'crouch': P(S, hy=-0.4, lean=16, wh=(0.38, 0.82, -0.02), wa=65, fl=(-0.28, 0.05), fr=(0.3, 0.05), twist=-10),
    'jump': P(S, wh=(0.3, 1.25, -0.02), wa=30, fl=(-0.12, 0.45), fr=(0.22, 0.5), lean=5),
    'block': P(S, hy=-0.08, lean=-4, twist=0, wh=(0.34, 1.2, 0.02), wa=8, hx=-0.05, fl=(-0.28, 0.05), fr=(0.15, 0.05)),
    'cblock': P(S, hy=-0.4, lean=8, wh=(0.36, 0.86, 0.02), wa=0, fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'hit': P(S, hx=-0.12, lean=-22, head=(-20, 0), wh=(0.15, 1.25, -0.15), wa=20, twist=-20, fl=(-0.32, 0.05), fr=(0.1, 0.05)),
    'down': P(S, fall=86, py=0.12, px=0.75, wh=(0.25, 1.2, -0.3), wa=-30, gripW=0, oh=(0.3, 1.25, 0.3), fl=(0.05, 0.05), fr=(0.2, 0.12), lean=0, twist=0),
    'victory': P(S, wh=(0.25, 1.78, -0.05), wa=-5, lean=-8, head=(-12, 10), hy=0, fl=(-0.2, 0.05), fr=(0.2, 0.05), twist=-25),
    # normals (w = wind-up, s = strike)
    'light': P(S, wh=(0.55, 1.12, 0.02), wa=115, twist=10, lean=14, fr=(0.32, 0.05)),
    'med_w': P(S, wh=(0.05, 1.2, -0.32), wa=92, wy=110, twist=-45, lean=0),
    'med_s': P(S, wh=(0.5, 1.18, 0.02), wa=92, wy=-10, twist=5, lean=10, fr=(0.35, 0.05)),
    'heavy_w': P(S, wh=(0.0, 1.62, -0.05), wa=-55, lean=-10, twist=-20, hy=0, fr=(0.25, 0.05)),
    'heavy_s': P(S, wh=(0.55, 0.95, 0), wa=128, lean=24, twist=12, hy=-0.16, hx=0.12, fr=(0.52, 0.05), fl=(-0.34, 0.05)),
    'kick': P(S, wh=(0.12, 1.2, -0.1), wa=25, lean=-10, fr=(0.62, 0.66), fl=(-0.2, 0.05), hy=-0.02),   # waist-high: a head-high
    # kick made SDXL draw the hakama as one giant sheet of a leg
    'cr_light': P(S, hy=-0.4, lean=22, wh=(0.6, 0.62, 0.02), wa=100, fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'cr_heavy': P(S, hy=-0.45, lean=25, wh=(0.62, 0.42, 0.02), wa=100, wy=-20, fl=(-0.3, 0.05), fr=(0.45, 0.05)),
    'j_attack': P(S, wh=(0.55, 0.85, 0), wa=145, lean=20, fl=(-0.12, 0.45), fr=(0.22, 0.5)),
    'grab_w': P(S, gripW=0, oh=(0.58, 1.25, 0.1), wh=(0.1, 1.05, -0.2), wa=30, lean=10, fr=(0.32, 0.05)),
    'grab_s': P(S, gripW=0, oh=(-0.3, 1.4, 0.15), wh=(0.1, 1.05, -0.2), wa=30, twist=-60, lean=-15),
    # special-move anims
    'iai_w': P(S, wh=(-0.05, 0.98, 0.14), wa=-100, gripW=0, oh=(0.02, 0.95, 0.18), hy=-0.22, lean=25, twist=-10, fr=(0.4, 0.05), fl=(-0.4, 0.05)),
    'iai_s': P(S, wh=(0.62, 1.22, -0.1), wa=95, gripW=0, oh=(-0.15, 1.0, 0.22), hy=-0.25, lean=20, twist=30, fr=(0.62, 0.05), fl=(-0.48, 0.05)),
    'sheathe_w': P(S, wh=(-0.05, 0.98, 0.14), wa=-100, gripW=0, oh=(0.02, 0.95, 0.18), hy=-0.18, lean=18, twist=-10, fr=(0.35, 0.05), fl=(-0.35, 0.05)),
    'sheathe_s': P(S, wh=(0.0, 1.0, 0.12), wa=-95, gripW=0, oh=(0.05, 0.98, 0.18), hy=-0.24, lean=24, twist=-12, head=(-5, 10), fr=(0.4, 0.05), fl=(-0.42, 0.05)),
    'evade_w': P(S, hx=-0.25, lean=-10, hy=-0.2, twist=-35, fl=(-0.45, 0.05), fr=(0.05, 0.05), wh=(0.1, 1.0, -0.1), wa=70),
    'evade_s': P(S, hx=-0.3, lean=-14, hy=-0.28, twist=-45, fl=(-0.5, 0.05), fr=(0.0, 0.05), wh=(0.15, 0.95, -0.12), wa=80),
    'rising_w': P(S, hy=-0.34, lean=18, wh=(0.35, 0.55, 0), wa=150, fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'rising_s': P(S, hy=0, lean=-15, wh=(0.3, 1.95, 0), wa=5, fl=(-0.1, 0.4), fr=(0.15, 0.3)),
    'throw_w': P(S, wh=(-0.15, 1.55, -0.1), wa=95, twist=-35, lean=-10, gripW=0, oh=(0.38, 1.35, 0.22), fr=(0.2, 0.05)),
    'throw_s': P(S, wh=(0.62, 1.35, 0), wa=95, twist=20, lean=18, gripW=0, oh=(-0.1, 1.15, 0.22), fr=(0.42, 0.05)),
    'cast_w': P(S, gripW=0, oh=(0.0, 1.45, 0.22), wh=(0.1, 1.1, -0.2), wa=40, lean=-8, twist=-20),
    'cast_s': P(S, gripW=0, oh=(0.62, 1.35, 0.15), wh=(0.15, 1.1, -0.2), wa=30, lean=12, twist=15, fr=(0.38, 0.05)),
    'slam_w': P(S, wh=(0.05, 1.75, -0.05), wa=-20, lean=-12, hy=0.0, fr=(0.25, 0.05)),
    'slam_s': P(S, wh=(0.62, 0.45, 0), wa=168, lean=32, hy=-0.3, hx=0.1, fr=(0.48, 0.05), fl=(-0.36, 0.05)),
    'pray_w': P(S, gripW=0, wh=(0.2, 1.0, -0.2), wa=20, oh=(0.25, 1.3, 0.05), head=(15, 0), hy=-0.1, lean=8),
    'pray_s': P(S, gripW=0, wh=(0.2, 1.0, -0.2), wa=20, oh=(0.28, 1.38, 0.0), head=(25, 0), hy=-0.16, lean=12),
    'remedy_w': P(S, gripW=0, wh=(0.25, 1.0, -0.2), wa=30, oh=(0.35, 1.2, 0.15), head=(15, 0), hy=-0.1, lean=10),
    'remedy_s': P(S, gripW=0, wh=(0.25, 1.0, -0.2), wa=30, oh=(0.18, 1.55, 0.04), head=(-22, 0), hy=-0.05, lean=-6),
    'thrust_w': P(S, wh=(0.02, 1.12, -0.08), wa=88, hx=-0.1, twist=-30, fr=(0.15, 0.05)),
    'thrust_s': P(S, wh=(0.65, 1.15, 0), wa=88, hx=0.18, lean=16, twist=10, fr=(0.58, 0.05), fl=(-0.26, 0.05)),
    'lunge_w': P(S, wh=(0.05, 1.05, -0.1), wa=80, hx=-0.1, twist=-30, hy=-0.2, lean=20, fr=(0.2, 0.05)),
    'lunge_s': P(S, wh=(0.75, 1.0, 0), wa=95, hx=0.25, lean=30, twist=12, hy=-0.32, fr=(0.75, 0.05), fl=(-0.45, 0.05)),
    'flurry_w': P(S, wh=(0.5, 1.4, -0.2), wa=40, wy=60, twist=-25, lean=10, fr=(0.32, 0.05)),
    'flurry_s': P(S, wh=(0.6, 1.05, 0.1), wa=120, wy=-40, twist=25, lean=18, fr=(0.42, 0.05)),
    'spin_w': P(S, twist=-55, wh=(0.05, 1.1, -0.35), wa=95, wy=110, hy=-0.1),
    'spin_s': P(S, twist=40, wh=(0.35, 1.12, 0.45), wa=95, wy=-120, hy=-0.15, lean=10, fr=(0.35, 0.05)),
    'vanish_w': P(S, hy=-0.45, lean=30, wh=(0.25, 0.75, -0.15), wa=110, fl=(-0.3, 0.05), fr=(0.25, 0.05)),
    'vanish_s': P(S, hy=-0.5, lean=40, twist=-60, wh=(0.1, 0.7, -0.25), wa=120, gripW=0, oh=(0.25, 0.9, 0.3), fl=(-0.35, 0.05), fr=(0.2, 0.05)),
    'lob_w': P(S, gripW=0, oh=(-0.2, 0.9, 0.25), wh=(0.25, 1.05, -0.2), wa=40, lean=6, twist=-20),
    'lob_s': P(S, gripW=0, oh=(0.5, 1.55, 0.18), wh=(0.25, 1.05, -0.2), wa=40, lean=-4, twist=10, fr=(0.3, 0.05)),
    'openarms_w': P(S, gripW=0, oh=(0.25, 1.2, 0.35), wh=(0.25, 1.2, -0.35), wa=10, lean=0),
    'openarms_s': P(S, gripW=0, oh=(0.2, 1.5, 0.5), wh=(0.2, 1.5, -0.5), wa=0, lean=-12, head=(-15, 0), twist=0),
    'command_w': P(S, gripW=0, oh=(0.1, 1.2, 0.25), wh=(0.2, 1.1, -0.15), wa=30, lean=4),
    'command_s': P(S, gripW=0, oh=(0.6, 1.65, 0.15), wh=(0.2, 1.1, -0.15), wa=30, lean=-5, head=(-10, 0), fr=(0.3, 0.05)),
    'roar_w': P(S, gripW=0, oh=(0.2, 1.3, 0.2), wh=(0.2, 1.3, -0.2), wa=30, lean=10, head=(10, 0), hy=-0.1),
    'roar_s': P(S, gripW=0, oh=(0.1, 1.0, 0.35), wh=(0.15, 1.0, -0.35), wa=150, lean=-18, head=(-25, 0), hy=-0.15, fl=(-0.36, 0.05), fr=(0.3, 0.05)),
    'study_w': P(S, gripW=0, oh=(0.2, 1.4, 0.1), wh=(0.25, 1.05, -0.15), wa=40, head=(5, 0)),
    'study_s': P(S, gripW=0, oh=(0.15, 1.6, 0.06), wh=(0.25, 1.05, -0.15), wa=40, head=(10, 0), lean=2),
    'point_w': P(S, gripW=0, oh=(0.25, 1.35, 0.15), wh=(0.25, 1.05, -0.15), wa=40),
    'point_s': P(S, gripW=0, oh=(0.68, 1.48, 0.1), wh=(0.25, 1.05, -0.15), wa=40, lean=10, fr=(0.32, 0.05)),
    'charm_w': P(S, gripW=0, oh=(0.2, 1.2, 0.2), wh=(0.3, 1.05, -0.15), wa=50),
    'charm_s': P(S, gripW=0, oh=(0.4, 1.55, 0.12), wh=(0.3, 1.05, -0.15), wa=50, head=(-8, 0), lean=-4),
    'pounce_w': P(S, hy=-0.4, lean=32, fl=(-0.3, 0.05), fr=(0.25, 0.05)),
    'pounce_s': P(S, lean=32, fl=(-0.15, 0.45), fr=(0.25, 0.55), wh=(0.65, 1.3, -0.1), oh=(0.62, 1.32, 0.12), gripW=0),
    'super_w': P(S, hy=-0.25, lean=20, twist=-35, wh=(-0.1, 1.05, -0.25), wa=-80, head=(0, 25), fl=(-0.45, 0.05), fr=(0.35, 0.05)),
    'super_s': P(S, hy=-0.3, lean=26, twist=25, wh=(0.75, 1.15, 0.05), wa=100, hx=0.2, fr=(0.7, 0.05), fl=(-0.5, 0.05)),
}
A['breath_w'], A['breath_s'] = A['roar_w'], A['cast_s']
A['palm_w'], A['palm_s'] = A['cast_w'], A['cast_s']
A['uppercut_w'], A['uppercut_s'] = A['rising_w'], A['rising_s']
A['spinup_w'], A['spinup_s'] = A['rising_w'], A['rising_s']
A['flip_w'], A['flip_s'] = A['rising_w'], A['rising_s']
A['heavy2_w'], A['heavy2_s'] = A['heavy_w'], A['heavy_s']
A['draw_w'], A['draw_s'] = A['throw_w'], A['throw_s']
A['grab2_w'], A['grab2_s'] = A['grab_w'], A['grab_s']

# per-class adjustments (stance + a few signature strikes)
POLE = {'idle': P(S, wa=72, wh=(0.25, 1.05, -0.05)), 'idle2': P(S, wa=72, wh=(0.25, 1.03, -0.05), hy=-0.08),
        'med_w': A['thrust_w'], 'med_s': A['thrust_s'], 'light': P(A['thrust_s'], wh=(0.5, 1.2, 0), hx=0.08),
        'cr_light': P(A['cr_light'], wa=92, wh=(0.55, 0.7, 0))}
CLUB = {'idle': P(S, wa=18, wh=(0.22, 1.12, -0.06)), 'idle2': P(S, wa=20, wh=(0.22, 1.1, -0.06), hy=-0.08),
        'heavy_w': A['slam_w'], 'heavy_s': A['slam_s']}
BLADE1 = {k: P(v, gripW=0, oh=v['oh'] if v.get('gripW', 1) == 0 else (0.12, 1.12, 0.24)) for k, v in A.items()}
BLADE1['idle'] = P(BLADE1['idle'], wa=70, wh=(0.38, 1.1, -0.05))
BLADE1['idle2'] = P(BLADE1['idle2'], wa=72, wh=(0.38, 1.08, -0.05))

# fist library
F0 = P(hy=-0.1, lean=8, twist=-20, gripW=0, wh=(0.32, 1.25, -0.1), oh=(0.42, 1.35, 0.12), fl=(-0.22, 0.05), fr=(0.25, 0.05))
FIST = dict(A)
FIST.update({
    'idle': F0, 'idle2': P(F0, hy=-0.12, wh=(0.32, 1.23, -0.1)),
    'walk1': P(F0, fl=(-0.05, 0.05), fr=(0.34, 0.05)), 'walk2': P(F0, fl=(0.06, 0.16), fr=(0.12, 0.05), hy=-0.06),
    'walk3': P(F0, fl=(0.28, 0.05), fr=(-0.12, 0.05)), 'walk4': P(F0, fl=(0.1, 0.05), fr=(0.04, 0.16), hy=-0.06),
    'crouch': P(F0, hy=-0.4, lean=16, wh=(0.35, 0.9, -0.08), oh=(0.42, 1.0, 0.12), fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'jump': P(F0, fl=(-0.12, 0.45), fr=(0.22, 0.5), hy=0),
    'block': P(F0, oh=(0.36, 1.5, 0.1), wh=(0.3, 1.42, -0.08), lean=-4, hx=-0.05, twist=0),
    'cblock': P(F0, hy=-0.4, oh=(0.38, 1.1, 0.1), wh=(0.33, 1.02, -0.08), lean=8, fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'hit': P(F0, hx=-0.12, lean=-22, head=(-20, 0), wh=(0.1, 1.3, -0.2), oh=(0.15, 1.35, 0.25), fl=(-0.32, 0.05), fr=(0.1, 0.05)),
    'victory': P(F0, wh=(0.25, 1.85, -0.1), oh=(0.1, 1.15, 0.2), lean=-8, head=(-12, 10), hy=0),
    'light': P(F0, oh=(0.75, 1.42, 0.08), twist=-5, lean=10),
    'med_w': P(F0, wh=(0.1, 1.25, -0.2), twist=-35),
    'med_s': P(F0, wh=(0.78, 1.32, -0.02), twist=25, lean=15, fr=(0.35, 0.05)),
    'heavy_w': P(F0, wh=(-0.05, 1.2, -0.25), twist=-40, hy=-0.05),
    'heavy_s': P(F0, wh=(0.88, 1.25, 0.0), twist=35, lean=22, hx=0.15, fr=(0.55, 0.05), hy=-0.12),
    'kick': P(F0, lean=-12, fr=(0.68, 0.75), hy=-0.02),
    'cr_light': P(F0, hy=-0.4, lean=18, oh=(0.68, 0.8, 0.08), fl=(-0.28, 0.05), fr=(0.3, 0.05)),
    'cr_heavy': P(F0, hy=-0.55, lean=0, fr=(0.95, 0.06), fl=(-0.25, 0.05), wh=(0.0, 0.5, -0.25), oh=(0.2, 0.6, 0.25)),
    'j_attack': P(F0, wh=(0.65, 0.95, 0), oh=(0.62, 1.0, 0.12), lean=22, fl=(-0.12, 0.45), fr=(0.22, 0.5)),
    'uppercut_w': P(F0, hy=-0.35, lean=18, wh=(0.3, 0.8, -0.1)),
    'uppercut_s': P(F0, hy=0, lean=-15, wh=(0.32, 2.0, -0.05), fl=(-0.1, 0.4), fr=(0.15, 0.3)),
    'breath_w': P(F0, head=(-20, 0), lean=-15, oh=(0.2, 1.2, 0.25), wh=(0.2, 1.2, -0.25)),
    'breath_s': P(F0, head=(10, 0), lean=20, oh=(0.48, 1.45, 0.12), wh=(0.48, 1.45, -0.12), hy=-0.1, fr=(0.38, 0.05)),
    'palm_w': P(F0, wh=(-0.05, 1.3, -0.2), twist=-40),
    'palm_s': P(F0, wh=(0.85, 1.35, -0.02), oh=(0.2, 1.2, 0.25), twist=30, lean=18, fr=(0.45, 0.05)),
    'super_w': P(F0, hy=-0.3, lean=15, twist=-45, wh=(-0.1, 1.1, -0.3), oh=(0.35, 1.45, 0.2), fl=(-0.45, 0.05), fr=(0.35, 0.05)),
    'super_s': P(F0, hy=-0.25, lean=25, twist=30, wh=(0.95, 1.3, 0.0), oh=(0.1, 1.2, 0.3), hx=0.2, fr=(0.7, 0.05), fl=(-0.5, 0.05)),
})

LIBS = {'sword': A, 'pole': {**A, **POLE}, 'club': {**A, **CLUB}, 'blade1': BLADE1, 'bow': A, 'fist': FIST}

# in-between keys for the smoother loops (idle3/idle4 breathe between idle and idle2, walk5..walk8 sit between the
# four walk keys); each is a blend of the library's own keys, so every weapon class keeps its stance.
INBETWEEN = {'idle3': ('idle', 'idle2', 0.5, dict(head=(2, 12))),
             'idle4': ('idle2', 'idle', 1.35, dict(head=(-2, 12))),     # a touch past idle: the top of the breath
             'walk5': ('walk1', 'walk2', 0.5, {}), 'walk6': ('walk2', 'walk3', 0.5, {}),
             'walk7': ('walk3', 'walk4', 0.5, {}), 'walk8': ('walk4', 'walk1', 0.5, {})}


def blend(a, b, t):
    out = {}
    for k, v in a.items():
        w = b.get(k, v)
        if isinstance(v, tuple):
            out[k] = tuple(x + (y - x) * t for x, y in zip(v, w))
        elif isinstance(v, (int, float)):
            out[k] = v + (w - v) * t
        else:
            out[k] = v
    return out


for _lib in {id(v): v for v in LIBS.values()}.values():
    for _n, (_a, _b, _t, _kw) in INBETWEEN.items():
        _p = blend(_lib.get(_a) or A[_a], _lib.get(_b) or A[_b], _t)
        if _n.startswith('walk'):          # the foot heights / hips are the only things that change in a walk
            _p = P(_lib.get(_a) or A[_a], fl=_p['fl'], fr=_p['fr'], hy=_p['hy'])
        _p.update(_kw)
        _lib[_n] = _p


def pose_for(weapon, name):
    lib = LIBS[CLASS[weapon]]
    return lib.get(name) or A[name]


# ------------------------------------------------------------------ kinematics
def Rx(a):
    c, s = math.cos(a), math.sin(a); return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])


def Ry(a):
    c, s = math.cos(a), math.sin(a); return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def Rz(a):
    c, s = math.cos(a), math.sin(a); return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])


def ik(root, target, l1, l2, pole):
    d = target - root
    dist = float(np.linalg.norm(d))
    dist = min(max(dist, abs(l1 - l2) + 1e-3), (l1 + l2) * 0.9995)
    d = d / (np.linalg.norm(d) + 1e-9)
    n = np.cross(d, pole - root)
    n = n / (np.linalg.norm(n) + 1e-9)
    a = math.acos(max(-1, min(1, (l1 * l1 + dist * dist - l2 * l2) / (2 * l1 * dist))))
    # rotate d about n by a (Rodrigues)
    u = d * math.cos(a) + np.cross(n, d) * math.sin(a) + n * np.dot(n, d) * (1 - math.cos(a))
    mid = root + u * l1
    end = root + d * dist
    return mid, end


def solve(p, weapon, build=1.0):
    r = math.radians
    W = WEAPONS[weapon]
    bow = weapon == 'yumi'
    Rh = Rz(-r(p['hp']))
    H = np.array([p['hx'], 0.95 + p['hy'], 0.0])
    C = H + Rh @ np.array([0, 0.3, 0])
    Rc = Rh @ (Ry(r(p['twist'])) @ Rx(r(p['tilt'])) @ Rz(-r(p['lean'])))
    N = C + Rc @ np.array([0, 0.27, 0])
    Rhd = Rc @ (Ry(r(p['head'][1])) @ Rz(-r(p['head'][0])))
    HC = N + Rc @ np.array([0, 0.1, 0]) + Rhd @ np.array([0, 0.1, 0])
    pts = {
        'neck': N + Rc @ np.array([0, 0.03, 0]),
        'nose': HC + Rhd @ np.array([0.115, -0.01, 0]),
        'reye': HC + Rhd @ np.array([0.1, 0.02, -0.042]), 'leye': HC + Rhd @ np.array([0.1, 0.02, 0.042]),
        'rear': HC + Rhd @ np.array([-0.01, 0.0, -0.11]), 'lear': HC + Rhd @ np.array([-0.01, 0.0, 0.11]),
    }
    wh, oh = np.array(p['wh'], float), np.array(p['oh'], float)
    if bow:
        wh[2], oh[2] = -wh[2], -oh[2]
    d = Ry(r(p['wy'] if not bow else -p['wy'])) @ Rx(r(p['wb'])) @ Rz(-r(p['wa'])) @ np.array([0, 1.0, 0])
    if W[3] and p['gripW'] > 0 and weapon != 'fists':
        oh = oh + (wh - d * W[2] - oh) * p['gripW']
    hands = {'r': oh if bow else wh, 'l': wh if bow else oh}
    for side, z in (('r', -0.19), ('l', 0.19)):
        sh = C + Rc @ np.array([0, 0.17, z * build])
        pole = hands[side] + np.array([-0.6, -0.5, (1 if side == 'l' else -1) * 0.7])
        el, wr = ik(sh, hands[side], 0.29, 0.29, pole)
        pts[side + 'sho'], pts[side + 'elb'], pts[side + 'wri'] = sh, el, wr
    for side, z in (('r', -0.1), ('l', 0.1)):
        hip = H + Rh @ np.array([0, -0.05, z * build])
        f = p['fr'] if side == 'r' else p['fl']
        foot = np.array([f[0], f[1], z * build])
        pole = np.array([f[0] + 1.2, 0.55 + p['hy'], z])
        kn, an = ik(hip, foot, 0.45, 0.45, pole)
        pts[side + 'hip'], pts[side + 'kne'], pts[side + 'ank'] = hip, kn, an
    seg = None
    if weapon != 'fists':
        base = wh
        seg = (base - d * W[1], base + d * W[0])
    # whole-body fall (rotation about the root, z axis) and lift
    if p['fall'] or p['py'] or p['px']:
        R = Rz(r(p['fall']))
        lift = np.array([p['px'], p['py'], 0])
        pts = {k: R @ v + lift for k, v in pts.items()}
        if seg:
            seg = (R @ seg[0] + lift, R @ seg[1] + lift)
    return pts, seg


def project(v, scale=1.0):
    x, y, z = v
    X = x * math.cos(YAW) + z * math.sin(YAW)
    return (FRAME_ROOT[0] + X * PPM * scale, FRAME_ROOT[1] - y * PPM * scale)


# ------------------------------------------------------------------ OpenPose drawing (COCO-18, controlnet_aux colours)
ORDER = ['nose', 'neck', 'rsho', 'relb', 'rwri', 'lsho', 'lelb', 'lwri', 'rhip', 'rkne', 'rank', 'lhip', 'lkne', 'lank',
         'reye', 'leye', 'rear', 'lear']
LIMBS = [[2, 3], [2, 6], [3, 4], [4, 5], [6, 7], [7, 8], [2, 9], [9, 10], [10, 11], [2, 12], [12, 13], [13, 14],
         [2, 1], [1, 15], [15, 17], [1, 16], [16, 18]]
COLORS = [[255, 0, 0], [255, 85, 0], [255, 170, 0], [255, 255, 0], [170, 255, 0], [85, 255, 0], [0, 255, 0],
          [0, 255, 85], [0, 255, 170], [0, 255, 255], [0, 170, 255], [0, 85, 255], [0, 0, 255], [85, 0, 255],
          [170, 0, 255], [255, 0, 255], [255, 0, 170], [255, 0, 85]]


def draw_openpose(pts, scale=1.0, hide=('rear',)):
    im = Image.new('RGB', (SIZE, SIZE), (0, 0, 0))
    dr = ImageDraw.Draw(im)
    xy = [project(pts[k], scale) for k in ORDER]
    sw = 7
    for i, (a, b) in enumerate(LIMBS):
        if ORDER[a - 1] in hide or ORDER[b - 1] in hide:
            continue
        (x1, y1), (x2, y2) = xy[a - 1], xy[b - 1]
        L = math.hypot(x2 - x1, y2 - y1)
        ang = math.atan2(y2 - y1, x2 - x1)
        mx, my = (x1 + x2) / 2, (y1 + y2) / 2
        poly = []
        for t in range(0, 360, 15):
            ex, ey = (L / 2) * math.cos(math.radians(t)), sw * math.sin(math.radians(t))
            poly.append((mx + ex * math.cos(ang) - ey * math.sin(ang), my + ex * math.sin(ang) + ey * math.cos(ang)))
        dr.polygon(poly, fill=tuple(int(c * 0.6) for c in COLORS[i]))
    for i, (x, y) in enumerate(xy):
        if ORDER[i] in hide:
            continue
        dr.ellipse([x - 6, y - 6, x + 6, y + 6], fill=tuple(COLORS[i]))
    return im


def draw_weapon(seg, weapon, scale=1.0):
    im = Image.new('RGB', (SIZE, SIZE), (0, 0, 0))
    if not seg:
        return im
    dr = ImageDraw.Draw(im)
    a, b = project(seg[0], scale), project(seg[1], scale)
    if weapon == 'tetsubo':      # a club reads as a thin stick unless the guide shows its bulk: tapered, studded outline
        ax, ay = a; bx, by = b
        L = math.hypot(bx - ax, by - ay) or 1.0
        ux, uy = (bx - ax) / L, (by - ay) / L
        nx, ny = -uy, ux
        def at(t, half):
            cx, cy = ax + ux * L * t, ay + uy * L * t
            return (cx + nx * half, cy + ny * half), (cx - nx * half, cy - ny * half)
        prof = [(0.0, 7), (0.22, 8), (0.3, 14), (0.95, 26), (1.0, 18)]
        left = [at(t, h * scale)[0] for t, h in prof]
        right = [at(t, h * scale)[1] for t, h in reversed(prof)]
        dr.polygon(left + right, outline=(255, 255, 255), width=max(3, int(5 * scale)))
        for i in range(5):
            t = 0.4 + i * 0.12
            for sgn in (-1, 1):
                h = (14 + (26 - 14) * (t - 0.3) / 0.65) * scale * 0.55
                (x0, y0), _ = at(t, sgn * h)
                dr.ellipse([x0 - 4, y0 - 4, x0 + 4, y0 + 4], fill=(255, 255, 255))
        return im
    w = {'tetsubo': 16, 'bo': 8, 'yari': 7, 'yumi': 7}.get(weapon, 9)
    dr.line([a, b], fill=(255, 255, 255), width=w)
    return im


if __name__ == '__main__':
    import sys
    from pathlib import Path
    out = Path(__file__).resolve().parent / '_cache' / 'rigtest'
    out.mkdir(parents=True, exist_ok=True)
    wp = sys.argv[1] if len(sys.argv) > 1 else 'katana'
    names = ['idle', 'walk1', 'crouch', 'jump', 'block', 'hit', 'down', 'victory', 'light', 'med_w', 'med_s', 'heavy_w',
             'heavy_s', 'kick', 'cr_heavy', 'j_attack', 'iai_w', 'iai_s', 'throw_s', 'rising_s', 'cast_s', 'super_s']
    tiles = []
    for n in names:
        pts, seg = solve(pose_for(wp, n), wp)
        a = np.asarray(draw_openpose(pts)).astype(int) + np.asarray(draw_weapon(seg, wp)).astype(int) // 2
        tiles.append(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).resize((256, 256)))
    sheet = Image.new('RGB', (256 * 6, 256 * 4))
    for i, t in enumerate(tiles):
        sheet.paste(t, ((i % 6) * 256, (i // 6) * 256))
        ImageDraw.Draw(sheet).text(((i % 6) * 256 + 4, (i // 6) * 256 + 4), names[i], fill=(255, 255, 255))
    sheet.save(out / f'{wp}.png')
    print(out / f'{wp}.png')
