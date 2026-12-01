"""Cut and mix recorded material sounds for Showdown's combat cue bank."""
from functools import lru_cache
from math import gcd
from pathlib import Path

import numpy as np
from scipy.signal import butter, resample_poly, sosfilt
import soundfile as sf

SOURCE = Path(__file__).with_name("foley")
SR = 44100
# Peak locations in each recording. Keep a few milliseconds of the leading edge.
TAKES = {
    "blade": [.080, .590, 1.140, 1.595],
    "shaft": [.270, 1.945, 3.655, 5.100, 6.535, 8.005, 9.300, 10.805],
    "cloth": [.490, 3.395, 7.475, 14.560, 18.355, 29.285, 35.740],
    "steel": [.040, .775, 2.520, 4.365, 5.270, 8.825, 9.965, 12.940],
    "bladeTap": [.160],
    "bladeDrop": [.495, 2.815, 5.510, 7.625, 7.910, 8.245, 9.990],
    "armor": [.945, 8.870, 11.540, 12.715, 14.015, 17.170, 29.710, 30.420],
    "coin": [.090],
    "wood": [.075],
    "body": [2.475, 4.990, 13.065, 16.190, 25.740, 33.020, 36.150, 39.635],
    "slice": [.360, 1.255, 3.910, 4.665, 5.715, 7.055, 7.740],
    "draw": [.070],
    "bow": [.250],
    "arrow": [.075],
    "water": [.115, .540, .895],
    "ignition": [1.420],
    "crackle": [2.395, 3.850, 5.825, 7.585, 12.665, 15.215],
    "dust": [2.815, 3.990, 4.685, 6.200, 6.840],
    "wings": [1.575, 3.170, 4.570, 8.740, 9.045, 12.550, 14.155, 18.405],
}


