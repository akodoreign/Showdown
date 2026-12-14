# Tournament of Masks · Wan flashback plates

Six **start frames**, not six finished movies. Open [the visual index](contact-sheet.jpg) or the full-resolution PNGs in [plates/](plates/). [shots.json](shots.json) is the input to `C:/AI/wan-batch/render_shots.py`; its `image` paths resolve **from the Showdown root**, not from this directory. No external artwork, new character models, live asset edits or GPU generation.

## Marker inventory and edit points

All paths and line numbers below refer to [`rust/docs/story-mode/`](../../../rust/docs/story-mode/). There are **three literal `[WAN]` markers**: one overview marker naming three subjects on the preceding line, one mask reveal, one true ending. The courtyard-to-Tomb insert is part of the mask reveal, not an additional marker. `provenance.json` includes the exact marker lines so they can be checked against the scripts.

| Story source | Shot / start plate | Frames at 24 fps | Playback cue and cut |
|---|---|---:|---|
| `00-overview.md:88–89` — Iuchiban’s history (`03-lore-reference.md:22–25`) | [lore_sealed_tomb](plates/lore_sealed_tomb.png) | 97 | On the account of the Kaiu sealing him after his first defeat: push between two wardens into the seal. Cut back to the speaker. One historical episode, not an attempted biography. |
| `00-overview.md:88–89` — the Iron Box (`02-iuchiban.md:9–12`; `fighters/mitsue.md:20–23`) | [lore_iron_heartbeat](plates/lore_iron_heartbeat.png) | 97 | One red pulse at the closed seam. Match to Mitsue feeling one heartbeat under her robe; leave the heart unseen. This is **not** the patron’s mask chest. |
| `00-overview.md:88–89` — the faceless entrants (`00-overview.md:15–20`; `fighters/sayo.md:22–28`) | [lore_faceless_queue](plates/lore_faceless_queue.png) | 97 | Drift past ordinary entrants turned into an anonymous queue. End on the near lacquer face. Cut to the in-engine witness; the three figures are not named contestants or Kenta. |
| `02-iuchiban.md:38–40` — masks pour from the patron’s box | [lore_masks_take_flight](plates/lore_masks_take_flight.png) | 121 | After “My boon is you.” Follow the ivory mask from the open **wooden** chest. Can play alone and cut directly to the Tomb. |
| Same `02-iuchiban.md:38–40` — arena walls peel; fight moves to Tomb | [lore_arena_peels](plates/lore_arena_peels.png) | 121 | Optional second angle: match the mask’s exit to peeling courtyard paint, then cut on the red doorway to the real Tomb stage. For a ~5 s combined edit, select ~2.5 s of each approved take rather than playing both at full length. |
| `fighters/mitsue.md:64` — painted hall, masks turn (`:40–50` for dramatic context) | [lore_hall_of_mirrors](plates/lore_hall_of_mirrors.png) | 121 | Mitsue true ending only: enter on the white flash; masks turn toward the lens. Cut into the in-engine hall for the dialogue and the real Mitsue with the Box. No ending reveal in the insert. |

These are optional inserts, **not replacements for fight/reveal simulation, dialogue, or ending ownership**. No subtitles, sound or baked-in transitions in the PNGs. Use hold-confirm skip, falling through to the same next in-engine cue even if the clip is missing. The frame lengths are source takes; validate actual encoded durations before cutting.

## What the artwork actually depicts

[provenance.json](provenance.json) records each shot’s input IDs, their relative paths in Showdown or read-only Traveler, and SHA-256 of every source and final PNG. [build.py](build.py) is the layer recipe (matte vertices, crops, grade, scale, placement, shadow, reflected surfaces and output). Only backgrounds, portrait and prop pixels from those two projects were used. Grading, masks, contact shadows and pulse lines are compositing work, not source illustrations.

