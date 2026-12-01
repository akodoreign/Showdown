"""Soundtracks for Rokugan Showdown: original battle, title, and interlude themes, no melody reused (none of
them borrow the RPG's tunes either). Synthesized with the RPG's instrument library, imported read-only from
../../tools/gen_music.py (nothing there is modified or written to).

  python tools/gen_showdown_music.py [arena ...]      -> assets/music/<arena>.ogg (+ a stem report)
  python tools/gen_showdown_music.py --census [arena ...]   runs the RPG's music_census layer checker on these tracks

Every battle theme: a one-bar riff intro, A (lead 1), A' (lead 2 + harmony), B (lead 1 + lead guitar), a taiko breakdown,
A'' (both leads), and a riff outro that runs back into the intro (the whole track loops seamlessly).
"""
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
RPG_TOOLS = os.path.normpath(os.path.join(HERE, "..", "..", "tools"))
sys.path.insert(0, RPG_TOOLS)
import gen_music as g  # noqa: E402  (read-only use)
from gen_music import MINYO, YO, IN, RYO, HIRA  # noqa: E402

OUT = os.path.normpath(os.path.join(HERE, "..", "assets", "music"))

_real_raw = g.real
_DRUM_FILES = None


def _drum_files():
    global _DRUM_FILES
    if _DRUM_FILES is None:
        idx = g.real_index()
        _DRUM_FILES = set()
        for kind in ("taiko", "odaiko", "taiko_open", "tsuzumi", "kotsuzumi", "clap"):
            v = idx.get(kind, [])
            for x in (v if isinstance(v, list) else v.values()):
                _DRUM_FILES.add(x if isinstance(x, str) else x.get("file"))
    return _DRUM_FILES


def real_on_time(name):
    """A real recording trimmed so its attack sits exactly where the note is scheduled: drums start at their
    loudest strike (a few of the hits peak 0.4-0.8 s into the file), plucked notes where the note begins (one
    shamisen note had 0.46 s of lead-in). Otherwise those notes land late and drag against the kit."""
    key = "_ontime_" + name
    if key not in g._REAL:
        x = _real_raw(name)
        env = np.convolve(np.abs(x), np.ones(64) / 64, "same")
        drum = name in _drum_files()
        i = int(np.argmax(env >= env.max() * (0.85 if drum else 0.2)))
        i = max(0, i - int((0.003 if drum else 0.006) * g.SR))
        y = x[i:].copy()
        f = min(len(y), int(0.002 * g.SR))
        y[:f] *= np.linspace(0, 1, f)
        g._REAL[key] = y
    return g._REAL[key]


g.real = real_on_time      # gen_music's real-instrument players look this up at call time
REAL_INST = {}   # (the real shamisen / koto recordings were taken out at the user's request; the modelled ones play)
INST = lambda name: getattr(g, REAL_INST.get(name, name))  # resolved at call time so the census sees every note

