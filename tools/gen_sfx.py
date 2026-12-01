"""Render sampled Foley and percussion for Rokugan Showdown.

  python tools/gen_sfx.py [name ...] -> assets/sfx/<name>_<take>.ogg
"""
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

from combat_foley import COMBAT_FOLEY, cut, layer

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "tools"))
import gen_music as g  # noqa: E402  (read-only instrument library)

SR = g.SR
OUT = HERE.parent / "assets" / "sfx"
TAKES = 4
SINGLE = {"fighterSelect", "fight", "ko", "taiko", "superFlash"}
LEVELS = {
    "select": .30, "fight": .53, "taiko": .68, "rage": .48, "ko": .78,
    "superFlash": .68, "pickup": .37, "songCast": .40, "step": .40,
    "hyoshigi": .43, "block": .66, "clang": .78, "armorHit": .65, "counter": .77,
    "weaponDrop": .59, "coinFlip": .50,
}


def taiko_tail(pitch, duration, decay=4.3):
    raw = g.real(g.real_index()["taiko_open"][0])
    hit = g.repitch(raw, pitch)[:round(duration * SR)].copy()
    hit *= np.exp(-decay * np.arange(len(hit)) / SR)
    fade = round(.06 * SR)
    hit[-fade:] *= np.linspace(1, 0, fade)
    return hit


def s_fighterSelect(rng):
    first, second = [taiko_tail(steps, .47) for steps in (-2, -4)]
    strike = layer((first, .91, 0), (second, 1.0, .28))
    # A diffuse tail lets the two recorded strokes carry without adding attacks.
    tail = rng.standard_normal(int(.54 * SR)) * np.exp(-np.arange(int(.54 * SR)) / (.54 * SR / 6.9))
    tail = g.lowpass(tail, 6000)
    tail /= np.sqrt(np.sum(tail ** 2))
    n = len(strike) + len(tail)
    room = np.fft.irfft(np.fft.rfft(strike, n) * np.fft.rfft(tail, n), n)
    return np.pad(strike, (0, len(tail))) + .15 * room


def s_taiko(rng):
    return taiko_tail(-1, .39)


def s_fight(rng):
    return cut("wood", rng, .010, .081, 1.19, low=295, high=5850)


def s_select(rng):
    return cut("wood", rng, .008, .049, 1.34, low=420, high=3900)


def s_pickup(rng):
    cloth = cut("cloth", rng, .017, .078, low=380, high=3900)
    hilt = cut("wood", rng, .007, .054, 1.29, low=410, high=4200)
    return layer((cloth, .67, 0), (hilt, .57, .035))


def s_ko(rng):
    drum = taiko_tail(-6, .56)
    bag = cut("body", rng, .010, .19, .85, low=55, high=1500)
    return layer((drum, .91, 0), (bag, .54, .023))


def s_superFlash(rng):
    drum = taiko_tail(-5, .36, decay=6.5)
    shaft = cut("shaft", rng, .075, .16, .80, low=200, high=2680)
    return layer((shaft, .49, 0), (drum, .93, .075))


def s_rage(rng):
    drum = taiko_tail(-7, .22, decay=8)
    cloth = cut("cloth", rng, .024, .120, .88, low=260, high=2080)
    return layer((drum, .78, 0), (cloth, .43, .019))


def s_vanish(rng):
    cloth = cut("cloth", rng, .032, .13, 1.02, low=450, high=4250)
    air = cut("shaft", rng, .049, .069, 1.10, low=330, high=3350)
    return layer((cloth, .68, 0), (air, .66, .034))


def s_songCast(rng):
    notes = [g.lowpass(g.real_pluck("koto", note, .31), 1750) for note in (55, 60)]
    return layer((notes[0], 1.0, 0), (notes[1], .64, .102))


def s_step(rng):
    return cut("dust", rng, .012, .083, 1.06, low=220, high=4720)


def s_hyoshigi(rng):
    return layer((s_fight(rng), 1.0, 0), (s_fight(rng), .83, .42))


SOUNDS = {name[2:]: render for name, render in globals().items() if name.startswith("s_")}
SOUNDS.update(COMBAT_FOLEY)


def write(audio, destination, peak):
    audio = audio / max(1e-6, np.max(np.abs(audio))) * peak
    fade = min(round(.01 * SR), len(audio))
    audio[-fade:] *= np.linspace(1, 0, fade)
    wav = destination.with_suffix(".wav")
    g.write_wav(np.stack([audio, audio]), str(wav))
    subprocess.run([g.find_ffmpeg(), "-y", "-loglevel", "error", "-i", str(wav),
                    "-c:a", "libvorbis", "-q:a", "6", str(destination)], check=True)
    wav.unlink()


def main(names):
    OUT.mkdir(parents=True, exist_ok=True)
    manifest = OUT / "sfx.json"
    saved = json.loads(manifest.read_text()) if manifest.exists() else {}
    meta = {name: count for name, count in saved.items() if name in SOUNDS}
    for name, render in SOUNDS.items():
        if names and name not in names:
            continue
        count = 1 if name in SINGLE else TAKES
        for take in range(count):
            rng = np.random.default_rng(900 + take * 31 + len(name))
            write(render(rng), OUT / f"{name}_{take}.ogg", LEVELS.get(name, .9))
        meta[name] = count
        print(name, count, flush=True)
    staged = manifest.with_suffix(".json.tmp")
    staged.write_text(json.dumps(meta, indent=1) + "\n", encoding="utf-8")
    staged.replace(manifest)


if __name__ == "__main__":
    main(sys.argv[1:])
