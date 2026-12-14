# Story location establishing plates

Start frames for optional background loops, **not rendered clips or runtime assets**. Open [board 1](board-1.jpg) and [board 2](board-2.jpg) for the whole set. A location has one `est_` shot even when several chapters return there. For the .991 release decision, read the [ranked canon audit](CANON-AUDIT.md) before choosing anything to render. Compare the complete original paintings on [source board 1](originals-1.jpg) and [source board 2](originals-2.jpg); outlines show the final crop.

## Chapter playback map

Read each row left to right. Arrows inside a cell are physical moves within that scene, not automatic timed cuts. Chapter links open the script; plate links open the exact start frame. [Runtime coverage](runtime-coverage.json) records the Rust declaration and current fallback stage separately from the intended location.

| Chapter | Prologue | After QF | After SF | Reveal | Ending (in order) |
|---|---|---|---|---|---|
| [Gendo](../../../rust/docs/story-mode/fighters/gendo.md) | [Gendo's magistrate office](plates/est_magistrate_office.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tournament arena steps](plates/est_arena_steps.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Magistrates' court](plates/est_magistrates_court.png) → [Gendo's magistrate office](plates/est_magistrate_office.png) |
| [Haruki](../../../rust/docs/story-mode/fighters/haruki.md) | [Phoenix shrine](plates/est_phoenix_shrine.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Phoenix shrine](plates/est_phoenix_shrine.png) |
| [Mitsue](../../../rust/docs/story-mode/fighters/mitsue.md) | [Ryoko Owari teahouse at night](plates/est_ryoko_teahouse.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Ryoko Owari rooftop overlooking the arena](plates/est_ryoko_rooftops.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Mitsue's inner hall of mirrors](plates/est_hall_of_mirrors.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Northern road toward Dragon lands](plates/est_road_north.png) |
| [Natsuko](../../../rust/docs/story-mode/fighters/natsuko.md) | [Kaiu Wall battlement](plates/est_kaiu_wall.png) | [Ryoko Owari rooftop overlooking the arena](plates/est_ryoko_rooftops.png) | [Secret cellar of masks](plates/est_mask_cellar.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Secret cellar of masks](plates/est_mask_cellar.png) → [Kaiu Wall battlement](plates/est_kaiu_wall.png) |
| [Rensei](../../../rust/docs/story-mode/fighters/rensei.md) | [Kakita Academy dojo and recovery interior](plates/est_kakita_dojo.png) → [Kakita Academy exterior](plates/est_kakita_academy_exterior.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Kakita Academy dojo and recovery interior](plates/est_kakita_dojo.png) |
| [Sachiko](../../../rust/docs/story-mode/fighters/sachiko.md) | [Crab barracks](plates/est_kaiu_barracks.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Sachiko's tournament lodging threshold](plates/est_tournament_lodging_door.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Kaiu Wall battlement](plates/est_kaiu_wall.png) → [New Wall sake cellar](plates/est_kaiu_sake_cellar.png) → [Road beside the Kaiu Wall](plates/est_kaiu_road.png) |
| [Sayo](../../../rust/docs/story-mode/fighters/sayo.md) | [Fishing village outside Ryoko Owari](plates/est_fishing_village.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Fishing village dock](plates/est_fishing_dock.png) |
| [Shizue](../../../rust/docs/story-mode/fighters/shizue.md) | [Lion war tent](plates/est_lion_war_tent.png) | [Shizue's tournament room](plates/est_tournament_guest_room.png) | [Shizue's tournament room](plates/est_tournament_guest_room.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Lion province rice delivery](plates/est_lion_province.png) |
| [Tamotsu](../../../rust/docs/story-mode/fighters/tamotsu.md) | [Unicorn caravan outside Ryoko Owari](plates/est_unicorn_caravan.png) | [Tournament gate exterior](plates/est_arena_gate.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Ryoko Owari market and vendor stall](plates/est_ryoko_market.png) |
| [Yosai](../../../rust/docs/story-mode/fighters/yosai.md) | [Togashi mountain path](plates/est_togashi_mountain_path.png) | [Corridor under the tournament stands](plates/est_arena_under_stands.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tournament arena and patron's dais](plates/est_tournament_arena.png) | [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) → [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Dragon mountains at dusk](plates/est_dragon_mountains_dusk.png) |

When the script names attendants but no room (Haruki beat 2, Rensei beat 2, Sayo beats 1–2, Tamotsu beat 2), the under-stands corridor is an editorial choice. The personal endings start at the Tomb; only cut back to the arena for the scripted boon, bow, or departure. Mitsue returns to the arena **at dawn**: the night plate identifies the venue but is not a dawn light match. Keep live staging for that cut. Her final stop is the **road north**, not the Furnace.

## Match talks and shared scenes

All talks occur in the same tournament arena, not the home locations mentioned by the speakers. Reuse one background for both orders, win lines, continues and meanwhile cutaways. Return to live camera coverage before the fighters speak; stop the plate before ROUND 1. Unwritten pairs use the same arena and only the winner’s roster line. [Bracket, talk variants and cutaway order](../../../rust/docs/story-mode/01-bracket-and-match-talks.md).

| Talk | Pair | Location |
|---|---|---|
| P1 | Natsuko × Sachiko | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P2 | Rensei × Shizue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P3 | Gendo × Mitsue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P4 | Haruki × Yosai | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P5 | Tamotsu × Sayo | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P6 | Natsuko × Gendo | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P7 | Sachiko × Rensei | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P8 | Shizue × Mitsue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P9 | Haruki × Sayo | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P10 | Tamotsu × Yosai | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P11 | Natsuko × Haruki | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P12 | Sachiko × Yosai | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P13 | Rensei × Mitsue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P14 | Gendo × Tamotsu | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P15 | Shizue × Sayo | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P16 | Natsuko × Mitsue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P17 | Sachiko × Shizue | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P18 | Rensei × Sayo | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P19 | Gendo × Yosai | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| P20 | Haruki × Tamotsu | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |

| Shared cue | Background order |
|---|---|
| bracket bouts win lines and meanwhile | [Tournament arena and patron's dais](plates/est_tournament_arena.png) |
| shared reveal to boss and morph taunts | [Tournament arena and patron's dais](plates/est_tournament_arena.png) → [Tomb of Iuchiban](plates/est_iuchiban_tomb.png) |
| steppe showcase app only | [Unicorn caravan outside Ryoko Owari](plates/est_unicorn_caravan.png) |

The bracket UI itself needs no plate. After the final, stay in the arena for the individual reveal line; change to the Tomb on the wall-peel, not on the first line. The boss fight and morph taunts remain live there. The Steppe showcase is an app-only reuse, not an extra chapter.

### Optional lore / offscreen references

These are setting cross-references to the [lore proposals](../../../rust/crates/story/data/wan_shots.json), not substitutes for the flashback shots. Do not insert the offscreen destination into the true ending.

- `masks_swirl` → [Tournament arena and patron's dais](plates/est_tournament_arena.png)
- `hall_of_mirrors` → [Mitsue's inner hall of mirrors](plates/est_hall_of_mirrors.png)
- `iron_box` → [Ryoko Owari teahouse at night](plates/est_ryoko_teahouse.png)
- `faceless_entrants` → [Ryoko Owari market and vendor stall](plates/est_ryoko_market.png)
- `iuchiban_history` → [Khadi ritual chamber (optional flashback)](plates/est_khadi_ritual_chamber.png)
- `traveler_handoff_mentioned_not_visited` → [Tamori's Furnace (Traveler handoff only)](plates/est_tamoris_furnace.png)

## Source and shot register

Source paths are relative to the named checkout. **Direct** means the painting depicts the venue or named region; **proxy** means an analogue or an approach shot. Neither means art approval. Architecture, geography and time-of-day limitations are recorded below. All backgrounds come from supplied Showdown paintings/start art or Traveler painted map backgrounds; no 3D preview captures. Two plates add supplied object cutouts as noted below. [Source receipt](source-receipt.json): SHA-256 for originals and plates, crop window, grade and output size. [Shot list](shots.json): exact prompts and fixed seeds.

| Start plate | Frames | Source | Use and limitation |
|---|---:|---|---|
| [est_kaiu_wall](plates/est_kaiu_wall.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M158.webp` | **direct** — The Wall at the tunnel mouth, seen from outside in blue twilight. A pre-sunrise approach only, not a literal dawn battlement close-up or the later new masonry. The Showdown battlement painting explicitly depicts sunset and a siege. |
| [est_kaiu_barracks](plates/est_kaiu_barracks.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M101.webp` | **proxy** — Painted Kaiu Wall garrison approach. Cut inside for the poster, bunks and recruits; this is not a barracks interior. |
| [est_kaiu_sake_cellar](plates/est_kaiu_sake_cellar.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M153.webp` | **proxy** — Kyuden Hida cellar painting, an underground Crab-region analogue; the new Wall cellar and sake jars are not depicted. |
| [est_kaiu_road](plates/est_kaiu_road.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M140.webp` | **proxy** — Traveler Hida Road painted background is a Crab-region match; the exact view from Sachiko's cup toast is unconfirmed. |
| [est_kakita_dojo](plates/est_kakita_dojo.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M200.webp` | **proxy** — Kakita Dueling Academy grounds, used to establish the dojo from outside. Return to the live interior for the father's verdict and recovery. |
| [est_kakita_academy_exterior](plates/est_kakita_academy_exterior.png) | 121 | Showdown: `art/backdrops/kakita_garden_333.png` | **direct** — Existing Kakita Academy/Garden stage art; no specific hat-handoff framing. |
| [est_magistrate_office](plates/est_magistrate_office.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M379.webp` | **proxy** — Painted Dragon mountain town approach; the exact office, desk and red-string wall are not pictured. Cut back inside before the clue. |
| [est_magistrates_court](plates/est_magistrates_court.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M624.webp` | **proxy** — Snow-lit Kyuden Togashi compound stands in for arrival at court, not the trial chamber. The script does not specify a season. |
| [est_lion_war_tent](plates/est_lion_war_tent.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M273.webp` | **proxy** — Painted Lion camp at the ford. Use its tents to introduce the scene, then cut inside for the go board. |
| [est_lion_province](plates/est_lion_province.png) | 121 | Showdown: `art/backdrops/lion_ford_666.png` | **proxy** — Lion Ford is the chapter's assigned painted stage, a provincial exterior, not the authored rice-cart arrival or go-board setup. |
| [est_phoenix_shrine](plates/est_phoenix_shrine.png) | 97 | Showdown: `art/backdrops/phoenix_temple_222.png` | **direct** — Existing Phoenix temple stage art; the small water kami and bowl remain separate in-engine business. |
| [est_ryoko_teahouse](plates/est_ryoko_teahouse.png) | 97 | Showdown: `art/backdrops/ryoko_owari_rooftop.png` | **proxy** — Lantern-lit facade in the Ryoko Owari night painting. This is an exterior cut-in, not Norie's teahouse room. |
| [est_unicorn_caravan](plates/est_unicorn_caravan.png) | 121 | Showdown: `art/setpieces/wan/steppe/steppe_banners_start.png` | **proxy** — Byte reuse of the painted Steppe camp. Open grassland matches the caravan, but there is no visible Ryoko Owari outskirts or horse. Do not mistake the thin poles for large pennants. |
| [est_fishing_village](plates/est_fishing_village.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M415.webp` | **proxy** — Painterly Cakon dock-region vista, not an identification of Sayo's unnamed village. |
| [est_fishing_dock](plates/est_fishing_dock.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M415.webp` | **proxy** — The piers from the same Cakon painting used for Sayo's village tie the ending back to her departure; the wave-painted boat is separate. |
| [est_togashi_mountain_path](plates/est_togashi_mountain_path.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M382.webp` | **direct** — Traveler Togashi Road is supplied regional art; the precise rock, crow and wing-shadow beat are not on the plate. |
| [est_tournament_arena](plates/est_tournament_arena.png) | 97 | Showdown: `assets/stages/scorpion_rooftops.webp` | **direct** — One physical location for fights, talks, cutaways, dusk reveal and dawn coda; the same night plate is not a separate dawn regrade. Characters, box and masks are in-engine. |
| [est_arena_steps](plates/est_arena_steps.png) | 97 | Showdown: `art/backdrops/scorpion_rooftops_222.png` | **proxy** — Central stairs within the actual stage painting, not a Kaiu gate. The seated conversation needs a close live angle; the small painted stairs lose detail at this enlargement. |
| [est_arena_gate](plates/est_arena_gate.png) | 97 | Showdown: `art/backdrops/scorpion_rooftops_222.png` | **proxy** — The venue's own entry seen from inside the courtyard. No reverse exterior angle or confiscated crates; cut to live staging before the outside-gate conversation. |
| [est_arena_under_stands](plates/est_arena_under_stands.png) | 97 | Showdown: `art/backdrops/tomb_of_iuchiban_111.png` | **proxy** — A side arcade cropped from a Tomb painting, not the Tomb establishing view. Used for under-stands service action when a precise room is unspecified. |
| [est_tournament_guest_room](plates/est_tournament_guest_room.png) | 97 | Showdown: `art/backdrops/tomb_of_iuchiban_666.png` | **proxy** — A lamp and panelled wall from a painted hall; not Shizue's furnished bedroom. Cut away for the chart, pillow and go stone. |
| [est_tournament_lodging_door](plates/est_tournament_lodging_door.png) | 97 | Showdown: `art/backdrops/scorpion_rooftops_222.png` | **proxy** — A wing of the Ryoko tournament courtyard, avoiding the rural shrine used in the draft. No identifiable lodging door or pinned map: cut to live staging before Sachiko reads. |
| [est_ryoko_rooftops](plates/est_ryoko_rooftops.png) | 121 | Showdown: `art/backdrops/ryoko_owari_rooftop.png` | **direct** — Named Showdown rooftop art; keep scout, hooded attendant, concealed door and masks out of the environment layer. |
| [est_mask_cellar](plates/est_mask_cellar.png) | 97 | Showdown: `art/backdrops/tomb_of_iuchiban_444.png` | **proxy** — Three repeated Bayushi display racks are object cutouts over a painted recess. Not the canonical shelves of individually tagged victims; keep all names and the three Crab identifications in the scripted close-up. |
| [est_ryoko_market](plates/est_ryoko_market.png) | 97 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M416.webp` | **proxy** — Cakon market district painting stands in for the market arrival; it is not an identification of Ryoko Owari or Tamotsu's stall. |
| [est_iuchiban_tomb](plates/est_iuchiban_tomb.png) | 121 | Showdown: `assets/stages/tomb_of_iuchiban.webp` | **direct** — Installed stage still; not a morph, mask attack or ending-effects clip. |
| [est_hall_of_mirrors](plates/est_hall_of_mirrors.png) | 121 | Showdown: `art/backdrops/tomb_of_iuchiban_222.png` | **proxy** — Mitsue's inner space after the white flash, not the boss Tomb. Receding bronze mirror cutouts reuse painted architecture in their reflections. The disguise reflections and the Iron Box remain in the scripted scene. |
| [est_road_north](plates/est_road_north.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M476.webp` | **direct** — Traveler Northern Road–Dragon Lands region plate; not a shot of Mitsue walking. |
| [est_dragon_mountains_dusk](plates/est_dragon_mountains_dusk.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M378.webp` | **direct** — Traveler's painted mountain road at dusk, with ridges in blue-hour light rather than a darkened daytime landscape. The bad-ending card and monastery text remain separate. |
| [est_khadi_ritual_chamber](plates/est_khadi_ritual_chamber.png) | 97 | Showdown: `art/backdrops/tomb_of_iuchiban_333.png` | **proxy** — The named historical ritual, desert temple, figures and prop are not pictured; atmospheric chamber only for the optional lore proposal. |
| [est_tamoris_furnace](plates/est_tamoris_furnace.png) | 121 | Traveler: `_tools/rpgcobo-tool/project/resource/mapbg/M384.webp` | **direct** — Painted Tamori's Furnace lava tubes; the destination is named but not visited. Keep out of canonical Showdown ending playback. |

## Rebuild, review and playback

From the Showdown root, with Python and Pillow. The verifier recomputes against the original paintings and compares without writing. `--traveler PATH` overrides the checkout in `prepare.py`; `--renderer PATH` overrides `C:/AI/wan-batch/render_shots.py`. Only the offline graph builder runs. No ComfyUI connection, GPU test, model load or submission is needed.

```text
python -B art/wan/locations/prepare.py --verify
# To rebuild after editing locations.json or scenes.json:
python -B art/wan/locations/prepare.py
```

The Wan batch reads `image` from its **working directory**, not the manifest directory. Keep the Showdown root as CWD and use `art/wan/locations/shots.json`. Render only in a separately authorized slot; pilot the first two shots (Ryoko rooftop and boss Tomb). The complete manifest is an inventory, not a bulk-render recommendation; do not submit held proxies. Use a fresh clip-only output directory so unrelated prefix matches are not skipped.

All plates are 1280 × 704 RGB. The planned 97- and 121-frame takes at 24 fps are about four and five seconds. Use a short establishing hold on entry; do not wait for the take to finish before dialogue or hold-to-skip. A regional or exterior proxy should cut to live staging before any indoor action or named clue. Do not replace playable fights, actors, masks, subtitles or sound with these backgrounds.

After rendering, inspect actual motion and decoded frame count, then compare the last–first change to the adjacent frames and watch several repeats. If necessary trim to a stable span, blend the tail into the head and resume after the overlapped head frames; reject warped edges, flicker or visible ghosting. Until a clip passes, hold the PNG or retain the existing stage. No video seam, production look, or in-game playback has been approved here.

The mask cellar and inner mirror hall also use isolated Traveler display/bronze-mirror props. Their paths and digests are in the `object_cutout` rows of `source-receipt.json`. They are not part of the original environment paintings. Neither the wooden tournament mask chest nor Mitsue’s separate Iron Box appears in any location plate.