SPECS = {
    "kaiu_wall": dict(
        title="Iron on the Wall", bpm=168, beats=4, lufs=-12.0, kit="drive", gtr="chug", bass="8ths", amb="wind",
        lead1=("biwa", 12), lead2=("horagai", 0, "blow"), arp=None, pad=None,
        riff=[(0, 0, 0), (0.5, 0, 0), (1, 0, 0), (1.5, 3, 0), (2, 5, 0), (2.5, 3, 0), (3, 7, 0), (3.5, 5, 0)],
        A="0:1 0:.5 2:.5 3:1 4:1 | 5:2 4:1 3:1 | 4:1 3:.5 2:.5 3:1 0:1 | 2:3 r:1 | 0:1 0:.5 2:.5 3:1 4:1 | 5:1 6:1 7:2 | "
          "6:1 5:.5 4:.5 3:1 2:1 | 0:4",
        B="7:2 6:1 5:1 | 4:1.5 5:.5 6:2 | 5:1 4:1 3:1 4:1 | 5:4 | 7:2 8:1 7:1 | 6:1.5 5:.5 4:2 | 3:1 4:1 5:1 3:1 | 2:4",
        BRK="0:4 | 3:4 | 2:4 | 0:4",
        progA=[50, 50, 53, 55, 50, 50, 48, 57], progB=[53, 55, 50, 57, 53, 55, 48, 50]),
    "kakita_garden": dict(
        title="Petals on the Blade", bpm=138, beats=4, lufs=-13.0, kit="light", gtr="open", bass="half", amb=None,
        lead1=("koto", 12), lead2=("shinobue", 12, "blow"), arp="koto", pad="strings",
        riff=[(0, 7, 0), (0.5, 5, 0), (1, 3, 0), (1.5, 5, 0), (2, 7, 0), (3, 10, 0), (3.5, 7, 0)],
        A="4:1.5 3:.5 2:1 3:1 | 4:2 5:2 | 6:1 5:.5 4:.5 3:1 2:1 | 3:4 | 4:1.5 3:.5 2:1 1:1 | 2:2 0:2 | 1:1 2:1 3:1 4:1 | 2:4",
        B="7:2 6:.5 5:.5 6:1 | 5:1.5 4:.5 3:2 | 4:1 5:1 6:1 7:1 | 8:4 | 7:1 6:1 5:1.5 4:.5 | 3:2 4:2 | 5:1 3:1 2:1 1:1 | 0:4",
        BRK="2:2 3:2 | 4:4 | 3:2 2:2 | 0:4",
        progA=[52, 52, 57, 59, 52, 54, 57, 59], progB=[57, 59, 52, 61, 57, 59, 54, 52]),
    "dragon_monastery": dict(
        title="The Thousand Steps", bpm=150, beats=4, lufs=-12.5, kit="half", gtr="half", bass="push", amb="wind",
        lead1=("shakuhachi", 12, "blow"), lead2=("biwa", 12), arp=None, pad="strings",
        riff=[(0, 0, 0), (1, 5, 0), (1.5, 7, 0), (2, 5, 0), (3, 3, 0), (3.5, 1, 0)],
        A="2:2 3:1 4:1 | 3:3 2:1 | 1:1 2:1 3:2 | 2:4 | 4:2 5:1 6:1 | 5:3 4:1 | 3:1 2:1 1:1 0:1 | 1:4",
        B="5:1 6:1 7:2 | 6:1 5:1 4:2 | 5:1.5 4:.5 3:1 2:1 | 3:4 | 7:1 8:1 7:1 6:1 | 5:2 4:2 | 3:1 4:1 2:2 | 0:4",
        BRK="0:2 1:2 | 2:4 | 1:2 0:2 | 0:4",
        progA=[45, 45, 50, 52, 45, 53, 52, 45], progB=[50, 53, 45, 52, 50, 53, 46, 45]),
    "lion_ford": dict(
        title="Banners at the Ford", bpm=160, beats=4, lufs=-12.0, lg=1.7, kit="gallop", gtr="gallop", bass="gallop", amb=None,
        lead1=("hichiriki", 12, "blow"), lead2=("biwa", 12), arp=None, pad="strings",
        riff=[(0, 0, 0), (0.5, 0, 0), (0.75, 0, 0), (1, 4, 0), (2, 7, 0), (2.5, 7, 0), (2.75, 7, 0), (3, 9, 0)],
        A="0:.5 0:.5 0:1 2:1 3:1 | 4:2 3:1 2:1 | 3:1 4:1 5:1 4:1 | 2:4 | 0:.5 0:.5 0:1 2:1 3:1 | 4:2 5:1 6:1 | "
          "5:1 4:1 3:1 2:1 | 0:4",
        B="5:3 4:1 | 3:2 2:2 | 3:1 4:1 5:1 6:1 | 7:4 | 6:3 5:1 | 4:2 3:2 | 4:1 3:1 2:1 1:1 | 2:4",
        BRK="0:4 | 4:4 | 2:4 | 0:4",
        progA=[55, 55, 50, 52, 55, 55, 57, 50], progB=[52, 50, 55, 57, 52, 50, 57, 55]),
    "phoenix_temple": dict(
        title="Five Elements Burning", bpm=176, beats=4, lufs=-11.5, kit="double", gtr="chug", bass="8ths", amb=None,
        lead1=("biwa", 12), lead2=("shinobue", 12, "blow"), arp=None, pad="choir",
        riff=[(0, 0, 0), (0.25, 0, 0), (0.5, 3, 0), (1, 0, 0), (1.5, 7, 0), (2, 8, 0), (2.5, 7, 0), (3, 3, 0), (3.5, 2, 0)],
        A="3:.5 4:.5 5:1 4:.5 3:.5 2:1 | 3:2 1:2 | 2:.5 3:.5 4:1 3:1 2:1 | 0:4 | 3:.5 4:.5 5:1 6:1 7:1 | 6:2 5:2 | "
          "4:1 3:1 4:.5 3:.5 2:1 | 3:4",
        B="7:1.5 8:.5 9:2 | 8:1 7:1 6:2 | 7:1 6:1 5:1 4:1 | 5:4 | 6:1.5 7:.5 8:2 | 7:1 6:1 5:2 | 4:1 5:1 3:1 2:1 | 0:4",
        BRK="5:4 | 4:4 | 3:4 | 0:4",
        progA=[48, 48, 56, 55, 48, 51, 56, 55], progB=[56, 55, 51, 50, 56, 55, 51, 48]),
    "scorpion_rooftops": dict(
        title="Masks Over Ryoko Owari", bpm=264, beats=7, lufs=-12.5, bg=0.65, lg=1.9, kit="taiko7", gtr="7/8", bass="7/8", amb=None,
        lead1=("shamisen", 12), lead2=("hichiriki", 12, "blow"), arp=None, pad=None,
        riff=[(0, 0, 0), (1, 3, 0), (2, 0, 0), (3, 5, 0), (4, 6, 0), (5, 5, 0), (6, 1, 0)],
        A="2:2 3:1 4:2 3:2 | 2:3 1:2 0:2 | 1:2 2:1 3:2 4:2 | 3:7 | 4:2 5:1 6:2 5:2 | 4:3 3:2 2:2 | 3:2 2:1 1:2 0:2 | 1:7",
        B="6:3 7:2 6:2 | 5:2 4:1 3:2 2:2 | 3:3 4:2 5:2 | 4:7 | 7:2 8:1 7:2 6:2 | 5:3 4:2 3:2 | 2:2 3:1 1:2 0:2 | 0:7",
        BRK="0:7 | 2:7 | 1:7 | 0:7",
        progA=[47, 47, 52, 48, 47, 55, 54, 47], progB=[52, 55, 47, 54, 52, 48, 54, 47]),
    "unicorn_steppe": dict(
        title="Hoofbeats from the West", bpm=132, beats=4, lufs=-12.5, bg=0.5, lg=1.3, kit="shuffle", gtr="shuffle", bass="shuffle", amb=None,
        lead1=("shamisen", 12), lead2=("shinobue", 12, "blow"), arp=None, pad="strings",
        riff=[(0, 0, 0), (2 / 3, 0, 0), (1, 3, 0), (2, 5, 0), (2 + 2 / 3, 3, 0), (3, 0, 0)],
        A="0:1 3:.5 4:.5 5:1 4:1 | 3:1 4:1 3:1 0:1 | 1:1 2:1 3:1.5 2:.5 | 0:4 | 5:1 6:.5 7:.5 6:1 5:1 | 4:1 3:1 4:2 | "
          "3:1 2:1 1:1 2:1 | 0:4",
        B="5:2 7:1 8:1 | 7:1.5 6:.5 5:2 | 6:1 5:1 4:1 3:1 | 4:4 | 5:2 4:1 3:1 | 2:1.5 3:.5 4:2 | 3:1 1:1 2:1 1:1 | 0:4",
        BRK="0:2 2:2 | 3:4 | 2:2 1:2 | 0:4",
        progA=[53, 53, 51, 48, 53, 56, 58, 48], progB=[56, 58, 53, 48, 56, 58, 51, 53]),
    "river_bridge": dict(
        title="The Wave-Woman's Crossing", bpm=126, beats=4, lufs=-13.0, kit="light", gtr="stab", bass="half", amb="insects",
        lead1=("koto", 12), lead2=("shakuhachi", 12, "blow"), arp="koto", pad=None,
        riff=[(0, 12, 0), (0.5, 9, 0), (1, 7, 0), (1.5, 9, 0), (2.5, 4, 0), (3, 7, 0)],
        A="4:.5 3:.5 2:1 4:1 2:1 | 1:1.5 0:.5 1:2 | 2:.5 3:.5 4:1 5:1 4:1 | 3:4 | 4:.5 3:.5 2:1 4:1 5:1 | 6:1.5 5:.5 4:2 | "
          "3:1 2:1 1:1 2:1 | 0:4",
        B="5:1 7:1 6:1 5:1 | 4:2 2:2 | 3:1 4:.5 5:.5 6:1 5:1 | 4:4 | 7:1 6:1 5:1 4:1 | 5:1.5 4:.5 3:2 | 2:1 3:1 1:1 1:1 | 0:4",
        BRK="2:4 | 1:4 | 3:4 | 0:4",
        progA=[50, 50, 55, 57, 50, 59, 55, 57], progB=[55, 57, 50, 59, 55, 57, 52, 50]),
    "squid_shrine": dict(
        title="Shanty of the White Squid", bpm=152, beats=4, lufs=-12.0, kit="drive", gtr="chug", bass="8ths", amb="waves",
        lead1=("biwa", 12), lead2=("shakuhachi", 12, "blow"), arp=None, pad=None,
        riff=[(0, 0, 0), (0.5, 3, 0), (1, 5, 0), (1.5, 3, 0), (2, 0, 0), (2.5, 10, 0), (3, 7, 0), (3.5, 5, 0)],
        A="0:1.5 2:.5 3:1 2:1 | 0:1 4:2 3:1 | 2:1 3:1 0:1.5 r:.5 | 1:4 | 0:1.5 2:.5 3:1 4:1 | 5:2 7:1 6:1 | "
          "5:1 4:1 3:1 2:1 | 0:4",
        B="7:1 8:1 7:.5 6:.5 5:1 | 4:3 r:1 | 5:1 6:1 7:1 8:1 | 7:4 | 8:1.5 7:.5 6:1 5:1 | 6:2 4:2 | 3:1 4:1 2:1 1:1 | 0:4",
        BRK="0:4 | 2:4 | 4:4 | 0:4",
        progA=[52, 52, 55, 50, 52, 57, 59, 52], progB=[55, 50, 52, 59, 55, 50, 57, 52]),
    "plains_of_thunder": dict(
        title="Where the Roads End", bpm=184, beats=4, lufs=-11.0, kit="blast", gtr="chug", bass="8ths", amb="thunder",
        lead1=("biwa", 12), lead2=("hichiriki", 12, "blow"), arp=None, pad="choir",
        riff=[(0, 0, 0), (0.25, 0, 0), (0.5, 1, 0), (1, 0, 0), (1.5, 5, 0), (2, 7, 0), (2.5, 8, 0), (3, 7, 0), (3.5, 1, 0)],
        A="0:1 1:1 0:.5 1:.5 2:1 | 3:2 2:2 | 1:1 2:1 3:1 4:1 | 3:4 | 0:1 1:1 0:.5 1:.5 2:1 | 4:2 5:2 | 6:1 5:1 4:1 3:1 | 2:4",
        B="5:2 6:2 | 7:1.5 6:.5 5:2 | 6:1 5:1 4:1 3:1 | 2:4 | 5:2 6:1 7:1 | 8:1.5 7:.5 6:2 | 5:1 4:1 3:1 1:1 | 0:4",
        BRK="0:4 | 1:4 | 3:4 | 0:4",
        progA=[50, 50, 58, 57, 50, 51, 55, 57], progB=[55, 58, 50, 57, 55, 58, 51, 50]),
}

