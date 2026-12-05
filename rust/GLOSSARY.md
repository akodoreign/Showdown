# GLOSSARY — original term → meaning → Rust name

Every unit names the same thing the same way. Add entries as units bring new
terms. Original = JS (file:concept); Rust = target name in the port crates.

| Original term | Meaning | Rust name |
| --- | --- | --- |
| fighter (`js/fighter.js` Fighter) | one combatant: hp, rage, state, position | `Fighter` (struct) |
| state (`f.state`) | idle/walk/crouch/attack/blockstun/hitstun/knockdown/getup/... | `State` (enum) |
| move / NORMALS (`js/fighter.js:13`) | normals table: startup/active/recovery/dmg | `Move` + `NORMALS` (const) |
| special / super (`js/roster.js`) | roster move entries with frame fields | `SpecialMove`, `SuperMove` |
| rage (`f.rage`, `f.rageT`) | 0-100 meter; supers consume it; rageT = active timer | `rage: f32`, `rage_t: u32` |
| chip (`game.js:358` hurtRaw max(2, dmg*0.12)) | chip damage on blocked special/super | `chip_damage()` |
| guard / blocking (`fighter.js` blocking(guard)) | high/mid/low guard; crouch = mid+low | `Blocking`, `GuardLevel` |
| hitstun / blockstun / hitstop | reaction frames after hit/block; freeze frames | `Hitstun`, `Blockstun`, `Hitstop` |
| outfit / costume (`selectOutfit`) | wardrobe GLB choice; 'default' = Stock | `Outfit`, `costume` |
| wardrobe catalog (`catalog.json`) | per-fighter costume entries (id, name, file, slots) | `WardrobeCatalog` |
| palette (`f.palette`, 0-3) | color variant per fighter | `palette: u8` |
| arena / stage (`js/arena.js`) | fight stage: art, bounds, home fighter | `Arena` |
| AI style (`ai.js:17`) | per-match CPU personality roll | `AiStyle` (seeded) |
| motion clip (`js/anim/local-motions-pack/`) | retargeted animation clip sets | `MotionClip` |
| rig (`js/showdown-rig.json`) | joint hierarchy + bind poses per fighter | `Rig` |
| dojo / training (`mode: 'training'`) | practice mode: dummy, frame step, overlays | `TrainingMode` |
| arcade road (`main.js arcadeStart`) | 6-stage run + boss | `ArcadeRoad` |
| interlude card (`main.js card/bossIntro/ending`) | SS-style text card over showcase | `Card` |
| showcase (`js/showcase.js`) | menu-screen fighter previews | `Showcase` |
| input intent (`intent.x/y`, commands) | facing-relative movement + command buffer | `Intent`, `CommandReader` |
| train-viz (`js/train-viz.js`) | hitbox/hurtbox overlay + frame step | `TrainViz` |
| match RNG (`js/rng.js` `Rng`) | one seeded mulberry32 stream per match, shared by Match + both AI; `?seed=` session cursor | identical algorithm + call order in the sim crate |

## Naming rules
- JS `Math.random` call sites → explicit `Rng` handle (seeded, mulberry32); never a global.
- JS f64 numbers → `f32` in sim state ONLY where parity tests confirm tolerance 1e-9 (ADR-002); default `f64` for frame-exact math.
- UTF-16 string offsets crossing the bridge → `src/utf16.rs` helpers (kit rule).
- Insertion-ordered JS maps → `indexmap` wherever order reaches output.