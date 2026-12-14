# Stage-life cards · Wan start frames

**17 start frames for the 11 stages in `assets/stages/stages.json`.** These are RGB conditioning plates, not rendered animations or installed game assets. Open [sheet 1](review-1.jpg), [sheet 2](review-2.jpg) and [sheet 3](review-3.jpg) for every final framing. Start the later pilot with the two separate Steppe banners. They are attached to two different painted poles, not two takes of the earlier wide camp shot.

## Stage, cue, card and artwork

Card IDs below omit the literal `card_` prefix. File names without a directory live in `art/backdrops/`. Crops and all source/plate/matte digests are in [placement.json](placement.json). Backgrounds are supplied art; the people, animals, boat, drum, cloth and other moving silhouettes are **new limited-animation designs**, not pre-existing figures extracted from the paintings. Editable shape and costume sources: `motifs.py`, ensembles/crop coordinates: `cards.py`. They are deliberately small scene accents, not close-up character portraits or approved clans' heraldry.

| Stage | Cue → card | Supplied source / placement |
|---|---|---|
| Unicorn Steppe | Ambient wind → `banner_outer`, `banner_inner` | `unicorn_steppe_111.png`: outer post at source x=54, camp-side post at x=260; two tight 240×132 crops. Visible pole spans 560 and 576 pixels in the 704-pixel-high plates. New purple cloth at each stationary pole top; no herd or horse motion requested from Wan. |
| Kakita Dueling Garden | Ambient fans → `fan_gallery`; surface → `pond_koi` | `kakita_garden_333.png`, at the left lantern terrace; koi use `art/arena_refs/kakita_garden.png`, which actually has water. **Needs a matching corner pond in the receiving stage.** |
| Mountain Monastery | Synchronized kata → `courtyard_kata` | `dragon_monastery_444.png`, small group in the snowy court near the pennants. |
| Temple of the Sacred Flame | Tending ritual → `flame_tender` | `phoenix_temple_222.png`, two attendants at the left brazier, not over the central statue. |
| Plains of Thunder | Ambient fire → `jade_brazier`; lightning reveal → `horizon_walkers` | `plains_of_thunder_444.png`, ruin and rope-line pockets. Reveal the walkers only during the existing lightning cue; do not play continuous crowd animation here. |
| Herb-Village Bridge | `super_flash` → `village_washers`; `ko` → `heron_strike` | `river_bridge_222.png`, grass beside the walk; heron uses water beneath `art/arena_refs/river_bridge.png`. **Needs a receiving water edge**; do not place a water strike in the painted grass. |
| Rooftops of Ryoko Owari | Ambient mask play → `shoji_foxes` | `ryoko_owari_rooftop.png`, lit windows on the right. First-frame silhouette is attenuated at the dark lattice so the figures appear behind it. |
| Kaiu Wall | `ko` → `parapet_sentries` | `kaiu_wall_battlement.png`, left parapet. Reapply nearest crenellation depth during compositing. |
| The Ford Camp | March beat / `round_index` → `lion_war_drums`; `ko` → `troop_roar` | `lion_ford_666.png`, gold-brown troops and two taiko on far shoreline. Sprite tempo follows round, not render speed. No audio generated. |
| White Squid Shrine | Ambient swell → `junk_at_anchor`; `ko` → `deck_cheer` | `squid_shrine_999.png`, left anchorage. The two crops depict the same hull at the same source scale/position; swap, never stack ships. |
| Tomb of Iuchiban | Trap fires → `ghost_runner` | `tomb_of_iuchiban_555.png`, left colonnade. One-shot alternative to the planned shader shade, not an additional simultaneous runner. |

## Reproduce and inspect without using a GPU

From the **Showdown root** (the Wan renderer opens `image` relative to the process working directory, not relative to `shots.json`):

```sh
python -B art/wan/cards/verify.py
python -B art/wan/cards/preflight_wan.py C:/AI/wan-batch/render_shots.py
# Optional: rebuild the authoring files from art; Pillow + resvg_py required.
python -B art/wan/cards/build.py
```

`verify.py` checks the entire stage set, unique resume-safe prefixes and seeds, source hashes, crop bounds/aspect, decoded dimensions, subject coverage, plate variation, unchanged pixels outside the matte and both banner spans. `qa.json` records measured matte coverage and bounds per plate. `preflight_wan.py` calls the installed renderer's `build_graph` **only**: all 17 inputs reach the image-to-video node, both prompt paths reach the sampler, and video wiring selects 24 fps. Nine shots request 97 frames; eight request 121. No service, model, GPU, game or browser is required. `shots.json` is the batch input; it is not a queue receipt. No model was unloaded and no clip was submitted.

## From start plate to game card

1. **Pilot first:** get the two Steppe clips reviewed before batch rollout. Keep the shaft, background and tethers fixed. Reject cloth that disappears, a second pole, or camera motion. The old `art/setpieces/wan/steppe` grass/hawk/cloud clips remain untouched; its “banners” result is a camp/cloud take, not this cloth.
2. Source crop coordinates and matte bounds are `[left,top,right,bottom)` in source and 1280×704 plate pixels respectively. UVs use an upper-left origin; proposed stage anchors are the bottom-centre of the moving subject bounds except the two explicit water-insert proposals. `follow` is the source stage's layer follow coefficient. Use the source crop and source dimensions to map the whole card, not the enlarged plate dimensions. Two diorama references are **not registered** to the native stage. Crop/mask those insertions independently and obtain layout approval first.
3. The `mattes/*.png` are **frame-zero subject alpha only**. The unchanged source crop is the clean plate. Align a generated sequence to stationary landmarks, subtract the clean plate within a local motion corridor, propagate/refine alpha per frame, and hand-check fine shapes (pole/cloth gap, mullions, drumsticks, heron legs, sparks/dust). Do not use the static matte as the final alpha, or draw an opaque rectangular crop. Match first/last displayed silhouettes, not merely average background brightness. Reject double-exposure, floating feet/hull and active pixels entering the lane.
4. Sample a clean **6–12 frame** sequence and pack a lossless alpha atlas. Ambient: choose a verified repeat, not blindly first-to-last. `ko` / `super_flash` / trap: one-shot, then restore idle/hidden state; no reverse-play of the heron strike or disintegration. Select on a deterministic game-time event; freeze during super freeze and KO slow, resume the reaction when game time advances. For drums, step rate can change at a round boundary in sync with the audio, not on wall clock. Draw behind fighters/projectiles, no depth writes. Verify corner/layer follow at both camera extremes with normal game lighting.

## Open work

Motion, temporal mattes, seam selection, audio, atlas packing, game hooks, camera-range safety and visual approval are **not tested**. The marker-like silhouettes and enlarged low-detail reference water are for stage-scale audition; do not promote on thumbnail readability alone. This package covers the requested card subjects, not every event from the stage design: e.g. no new Yasurugi/Kamen/Chihaya cameo, petal burst, great bell/tattoo, kami wisps, fisherman/wheel, rooftop cat, Steppe herd/Persimmon, oni hand/catapult, gull flock or trap shader. Use or extend the existing 3D/shader lanes rather than double-painting those effects. No release or live assets changed.