# taiko doubling the kit (gen_music.kit_bar's kick / snare grid per style): part of the rhythm section
# (the kotsuzumi "kakko" pop was removed at the user's request, like the clappers)
KIT_TAIKO = {
    "drive": [(0, "odaiko", 1.0), (2, "odaiko", 0.85), (1, "shime", 0.7), (3, "shime", 0.7)],
    "half": [(0, "odaiko", 1.0), (2.5, "odaiko_rim", 0.7), (2, "shime", 0.8)],
    "light": [(0, "odaiko", 0.8), (1, "shime", 0.5), (3, "shime", 0.5)],
    "double": [(x, "odaiko", 0.75) for x in range(4)] + [(1, "shime", 0.7), (3, "shime", 0.7)],
    "gallop": [(0, "odaiko", 1.0), (2, "odaiko", 0.85), (1, "shime", 0.7), (3, "shime", 0.7)],
    "shuffle": [(0, "odaiko", 1.0), (2, "odaiko", 0.85), (1, "shime", 0.7), (3, "shime", 0.7)],
    "blast": [(x, "odaiko", 0.7) for x in range(4)] + [(x + 0.5, "shime", 0.55) for x in range(4)],
}

TAIKO7 = [(0, "odaiko", 1.0), (2, "shime", 0.6), (3, "shime", 0.5), (4, "odaiko_rim", 0.7), (5, "shime", 0.6)]