@lru_cache(maxsize=None)
def load(name):
    frames, rate = sf.read(SOURCE / f"{name}.mp3", dtype="float32", always_2d=True)
    ratio = gcd(SR, rate)
    return resample_poly(frames.mean(axis=1), SR // ratio, rate // ratio)


def cut(name, rng, before, after, speed=1.0, low=50, high=12500):
    """Cut a take around its transient, then lightly filter, retime, and fade it."""
    peak = rng.choice(TAKES[name])
    raw = load(name)[max(0, round((peak - before) * SR)):round((peak + after) * SR)]
    rate = speed * rng.uniform(.965, 1.035)
    x = np.interp(np.arange(0, len(raw) - 1, rate), np.arange(len(raw)), raw)
    x = sosfilt(butter(2, [low, high], btype="bandpass", fs=SR, output="sos"), x)
    start = min(100, len(x) // 5)
    release = min(round(after * SR * .35), len(x) // 3)
    x[:start] *= np.linspace(0, 1, start)
    x[-release:] *= np.linspace(1, 0, release)
    return x / max(.00001, np.max(np.abs(x)))


def layer(*parts):
    count = max(len(x) + round(delay * SR) for x, _, delay in parts)
    output = np.zeros(count)
    for x, gain, delay in parts:
        start = round(delay * SR)
        output[start:start + len(x)] += x * gain
    return output


def blade(rng, heavy=False):
    rush = cut("blade", rng, .064, .114 if heavy else .065, .77 if heavy else 1.12, low=340)
    under = cut("shaft", rng, .057, .094, .80 if heavy else 1.10, high=3800)
    return layer((rush, 1.0, 0), (under, .57 if heavy else .22, .013))


def swing(rng, style):
    pitch, tail, low, high, cloth = {
        "spear": (1.22, .078, 340, 7000, .17),
        "staff": (.90, .100, 180, 4100, .20),
        "club": (.66, .127, 85, 2550, .25),
        "unarmed": (1.22, .057, 380, 4600, .69),
    }[style]
    air = cut("shaft", rng, .062, tail, pitch, low=low, high=high)
    sleeve = cut("cloth", rng, .026, .056, 1.12, low=400, high=7200)
    return layer((air, 1 - cloth / 2, 0), (sleeve, cloth, .016))


def body(rng, heavy=False):
    bag = cut("body", rng, .012, .17 if heavy else .096, .86 if heavy else 1.07, high=5700)
    sleeve = cut("cloth", rng, .009, .073, low=560, high=8300)
    return layer((bag, .95, 0), (sleeve, .20, .008))


def cut_hit(rng, heavy=False, thrust=False):
    bag = body(rng, heavy)
    tear = cut("slice", rng, .009, .077 if heavy else .048, .91 if heavy else 1.09, low=490, high=9000)
    scrape = cut("draw", rng, .023, .041, 1.18, low=1250, high=7200)
    return layer((bag, .82 if heavy else .65, .003), (tear, .63, 0), (scrape, .13 if thrust else .18, .004))


def wood_hit(rng, club=False, guard=False):
    knock = cut("wood", rng, .014, .21 if club else .12, .72 if club else 1.16, high=6500)
    second = cut("steel", rng, .008, .109, .73, low=440, high=4800) if club else body(rng)
    return layer((knock, 1, 0), (second, .28 if club else .22, .007 if guard else .011))


def steel(rng, long=False):
    blade = cut("bladeTap", rng, .012, .19 if long else .095, low=195, high=7200)
    jolt = cut("wood", rng, .011, .086, .96, low=255, high=5400)
    return layer((blade, .93, 0), (jolt, .30 if long else .42, .002))


def armor_hit(rng):
    hardware = cut("armor", rng, .014, .108, .99, low=200, high=6300)
    body = cut("body", rng, .010, .085, 1.08, low=100, high=2600)
    return layer((hardware, .92, .008), (body, .42, 0))


def draw(rng):
    scrape = cut("draw", rng, .058, .181, 1.05, low=255, high=9600)
    lip = cut("wood", rng, .009, .044, 1.31, low=280, high=6500)
    return layer((scrape, .92, .016), (lip, .33, 0))


def breakdown(rng):
    caught = cut("armor", rng, .019, .147, low=175, high=6050)
    loose = cut("armor", rng, .016, .15, .93, low=285, high=6310)
    return layer((wood_hit(rng, club=True), .78, 0), (caught, .73, .013), (loose, .45, .078))


def spinning_blade(rng):
    first = cut("blade", rng, .043, .046, 1.39, low=1050, high=8600)
    second = cut("blade", rng, .032, .050, 1.49, low=1320, high=9200)
    return layer((first, .82, 0), (second, .60, .047), (first, .33, .090))


def bow(rng):
    release = cut("bow", rng, .016, .23, low=105, high=11200)
    air = cut("blade", rng, .041, .075, 1.4, low=1700, high=8500)
    return layer((release, 1, 0), (air, .21, .024))


def flame(rng, dragon=False):
    rush = cut("ignition", rng, .13, .9 if dragon else .28, .89 if dragon else 1.08, low=113, high=5600)
    ember = cut("crackle", rng, .038, .66 if dragon else .19, low=835, high=7900)
    air = cut("shaft", rng, .06, .14, .73 if dragon else 1.05, low=204, high=3650)
    return layer((rush, 1.0, 0), (air, .29, .026), (ember, .37, .063))


def water(rng):
    splash = cut("water", rng, .041, .34, .91, low=145, high=6700)
    wake = cut("water", rng, .025, .24, 1.11, low=445, high=7800)
    return layer((splash, 1, 0), (wake, .36, .142))


def dust(rng, force=1.0):
    floor = cut("body", rng, .014, .16, .94, low=51, high=1900)
    skid = cut("dust", rng, .03, .19, high=5400)
    return layer((floor, force, 0), (skid, .39, .020))


def wings(rng):
    flap = cut("wings", rng, .048, .13, .91, low=175, high=5700)
    next_flap = cut("wings", rng, .039, .10, 1.03, low=225, high=6200)
    return layer((flap, .86, 0), (next_flap, .70, .119), (flap, .36, .239))


def void(rng):
    air = cut("shaft", rng, .075, .186, .77, low=143, high=2950)
    cloth = cut("cloth", rng, .033, .129, .97, low=284, high=3800)
    return layer((air, .89, 0), (cloth, .43, .072))


def coin_flip(rng):
    snap = cut("coin", rng, .012, .050, low=420, high=4250)
    sleeve = cut("cloth", rng, .021, .059, low=375, high=4700)
    return layer((snap, .85, .008), (sleeve, .40, 0))


COMBAT_FOLEY = {
    "whoosh": blade, "whooshHeavy": lambda rng: blade(rng, heavy=True),
    "bladeSwing": blade, "bladeHeavy": lambda rng: blade(rng, heavy=True),
    "spearSwing": lambda rng: swing(rng, "spear"), "staffSwing": lambda rng: swing(rng, "staff"),
    "clubSwing": lambda rng: swing(rng, "club"), "unarmedSwing": lambda rng: swing(rng, "unarmed"),
    "drawSteel": draw, "hit": cut_hit, "hitHeavy": lambda rng: cut_hit(rng, heavy=True),
    "spearHit": lambda rng: cut_hit(rng, thrust=True), "punch": body,
    "bodyHeavy": lambda rng: body(rng, heavy=True), "blockSoft": body,
    "woodHit": wood_hit, "woodGuard": lambda rng: wood_hit(rng, guard=True),
    "clubHit": lambda rng: wood_hit(rng, club=True), "armorHit": armor_hit, "block": steel,
    "clang": lambda rng: steel(rng, long=True), "break": breakdown,
    "counter": lambda rng: layer((draw(rng), .50, 0), (steel(rng), .9, .062)),
    "bowRelease": bow, "arrowHit": lambda rng: cut("arrow", rng, .012, .137, low=95),
    "shurikenThrow": spinning_blade, "throw": lambda rng: swing(rng, "spear"),
    "looseThrow": lambda rng: layer((swing(rng, "unarmed"), .74, 0),
                                    (cut("dust", rng, .015, .104, high=6400), .35, .042)),
    "waterRush": water, "fireball": flame, "dragonBreath": lambda rng: flame(rng, dragon=True),
    "impactDust": dust, "land": lambda rng: dust(rng, .71), "slam": dust, "pillar": dust,
    "wingRush": wings, "voidRush": void, "coinFlip": coin_flip,
    "weaponDrop": lambda rng: cut("bladeDrop", rng, .011, .19, .97, low=225, high=6550),
}
