# Mitsue · the Iron Box

[Play the insert](lore_iron_heartbeat.mp4) · [Review eight frames from the encode](frame-review.jpg) · [Build recipe](build.py) · [Verification & hashes](receipt.json)

A locked macro insert: a plain, finger-long iron case sits on a fold of Mitsue’s robe. Its flush latch never moves. One muffled impact accompanies a thin red light escaping along the closed joint; then the metal goes dark again. Use as a cutaway to the heartbeat after the quarterfinal. Do not use as footage of the mask reveal or of the true ending.

## Sources and design decisions

| Evidence | What it establishes / what was drawn |
|---|---|
| Traveler, `_tools/rpgcobo-tool/project/data/item.json:1603–1613`, `I195` | The item is described as **“Iron. Plain. A finger long.”** Its hum is compared to a heartbeat heard through a wall. This is the scale and sound reference. The item entry points to a glyph, not a detailed model sheet. The long, shallow body, dark finish and small latch tongue are original design decisions. The stitches suggest scale; there is no hand or ruler. |
| Traveler, `docs/story/scripts/scorpion-ch1-blood-and-iron.md:91–96`; `docs/research/blood-and-iron.md:29–42` | The script calls the case plain and its contents invisible in that scene; the historical adventure summary calls it small and describes its earlier use. Neither supplies a prop turnaround. The script’s dream and lid opening are **not** this shot. |
| Showdown, [`fighters/mitsue.md:9–16,19–23`](../../../../rust/docs/story-mode/fighters/mitsue.md) | Mitsue conceals the Box under her robe. In the corridor it gives one heartbeat as the attendant drops Rensei’s mask into the patron’s other box. The scripted red is a screen-edge cue; placing it at the joint here is an editorial translation for a prop insert, not an additional event. The cloth folds are a cutaway, not a literal view through clothing. |
| Showdown, [`02-iuchiban.md:8–12,30–40`](../../../../rust/docs/story-mode/02-iuchiban.md), [`03-lore-reference.md:15–19,43–53`](../../../../rust/docs/story-mode/03-lore-reference.md), [location audit §2](../../locations/CANON-AUDIT.md) | The heart belongs to Iuchiban; Showdown places it in the Iron Box. The **wooden lacquered tournament chest** contains entrants’ masks and releases them during the reveal. No wood, cargo fittings, masks or flying faces here. |
| Showdown, [`fighters/mitsue.md:39–62`](../../../../rust/docs/story-mode/fighters/mitsue.md) | Only in the later mirror-hall ending does Mitsue present the open Box with its beating heart; the mist is pulled inside and she shuts the latch. No opening, interior, heart anatomy, mist, mirror hall or Furnace is shown in this insert. |
| Showdown, [prior plate notes](../README.md), [prior source receipt](../provenance.json) | The rejected plate uses Traveler’s `hoshi_trade_chest.png` on painted stone. It was inspected for comparison only. No prior plate, chest shape, texture or hardware was reused. The scoped rework does not overwrite the old plate or change its manifest. |

## Layer provenance

`layers/robe_swatch.png` is a fabric-only crop from the read-only Traveler portrait `_tools/rpgcobo-tool/project/resource/bust/mitsue/night_neutral.png` (419×600, SHA-256 `ee94c2fe10567a89b8af140e80ab77ae79307192f07d92cdf9ed47f7efc38e4e`). Crop coordinates are `(45,359,108,426)` using Pillow's exclusive right and bottom bounds. Its dark flower is sampled into the lower wine-colored lining. No character pixels or outside illustrations were used for the metal case. The illustration is not an authenticated drawing of the artifact.

The editable stack, back to front: `01_robe.png` (folds, weave, dye and running stitch), `02_shadow.png` (cast and contact shadow), `03_iron.png` (opaque lid and body, worn bevel, latch), `04_seam.png` (transparent peak light, interrupted at the latch). `heartbeat.wav` is a synthesized, mono 48 kHz sound layer with one onset. The red light and sound can be adjusted separately in `build.py` without moving the metalwork.

## Reproduce and verify

From this directory with Python, Pillow and FFmpeg/ffprobe on PATH:

```text
python -B build.py
python -B build.py --review-only
```

The first command regenerates the layers, streams each RGB frame directly to a single-threaded H.264 encoder, and decodes the MP4 one frame at a time for the sheet and receipt. There is no frame sequence on disk. The second command just regenerates the verification files from the existing movie. Optionally pass `--traveler "PATH_TO_TRAVELER_ROOT"` to the first command to check the original portrait hash and extract the swatch again. Writes remain in this directory. Two consecutive builds using the bundled swatch reproduced the same layer, video and review hashes on the recorded toolchain; other encoder/Pillow versions can differ.

**Result:** 1280×704, 97 decoded frames, 24/1 fps, 4.041667 seconds. Frame numbers are zero-based. Authored light crests at F45; the decoded seam's red-minus-green probe peaks at F46 and stays above its baseline +15 threshold for one contiguous interval, F38–62. Audio silence detection at −48 dB found one non-silent interval, 1.667–2.181 s. The review sheet samples rest, attack, peak, release and the final hold; each row includes native-scale seam crops. At rest the joint is dark, the lid stays seated through the peak and the latch remains legible in front of the light. The shot is stationary apart from the pulse; there is no implied approach, actor performance or corridor geography. Audio was measured, not auditioned in a game mix. No runtime integration, in-engine playback or art-direction approval is claimed.