def lead(tr, mel, spec, bar0, sc, root, which, pan, gain, tag="lead"):
    inst = spec[which]
    if inst[0] in REAL_INST:           # the real plucked recordings sit quieter than the modelled winds
        gain *= 1.6 if inst[0] == "koto" else 2.4
    else:
        gain *= spec.get("lg", 1.0)    # (lg was tuned for the modelled leads)
    name, octv = inst[0], inst[1]
    if len(inst) > 2 and inst[2] == "blow":
        g.blow(tr, mel, name, bar0, sc, root + octv, pan=pan, gain=gain, tag=tag)
    else:
        g.play(tr, mel, INST(name), bar0, sc, root + octv, pan=pan, gain=gain, vel=1.0, tag=tag)


# Taiko patterns per feel. The rock kit drives each track; the o-daiko / rim / kotsuzumi hits of the matching
# pattern ride on top (real recordings), and the full pattern plays the breakdowns.
TAIKO = {
    "drive": [(0, "odaiko", 1.0), (0.5, "shime", .45), (1, "shime", .7), (2, "odaiko", .85),
              (2.5, "shime", .45), (3, "shime", .7), (3.5, "odaiko_rim", .6)],
    "double": [(0, "odaiko", 1.0), (1, "odaiko", .7), (2, "odaiko", .9), (3, "odaiko", .7)]
              + [(x / 4, "shime", .38 + .2 * (x % 2 == 0)) for x in range(16)],
    "blast": [(0, "odaiko", 1.0), (0.5, "odaiko", .6), (1, "odaiko", .8), (1.5, "odaiko", .6), (2, "odaiko", .9),
              (2.5, "odaiko", .6), (3, "odaiko", .8), (3.5, "odaiko_rim", .7)]
             + [(x / 4, "shime", .35) for x in range(16)],
    "half": [(0, "odaiko", 1.0), (2, "shime", .8), (3.5, "shime", .5)],
    "light": [(0, "odaiko", .7), (1, "shime", .55), (3, "shime", .55)],
    "gallop": [(b + o, "shime", .65 if o == 0 else .45) for b in range(4) for o in (0, 0.5, 0.75)]
              + [(0, "odaiko", 1.0), (2, "odaiko", .8)],
    "shuffle": [(b + o, "shime", .6 if o == 0 else .4) for b in range(4) for o in (0, 2 / 3)]
               + [(0, "odaiko", .9), (2, "odaiko", .7)],
}
BASS = {"8ths": [(x * 0.5, 0 if x % 4 != 3 else 12) for x in range(8)], "half": [(0, 0), (2, 0)],
        "push": [(0, 0), (1.5, 0), (2, 0), (3.5, 7)], "gallop": [(b + o, 0) for b in range(4) for o in (0, 0.5, 0.75)],
        "shuffle": [(b + o, 0 if o == 0 else 12) for b in range(4) for o in (0, 2 / 3)],
        "7/8": [(0, 0), (2, 0), (4, 7), (5, 0)], "whole": [(0, 0)]}


