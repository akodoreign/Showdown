# Stage design: Tomb of Iuchiban (Haka no Iuchiban)

New stage #11. Built with the same pipeline as the other ten (`tools/gen_backdrops.py` → `tools/stage_layers.py` →
`assets/stages/` → `stages.json` → `render/src/arenas.rs`). Written for the implementer; every number below is a
starting point to tune against the existing stages, not a fixed value.

## Role

- **Story mode:** the arena for the **Iuchiban fight**. After the reveal (see `docs/story-mode/02-iuchiban.md`), the
  swirling masks close around the winner and the Ryoko Owari arena dissolves into the Tomb. Lore supports both
  readings: the real Tomb, or the Tomb as a **shifting pocket realm** Iuchiban uses to lure in heroes and possess them.
  We use the second.
- **Versus/training:** unlocked after clearing story mode once (any ending). Phase effects off; the stage stays in its
  calm phase-1 state.
- Stage select: name **"Tomb of Iuchiban"**, sub **"The true vault beneath the Twilight Mountains"**.

## Lore it should show (L5R canon, summarised)

- Built by the clans after his first defeat: **Kaiu engineers** (Crab) did the stonework, **Phoenix shugenja** laid the
  wards, **Scorpion magistrates** kept the secret. A trap-filled labyrinth.
- **Three tombs** stand in the northern Twilight Mountains near a tea plantation: two decoys whose locations the
  Scorpion leaked to mislead the Bloodspeakers, and one true vault. This is the true one.
- It opens only with the **Four Masks of Iuchiban**.
- After the Battle of Sleeping River his **spirit was bound to the stones themselves**: the tomb is effectively his
  body. This is the stage's big idea: **the room is alive, and it gets more alive as the fight goes on.**

## Composition (one painted panorama, 2.47:1, like the others)

Side-on, level, rectilinear (same rules as every stage: straight verticals, no vanishing-point corridor).

**Floor (lower 36–40%), the fight lane.** A broad, flat lane of worn grey-green Kaiu granite slabs, perfectly level and
empty. Thin **blood channels** are cut in a grid between the slabs, dry and dark. In the centre, a large inlaid **jade
seal circle** (Phoenix ward script as abstract glyphs, not legible text) under the fighters' feet. Scattered: a broken
jade chain link, old offering bowls pushed to the edges. Nothing that blocks the lane.

**Middle layer (scrolls with the fight, `middleFollow` ~0.45).** A colonnade of massive square Kaiu pillars, with
**jade seal plaques** bolted to each and **jade chains** slung between them. Between pillars: dark alcoves holding
**decoy sarcophagi** and armour of fallen Bloodspeakers. Low on the pillars, **trap slots**: narrow blade grooves and
pressure plates (decorative; see "Traps" below). Hanging iron lanterns with jade-green flames. Leave clear sky (here:
dark vault) gaps between pillars so the far layer reads through.