- **History:** a supplied Tomb concept and two different Traveler Crab portraits stand in for historical wardens. Neither is represented as a named historical person.
- **Heart:** Traveler’s *Hoshi trade chest* is a compositing proxy, not original Iron Box art. The wood is desaturated to cold iron, the seam lit, and the box set on painted stone against Showdown’s defocused Ryoko Owari night. The heart is implied rather than depicted.
- **Entrants:** masked citizen, sake seller and mask maker busts are anonymous visual stand-ins. The same supplied artwork provides wardrobe, faces and masks; apparent spacing is constructed, not a canonical group portrait.
- **Reveal:** Traveler’s *castle lacquer supply chest* supplies the timbers; its lid texture is reprojected open. Three faces isolated from the *Bayushi mask stand* are repeated for the spiral. These are tournament masks, **not** identified as the original Four Masks. Showdown’s Kakita garden is dusk-graded as a courtyard **stand-in**, not claimed to be a painting of the tournament venue. The second plate peels that same image back to the actual Tomb stage art.
- **Mirrors:** Traveler’s bronze kabuki mirror and three provided Mitsue costume portraits (court, night, travel) populate a corridor composed from Tomb architecture. The reflected clothes are the actual supplied variants, not claimed to be the scripted merchant, magistrate and geisha designs. The paired mirrors leave the centre sightline open for the return to the in-engine door.

## Rebuild and check without Wan

From the Showdown root, using Python with Pillow (checked with Python 3.14.9 / Pillow 13.0.0). Only rebuilding requires the original Traveler source tree. The plain verifier works with the checked-in-relative files alone:

```powershell
$lane = 'art/wan/flashbacks'
$traveler = 'C:/Users/akodo/.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw'
python -B "$lane/verify.py"
# Check original source bytes BEFORE reauthoring the receipt:
python -B "$lane/verify.py" --traveler $traveler --renderer C:/AI/wan-batch/render_shots.py
python -B "$lane/build.py" --traveler $traveler
python -B "$lane/verify.py" --traveler $traveler --renderer C:/AI/wan-batch/render_shots.py
```

`--renderer` imports **only the graph builder**: no ComfyUI request, model unload, GPU check or render. Checked: six decoded RGB PNGs at 1280×704, six different hashes and seeds, 17 original source hashes, all three literal marker lines, and six actual sampler graphs wired to their start images and `shortcut` negatives. A second CPU build reproduced the PNGs, contact sheet, shot list and source receipt byte-for-byte. All six compositions were visually reviewed; the pulse is readable without exposing the heart, masks separate from the open box, the same courtyard spans the reveal cut and the mirror corridor leaves the central doorway clear. Approval of the stills as production look or proof of Wan motion is **not** implied.

## Once the animation slot is released

Do not run a render while glue validation owns the machine. In the Showdown-root working directory, prepare **one pilot** (the moving-mask shot is the riskiest) using this PowerShell example. `$out` must be a fresh clip-only directory; never put plates there: the renderer skips any output whose name already begins with the shot name.

```powershell
$lane = 'art/wan/flashbacks'; $root = (Get-Location).Path
$out = 'C:/AI/wan-batch/review/lore-flashbacks-v1'
$pilot = Join-Path $out 'pilot.json'; New-Item -ItemType Directory -Force $out | Out-Null
$one = @(Get-Content "$lane/shots.json" -Raw | ConvertFrom-Json | Where-Object name -eq 'lore_masks_take_flight')
ConvertTo-Json -InputObject $one -Depth 6 | Set-Content -Encoding utf8NoBOM $pilot # PowerShell 7+
# Authorized idle slot only; this unloads/reloads Basalt. End the scheduling turn after launch.
Start-Process python -WorkingDirectory $root -ArgumentList @('C:/AI/wan-batch/batch_while_asleep.py', $pilot, '--out', $out)
```

After completion, inspect `$out/batch-report.json` and the **actual media**. For example, in the same PowerShell session:

```powershell
$f = Get-ChildItem $out -Filter 'lore_masks_take_flight*' -File | Where-Object Extension -in '.mp4','.webm','.mkv' | Select-Object -First 1
if (-not $f) { throw 'No rendered pilot video found.' }
ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=codec_name,width,height,avg_frame_rate,nb_read_frames -of json $f.FullName
ffplay -autoexit $f.FullName
```

Watch the first and last frames and scrub the middle: reject newly appearing faces, box morphs, drifting architecture, a second heartbeat, or a mask crossing the intended cut. Only after the pilot is accepted, use `$root/art/wan/flashbacks/shots.json` instead of `$pilot` with the same wrapper and working directory. No video has been rendered, timed in-engine, muxed, or installed by this handoff. Keep the existing in-engine sequences as fallback.