def drums(tr, b, spec, fill=None, crash=False, quiet=False):
    """Hot arcade rock: the drum kit drives, real taiko (o-daiko, shime, kotsuzumi) hits on top."""
    k = spec["kit"]
    beats = spec["beats"]
    if quiet:                                   # intro: the first o-daiko
        if b > 0:                               # (the clapper "pop pop POP" was removed at the user's request)
            g.real_taiko_bar(tr, b, [(0, "odaiko", 1.0), (beats / 2, "odaiko", 0.6)], 0.9)
        return
    if k == "taiko7":
        g.real_taiko_bar(tr, b, TAIKO7, 0.75)
        for beat in (0, 2, 4):
            tr.add(g.kit("kick", tr.rng), tr.at(b, beat), 0.0, 0.8, 0.05, 0.003, "drums")
        for beat in range(7):
            tr.add(g.kit("hat", tr.rng), tr.at(b, beat), 0.3, 0.5, 0.05, 0.003, "drums")
        tr.add(g.kit("snare", tr.rng), tr.at(b, 3), -0.05, 0.9, 0.05, 0.003, "drums")
        return
    g.kit_bar(tr, b, k, 0.8, fill=fill, crash=crash)
    fz = beats - 2 if fill in ("taiko", "snare") else (0 if fill == "roll" else beats)
    lay = [p for p in KIT_TAIKO.get(k, KIT_TAIKO["drive"]) if p[0] < fz]
    g.real_taiko_bar(tr, b, lay, 0.6, pan_spread=0.15)


def held_tones(tr, sc, c, pad):
    """What the band holds over chord root c: the guitar's root + power-chord interval, the pad's (keyed) stack."""
    h = [c, c + g.fifth(tr, c)]
    if pad:
        h += [g.snap(tr, m) for m in g.stack(sc, c + 12, 0, (0, 2, 3))]
    return h


def reharm(tr, sc, root, plan, mels, beats, pad):
    """Fix the half-step rubs the layer census finds: for each bar, the chord root (the planned one or a scale
    neighbour) whose held tones rub least against that bar's melody notes. The planned root wins ties."""
    if not mels:
        return plan
    pcs = {(root + x) % 12 for x in sc}
    out = []
    for k, r in enumerate(plan):
        notes = {}
        for mel in mels:
            for t, ln, d, acc, _ in mel:
                lo, hi = max(t, k * beats), min(t + ln, (k + 1) * beats)
                if hi > lo:
                    pc = (g.deg(sc, root, d) + acc) % 12
                    notes[pc] = notes.get(pc, 0) + hi - lo

        def cost(c):
            held = held_tones(tr, sc, c, pad)
            return sum(v for pc, v in notes.items() if any((pc - h) % 12 in (1, 11) for h in held))
        cands = [r + d for d in sorted(range(-5, 6), key=abs) if (r + d) % 12 in pcs]
        out.append(min(cands, key=lambda c: (cost(c) - (0.25 if c == r else 0), abs(c - r))))
    return out


def riff_steps(shape, beats):
    """Each riff note's length in beats: up to the next note (the last one to the bar line), capped at a beat."""
    ts = [x[0] for x in shape] + [beats]
    return [min(1.0, max(0.25, ts[i + 1] - ts[i])) for i in range(len(shape))]


def tight_riff(tr, b, r, shape, inst, pan, gain, octave=12, tag="riff", down=0):
    for (beat, semi, bnd), ln in zip(shape, riff_steps(shape, tr.beats)):
        m = g.key_step(tr, r + octave, semi)
        tr.add(inst(m - down, ln * tr.spb, tr.rng, vel=1.0), tr.at(b, beat), pan,
               gain * float(np.exp(tr.rng.normal(0, 0.06))), None, 0.004, tag)


def bar_notes(mels, sc, root, k, beats):
    """The melody notes sounding in bar k: [(beat0, beat1, pitch class)] relative to the bar."""
    out = []
    for mel in mels:
        for t, ln, d, acc, _ in mel:
            lo, hi = max(t, k * beats), min(t + ln, (k + 1) * beats)
            if hi > lo:
                out.append((lo - k * beats, hi - k * beats, (g.deg(sc, root, d) + acc) % 12))
    return out


def ostinato(tr, b, r, shape, avoid, inst, pan, gain, octave=12, tag="ostinato", mel=()):
    """The riff over chord root r, voice-led: a note a half step from any held chord tone (the guitar's root and
    fifth, the pad's notes) moves to the nearest scale note that does not rub (the In / Hira scales are full of
    half steps; against a distorted guitar they read as off-key)."""
    avoid = {a % 12 for a in avoid}
    for (beat, semi, bnd), ln in zip(shape, riff_steps(shape, tr.beats)):
        here = avoid | {pc for b0, b1, pc in mel if b0 < beat + 0.5 and b1 > beat}
        rub = lambda m: any((m - a) % 12 in (1, 11) for a in here)
        m = g.key_step(tr, r + octave, semi)
        if rub(m):
            for d in (1, -1, 2, -2):
                alt = g.key_step(tr, r + octave, semi + d)
                if not rub(alt):
                    m = alt; break
            else:
                m = r + octave
        tr.add(inst(m, ln * tr.spb, tr.rng, vel=1.0), tr.at(b, beat), pan, gain * float(np.exp(tr.rng.normal(0, 0.06))),
               None, 0.004, tag)