**Far layer (slow, `farFollow` ~0.10): the Long Hall.** Seen through the gaps between the pillars: **one very long
hallway running side-on across the whole width of the painting**, in two tiers (a lower gallery at roughly the
fighters' eye line and an upper gallery above it, joined by short stairs). It is the tomb's labyrinth in cross-section,
and it is where the stage's **trap gauntlet** plays (see "The Gauntlet" below). Paint it with the traps visible but
at rest: blade slots in the walls, pendulum blades hanging still from the ceiling, dart holes in rows, fire vents,
spike pits with grates, a raised crushing block. Iron lanterns along both tiers. In the **centre of the lower
gallery**, an arch opens onto the **great sealed door**: a stone face with **four mask-shaped sockets** (the Four
Masks), three empty, one holding a cracked mask that glows faintly red, and a **jade-chained sarcophagus** on a dais in
front of it. Above everything, the cavern ceiling with hanging roots and a single shaft of cold light. Haze in deep
blood red between the tiers.

**Palette.** Cold jade green (wards, lantern flames, the key light) against deep blood red (haze, the door socket,
later the veins). Stone in desaturated grey-green; darks lean maroon, never pure black (house rule: no untextured void).

## Layers and parallax

Follow the existing profile pattern. Starting values, modelled on the indoor/dark stages (`phoenix_temple`,
`kaiu_wall`), to be tuned after layering:

```json
"tomb_of_iuchiban": {
  "seed": <picked seed>,
  "fit": [<from layering>, 0.0],
  "top": 0.54, "bot": -0.56,
  "layers": { "center": 0.50, "floor": 0.435, "middleFollow": 0.45, "farFollow": 0.10 }
}
```

`stage_layers.py` profile: the **skyline** is the top of the pillar colonnade plus the floor below it. The extra
**shapes** are the pillars themselves (opaque) and the **gaps between pillars** (transparent, so the far hall shows
through). Hanging chains belong to the middle layer.

**One extra layer (new): `veins`.** A transparent overlay, the same size as the middle layer, painted (or masked from
a second generation pass) with **glowing red vein patterns** across pillars, floor channels and the jade seal. It is
invisible in phase 1 and driven by an intensity value (see below). If the renderer has no overlay layer yet, add one
emissive layer slot that any stage could use.

## Lighting (`render/src/arenas.rs`)

```rust
a("tomb_of_iuchiban", "Tomb of Iuchiban", 0.0, [0x0c0608, 0x4a0e14], 0x1e0a10, 0xa8ffd8, true, true),
```

Sky gradient: near-black maroon to deep blood red (used as ambient). Fog: dark maroon. **Key light: cold jade**
(`0xa8ffd8`), so fighters are lit green from the wards and rimmed red from the haze. `dark: true, night: true`. The
`ARENAS` array length goes from 10 to 11; the JS front end is frozen (ADR-012), so this stage is Rust-only.

## Ambience

New ambience id **`bloodmist`**: slow red motes rising from the floor channels (like `embers`, but slower, smaller,
deep red, with a slight sideways drift), plus occasional **dust trickles** falling from the ceiling. The jade lantern
flames flicker on a slow noise.

## The Gauntlet (the stage's signature animation, like the Kaiu Wall's war)

The Kaiu Wall has a war raging behind its parapet; the Tomb has **traps going off down the Long Hall**. Build it the
same way: a procedural effect function layered over the **far layer** in the backdrop shader, in the style of
`js/kaiu-siege.js` (`siegeLighting(farUV, time)` added to the far colour). Proposed: `tombGauntlet(farUV, time, wake)`.
(The siege effect has not been ported to the Rust renderer yet either; build one "far-layer effect" hook in the render
crate's backdrop shader and port both through it.)

**What happens.** The traps fire in **chains that run along the hallway**, left to right or right to left, like
something unseen is running the gauntlet and setting them off one after another:

| Trap | Effect (procedural, in far-layer UV space) |
|---|---|
| Wall blades | a thin bright horizontal streak snapping out of a slot and back (0.15 s), with a spark glint |
| Pendulum blades | a short arc of light swinging under a ceiling anchor, 2–3 swings, damping out |
| Dart volley | a row of tiny streaks flying across one section of the gallery, then dust puffs on the far wall |
| Fire vents | a jet of orange-red glow from a floor vent for ~0.6 s, flickering, lighting the nearby wall |
| Crushing block | a dark block drops (a short vertical slide), then a dust burst and a tiny camera-free shake of that area only |
| Spike pit | a row of short bright spikes pops up from a grate, then retracts |

**Rhythm.** Every 6–10 s a **chain** starts at a random point (seeded, deterministic) and travels 20–40% of the hall
at roughly running speed, firing one trap every 0.2–0.4 s, sometimes switching to the upper tier by the stairs. Between
chains, single random traps fire now and then, so the hall never feels dead. Positions are hand-placed: a list of trap
anchors (type + UV position) authored once against the picked painting, the same way the layering tool authors masks.

**Optional runners.** Faint ghost silhouettes (tomb-robbers and Bloodspeakers from centuries past) running the chain:
pale, half-transparent, no faces. A trap fires and the runner breaks into dust and vanishes. Keeps it eerie without
gore. If silhouettes are too costly to do procedurally, skip them: the chain of traps alone already reads as someone
running.

**Fairness and readability.**
- Background only. Nothing ever touches the fighters or the lane.
- Brightness capped so it never competes with the fighters; it sits in the far layer's darker band, like the siege.
- Paused during super freezes and KO slow-motion (time scales with the game, like the siege's `time`).
- Sound: each trap has a quiet, distance-filtered sound (metal snap, whoosh, roar of fire, stone thud), panned by its
  screen position. A full chain should sound like a drumroll down the hall.

**`wake` ties it to the boss fight** (story mode; see the next section): calm in phase 1 (chains every ~10 s), busier in
phase 2 (every ~6 s), and in phase 3 the hall goes wild: chains overlap, the fire vents burn red, and the traps fire in
time with the heartbeat. In versus the gauntlet runs at its phase-1 rate.

## The tomb is alive (story-mode Iuchiban fight only)

Drive one value, `tomb_wake` from 0 to 1, from the boss fight phase (sim state, deterministic):

| Fight phase | `tomb_wake` | What changes |
|---|---|---|
| Phase 1, the masks | 0.0 → 0.2 | Calm. Jade wards glow steady. Faint heartbeat in the music. |
| Phase 2, the mirror | 0.4 | Jade plaques start to **crack** (swap to cracked variants or a crack overlay). Red veins fade in at 40%. Lantern flames shift from green toward red. The mask socket on the far door glows brighter. |
| Phase 3, true form | 0.7 → 1.0 | Veins at full, pulsing with the heartbeat. The middle layer **breathes**: a 1–2% vertical scale pulse at the heartbeat tempo, anchored at the floor line so the lane never moves. Floor channels fill with red light. The far sarcophagus lid slides open. Key light lerps from jade toward red. |
| Victory | → 0 | Everything drains back to jade over 2 s. The plaques stay cracked. |

On a **morph** (any form change), all lanterns gutter for the 30-frame telegraph, matching the mask-crack tell.
Readability rule: the fighters always stay the brightest, clearest thing on screen. Cap the vein and haze brightness
so phase 3 never hides a character.

## Music and sound

Track `tomb_of_iuchiban`: low taiko and a breathy shakuhachi over a **heartbeat** pulse (60 bpm). The heartbeat speeds
up with `tomb_wake` (60 → 90 bpm) and stops dead for one beat on each morph. Room tone: a deep, slow stone
"breathing". Trap sounds: a metallic snap and a stone thunk, kept low in the mix.

## Generation (for `tools/gen_backdrops.py`)

Add to `STAGES`:

```python
"tomb_of_iuchiban": "wide flat level floor of worn grey-green granite slabs with a grid of thin carved channels "
    "filling the lower half of the picture, a large inlaid jade seal circle in the floor, a colonnade of massive square "
    "stone pillars with green jade seal plaques and hanging jade chains, dark alcoves with ancient stone sarcophagi, "
    "iron lanterns with green flames, behind the pillars one very long two-storey stone hallway seen from the side "
    "running across the whole picture, lined with wall blade slots, hanging pendulum blades, rows of dart holes, fire "
    "vents and spike grates, an arch in the middle of the hallway opening onto a giant carved stone door with four "
    "empty mask-shaped sockets and a chained sarcophagus, deep red haze, a thin shaft of pale light from "
    "a crack in the cavern ceiling, cold jade green and deep blood red palette, ominous, sacred, ancient",
```

Extra negatives for this stage: `skulls, gore, blood splatter, corpses, bones on the floor, modern objects,
readable writing`. (Keep it PG-13; the horror is the room, not gore.)

For the **`veins`** overlay, run a second img2img pass on the picked painting at low denoise (~0.35) with the added
prompt "glowing red veins spreading across the stone pillars and floor channels, red light", then subtract the base to
get the glow, or paint the mask by hand in the layering tool. Either way it must line up pixel-for-pixel with the
middle and floor layers.

Optional `[WAN]` clip for story mode: the 5 s transition where the Ryoko Owari arena's walls peel away like lacquer
and reveal the tomb, rendered from the picked tomb painting as the start frame (see `C:\AI\wan-batch\README.md`).

## Build status (2026-12-09, Claude Code)

**Built, ready to import** (same pipeline and file set as the other stages):

| Piece | File | Notes |
|---|---|---|
| Painting | `assets/stages/tomb_of_iuchiban.webp` | seed 555 of 6 (`art/backdrops/tomb_of_iuchiban_{111..666}.png`, sheet `_tomb_of_iuchiban_sheet.png`). Colonnade with 18 dark pillar gaps, central arch with a red-lit door, broad stone floor |
| Depth | `assets/stages/tomb_of_iuchiban_depth.png` | horizon row 0.52, foot line 0.69 |
| Layers | `assets/stages/tomb_of_iuchiban_middle.webp`, `_far.webp` | profile `tomb_of_iuchiban` in `tools/stage_layers.py`: whole painting is the middle layer with the 18 pillar gaps cut as openings (rows 57–97); hall ends and the arch stay solid. Far plate is an inpainted dark blur, on purpose: the gauntlet draws over it |
| `stages.json` | entry `tomb_of_iuchiban` | seed 555, fit [89.28, 0.432], top 0.5702, bot -0.5298, layers center 0.50 / floor 0.4794 / middleFollow 0.45 / farFollow 0.10 |
| Trap gauntlet | `assets/stages/tomb_of_iuchiban_gauntlet.wgsl` | `tomb_gauntlet(far_uv, time, wake) -> vec3<f32>`, add to the far layer colour. 36 anchors (2 per gap), 6 trap types, chains + singles, deterministic, brightness capped. **Validated with naga 31.0.1** (the wgpu version in use). Not yet seen running: tune timing and brightness in the game |

**Not done yet (for the implementer):**

> 2026-12-10 update: item 1 now exists — the native painted backdrop renderer
> (`rust/crates/render/src/backdrop.rs` + `shaders/backdrop.wgsl`) ships as the
> default for **all eleven stages**, with diorama opt-in (`--stage-mode 3d`) and
> automatic fallback; see `rust/docs/stages/painted_backdrops.md`. The far-layer
> effect hook (gauntlet/KAIU_SIEGE over layered parallax) remains JS-only.

1. A backdrop renderer in the Rust render crate, if it isn't there yet (the JS `js/backdrop.js` is the reference), with a far-layer effect hook; include the WGSL above for this stage, and port `js/kaiu-siege.js` through the same hook.
2. `ArenaDef` in `render/src/arenas.rs` (array length 10 → 11):
   `a("tomb_of_iuchiban", "Tomb of Iuchiban", 0.0, [0x0c0608, 0x4a0e14], 0x1e0a10, 0xa8ffd8, true, true),`
   Note: the painting came out less red than planned (teal-grey stone, red light from the ceiling lantern and the
   arch). Compare against the picture and consider a slightly cooler sky.
3. Music: `ARENA_MUSIC` in `crates/audio/src/assets.rs` (also length 10 → 11) needs a `tomb_of_iuchiban` track.
4. `bloodmist` ambience; `tomb_wake` driven from the boss phases; the `veins` overlay (not generated yet; an
   emissive mask can also be procedural in the shader).
5. Stage select entry, locked until a story clear.
6. The painting has no visible upper trap gallery (SDXL ignored that part of the prompt). If the gauntlet reads too
   small through the gaps, the upper red band (rows 0–50) is free for more anchors.

## Checklist

1. Add the prompt, paint 4–8 seeds, pick one (`gen_backdrops.py paint` / `sheet` / `pick`).
2. Author the profile in `stage_layers.py` (pillar shapes, gaps between pillars); generate far, middle, depth.
3. Make the `veins` overlay; check it lines up.
4. Add the `stages.json` entry and the `ArenaDef`; tune parallax against `phoenix_temple` and `kaiu_wall`.
5. Add the `bloodmist` ambience. Build the far-layer effect hook, author the trap anchors, write `tombGauntlet`.
6. Wire `tomb_wake` to the boss fight phases (story mode only).
7. Music track and sounds.
8. Unlock it in versus after a story clear.
9. Playtest for readability in phase 3 at full brightness.