def koto_bass(tr, b, r, style, gain):
    for beat, semi in BASS.get(style, BASS["8ths"]):
        tr.add(g.bass_koto(g.key_step(tr, r, semi) if semi % 12 else r + semi, 0.6, tr.rng, vel=1.0), tr.at(b, beat), 0.0,
               gain * float(np.exp(tr.rng.normal(0, 0.05))), 0.05, 0.004, "bass")


def build(spec, rng, sc, root):
    beats = spec["beats"]
    sections = [("INTRO", 4), ("A", 8), ("A2", 8), ("B", 8), ("BRK", 4), ("A3", 8), ("OUT", 4)]
    bars = sum(n for _, n in sections)
    tr = g.Track(bars, spec["bpm"], beats=beats, rng=rng, send=0.12)
    tr.sc, tr.root = sc, root
    MA = g.M(spec["A"], 8, beats)
    MB = g.M(spec["B"], 8, beats)
    MK = g.M(spec["BRK"], 4, beats)
    riff_inst = INST("shamisen") if spec["lead1"][0] == "shamisen" else INST("biwa")
    gstyle, bstyle = spec["gtr"], spec["bass"]
    bar0 = 0
    for sec, n in sections:
        prog = spec["progB"] if sec == "B" else spec["progA"]
        mels = {"A": [MA], "A2": [MA, g.shift(MA, -2)], "B": [MB, g.shift(MB, -2)], "A3": [MA]}.get(sec, [])
        roots = reharm(tr, sc, root, [prog[k % 8] for k in range(n)], mels, beats, spec["pad"])
        for k in range(n):
            b = bar0 + k
            r = roots[k]
            nxt = roots[(k + 1) % n]
            last = k == n - 1
            if sec == "BRK":
                g.real_taiko_bar(tr, b, [(0, "odaiko", 1.0), (1, "shime", 0.6), (1.5, "shime", 0.5), (2, "odaiko", 0.8),
                                         (min(beats - 1, 3), "shime", 0.7)] if beats == 4 else TAIKO7, 0.85)
                g.bass_bar(tr, b, prog[0] - 12, "whole" if beats != 4 else "push", 0.7)
                if k >= n - 2:                       # the guitars come back in under the end of the break
                    g.gtr_bar(tr, b, prog[0], "chug" if beats == 4 else gstyle, 0.3, drive=2.4)
                if last and beats == 4:
                    g.kit_bar(tr, b, "light", 0.5, fill="roll")
                continue
            quiet = sec == "INTRO" and k < 2
            # (the synthesized taiko fill -- the "pipes" run every fourth bar -- was removed at the user's request)
            drums(tr, b, spec, fill=None if not last else "snare", crash=(k % 4 == 0 and not quiet),
                  quiet=quiet)
            if not quiet:
                g.bass_bar(tr, b, r - 12, bstyle, 0.5 * spec.get("bg", 1.0), nxt=nxt - 12)
                rubs = sum(b1 - b0 for b0, b1, pc in bar_notes(mels, sc, root, k, beats)
                           if any((pc - h) % 12 in (1, 11) for h in held_tones(tr, sc, r, False)))
                if rubs >= 1.0 and beats == 4 and gstyle not in ("stab", "7/8"):
                    g.gtr_bar(tr, b, r, "gallop", 0.46, drive=2.4)
                elif gstyle == "stab":
                    g.gtr_bar(tr, b, r, "stab", 0.42, drive=2.0, beats=(1.5, 3.5))
                else:
                    g.gtr_bar(tr, b, r, gstyle, 0.46 if sec != "B" else 0.54, drive=2.4)
                # (the real-shamisen ostinato under the melody was removed at the user's request: "pop pop pop")
            if sec in ("INTRO", "OUT") and not quiet:
                tight_riff(tr, b, r, spec["riff"], riff_inst, -0.15, 0.95)
                tight_riff(tr, b, r, spec["riff"], g.guitar, -0.3, 0.35, tag="gtrriff", down=12)
            if spec["arp"] and sec in ("A", "A2", "A3"):
                g.arp(tr, b, g.stack(sc, r, 0, (0, 2, 3, 5)), [0, 1, 2, 3, 2, 1, 0, None][:beats * 2], inst=INST(spec["arp"]), gain=0.26)
        # leads
        if sec == "A":
            lead(tr, MA, spec, bar0, sc, root, "lead1", -0.15, 1.05)
        elif sec == "A2":
            lead(tr, MA, spec, bar0, sc, root, "lead2", 0.25, 0.9)
            lead(tr, g.shift(MA, -2), spec, bar0, sc, root, "lead1", -0.3, 0.42, tag="lead2")
        elif sec == "B":
            lead(tr, MB, spec, bar0, sc, root, "lead1", -0.1, 1.05)
            g.play(tr, g.shift(MB, -2), INST("lead"), bar0, sc, root, pan=0.3, gain=0.5, tag="lead2")      # lead guitar
        elif sec == "BRK":
            lead(tr, MK, spec, bar0, sc, root - 12 if spec["lead2"][0] != "horagai" else root, "lead2", 0.1, 0.8)
        elif sec == "A3":
            lead(tr, MA, spec, bar0, sc, root, "lead1", -0.2, 1.0)
            lead(tr, MA, spec, bar0, sc, root, "lead2", 0.3, 0.55, tag="lead2")
            g.play(tr, MA, INST("lead"), bar0, sc, root, pan=-0.35, gain=0.42, tag="gtrlead")              # guitar doubles
        if spec["pad"] and sec in ("A2", "B", "BRK", "A3"):
            for k in range(0, n, 2):
                r = roots[k]
                gt = held_tones(tr, sc, r, False) + held_tones(tr, sc, roots[min(n - 1, k + 1)], False)
                ms = [m for m in (g.snap(tr, x) for x in g.stack(sc, r + 12, 0, (0, 2, 3)))
                      if not any((m - h) % 12 in (1, 11) for h in gt)]
                mp = {pc for kk in (k, min(n - 1, k + 1)) for b0, b1, pc in bar_notes(mels, sc, root, kk, beats) if b1 - b0 >= 0.5}
                ms = [m for m in ms if not any((m - pc) % 12 in (1, 11) for pc in mp)]
                ms = [m for i, m in enumerate(ms) if not any((m - o) % 12 in (1, 11) for o in ms[:i])] or [r + 12]
                if spec["pad"] == "sho":
                    tr.add(g.sho(ms, 2 * beats * tr.spb + 0.5, tr.rng), tr.at(bar0 + k), 0.0, 0.35, 0.4, 0.0, "pad")
                else:
                    g.chord_pad(tr, bar0 + k, ms, bars=2, kind=spec["pad"], gain=0.45 if spec["pad"] == "choir" else 0.35)
        bar0 += n
    amb = spec["amb"]
    if amb == "waves":
        wl, wr = g.waves(tr.n, rng, 0.2)
        tr.ambience(wl, wr, 1.0)
    elif amb == "wind":
        tr.ambience(g.windnoise(tr.n, rng, 300, 1500), g.windnoise(tr.n, rng, 300, 1500), 0.03)
    elif amb == "insects":
        tr.ambience(g.insects(tr.n, rng), g.insects(tr.n, rng), 0.6)
    elif amb == "thunder":
        for b in (4, 20, 36):
            tr.add(g.thunder(rng), tr.at(b), 0.0, 0.5, 0.2, 0.0, "amb")
    g.reverb(tr, rt60=1.5, wet=0.95)
    return tr


# One function per arena, each naming its own scale and key (the census reads that line).
def t_kaiu_wall(rng):
    sc, root = MINYO, 62
    return build(SPECS["kaiu_wall"], rng, sc, root)


def t_kakita_garden(rng):
    sc, root = YO, 64
    return build(SPECS["kakita_garden"], rng, sc, root)


def t_dragon_monastery(rng):
    sc, root = IN, 57
    return build(SPECS["dragon_monastery"], rng, sc, root)


def t_lion_ford(rng):
    sc, root = RYO, 67
    return build(SPECS["lion_ford"], rng, sc, root)


def t_phoenix_temple(rng):
    sc, root = HIRA, 60
    return build(SPECS["phoenix_temple"], rng, sc, root)


def t_scorpion_rooftops(rng):
    sc, root = IN, 59
    return build(SPECS["scorpion_rooftops"], rng, sc, root)


def t_unicorn_steppe(rng):
    sc, root = MINYO, 65
    return build(SPECS["unicorn_steppe"], rng, sc, root)


def t_river_bridge(rng):
    sc, root = YO, 62
    return build(SPECS["river_bridge"], rng, sc, root)


def t_squid_shrine(rng):
    sc, root = MINYO, 64
    return build(SPECS["squid_shrine"], rng, sc, root)


def t_plains_of_thunder(rng):
    sc, root = IN, 62
    return build(SPECS["plains_of_thunder"], rng, sc, root)


def t_sakura_interlude(rng):
    """Under Falling Petals. A quiet D yo duet in three, built around one shared melody."""
    sc, root = YO, 62
    tr = g.Track(24, 75, beats=3, rng=rng, send=0.18)
    tr.sc, tr.root = sc, root

    def soft_koto(midi, duration, r, **params):
        note = g.lowpass(g.koto(midi, duration, r, **params), 1950)
        attack = round(0.010 * g.SR)
        note[:attack] *= np.linspace(0, 1, attack)
        return note

    phrases = (
        ("0:1 1:.5 2:1.5 | 3:1.5 2:.75 r:.75", "r:.5 2:1 1:.5 0:1 | 1:1 0:1.25 r:.75"),
        ("0:1.5 2:1 3:.5 | 4:1.5 3:.5 r:1", "r:.5 3:1 4:1.5 | 3:1.25 2:1 r:.75"),
        ("2:1 3:.75 4:1.25 | 5:1.5 4:.75 r:.75", "r:.5 4:1.5 3:1 | 2:1.25 1:1 r:.75"),
        ("0:1 1:.5 2:1.5 | 3:1.5 2:.75 r:.75", "r:.5 2:1 1:.5 0:1 | 1:1 0:1.25 r:.75"),
        ("2:1.25 4:1.75 | 3:1.5 2:.5 r:1", "r:.5 3:1 2:1.5 | 1:1.25 0:1 r:.75"),
        ("0:1 1:1 2:1 | 1:1.5 0:.75 r:.75", "r:.5 2:1 1:.5 0:1 | -1:.75 0:1.25 r:1"),
    )
    for i, (call, answer) in enumerate(phrases):
        bar = i * 4
        g.play(tr, g.M(call, 2, beats=3), soft_koto, bar, sc, root, pan=-0.12,
               gain=0.79, vel=0.67, ring=0.19, legato=0.8, decay=1.32, tag="koto")
        g.blow(tr, g.M(answer, 2, beats=3), "shakuhachi", bar + 2, sc, root, pan=0.10,
               gain=0.35, send=0.25, vel=0.69, tag="shakuhachi")
    # One quiet, low D joins the closing D in octave unison.
    tr.add(g.bass_koto(root - 12, 1.35, rng), tr.at(23, 0.75), 0, 0.15, 0.15, tag="jushichigen")
    g.reverb(tr, rt60=1.85, wet=0.72, bright=2700)
    return tr


def t_banners_at_dawn(rng):
    """Title theme. A measured fortress procession for flute, lute and ceremonial drum."""
    sc, root = MINYO, 57
    tr = g.Track(20, 76, rng=rng, send=0.22)
    tr.sc, tr.root = sc, root
    def soft_biwa(midi, duration, r, **params):
        return g.lowpass(g.biwa(midi, duration, r, **params), 1450)

    opening = "r:1 0:1.5 1:.5 2:1 | 3:1.5 2:1 0:1 r:.5"
    phrases = (
        (opening, "0:1.5 -2:.75 -1:.75 r:1 | 0:2 r:2"),
        ("r:.75 2:1.25 3:2 | 4:1.5 3:.75 2:.75 r:1", "2:1.5 1:.75 0:1.25 r:.5 | -2:2 r:2"),
        ("r:1 3:1 4:1 5:1 | 4:1 3:1.5 2:1 r:.5", "2:1.5 3:.5 2:1 0:1 | -1:1.25 -2:1.25 r:1.5"),
        (opening, "0:1.5 -2:.75 -1:.75 r:1 | 0:2 r:2"),
        ("r:1 -1:1 0:2 | 2:1 1:1 0:1 r:1", "-2:1.5 -1:.5 0:1.5 r:.5 | 0:2.25 r:1.75"),
    )
    for i, (call, answer) in enumerate(phrases):
        bar = i * 4
        g.blow(tr, g.M(call, 2), "shakuhachi", bar, sc, root, pan=-0.08,
               gain=0.44, send=0.3, vel=0.75, tag="shakuhachi")
        g.play(tr, g.M(answer, 2), soft_biwa, bar + 2, sc, root - 12, pan=0.12,
               gain=0.46, vel=0.71, ring=0.2, legato=0.86, decay=1.4, tag="biwa")
        g.real_taiko_bar(tr, bar, [(0.04, "odaiko", 1)], gain=0.62 if i == 0 else 0.46, pan_spread=0.08)
    g.reverb(tr, rt60=2.4, wet=0.82, bright=2850, lowcut=190)
    return tr


TRACKS = {k: ("SD%02d" % (i + 1), SPECS[k]["title"], globals()["t_" + k], "loop", SPECS[k]["lufs"]) for i, k in enumerate(SPECS)}
TRACKS["sakura_interlude"] = ("SD11", "Under Falling Petals", t_sakura_interlude, "loop", -20.0)
TRACKS["banners_at_dawn"] = ("SD12", "Banners at Dawn", t_banners_at_dawn, "loop", -18.0)


def render(keys):
    os.makedirs(OUT, exist_ok=True)
    ff = g.find_ffmpeg()
    for i, (key, (mid, title, fn, _, lufs)) in enumerate(TRACKS.items()):
        if keys and key not in keys:
            continue
        g._CACHE.clear()
        tr = fn(np.random.default_rng(5000 + i))
        x = g.master(tr, lufs)
        wav = os.path.join(OUT, "_%s.wav" % key)
        g.write_wav(x, wav)
        subprocess.run([ff, "-y", "-loglevel", "error", "-i", wav, "-c:a", "libvorbis", "-q:a", "5", os.path.join(OUT, key + ".ogg")], check=True)
        os.remove(wav)
        print("%-18s %-28s %5.1fs  %s" % (key, title, x.shape[1] / g.SR, g.stem_report(tr)), flush=True)


def census(keys):
    import music_census as mc        # the RPG's layer checker, imported read-only (it wraps gen_music's instruments)
    for i, (key, (mid, title, fn, _, lufs)) in enumerate(TRACKS.items()):
        if keys and key not in keys:
            continue
        mc.census(key, fn, np.random.default_rng(5000 + i))


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if "--census" in sys.argv:
        census(args)
    else:
        render(args)
