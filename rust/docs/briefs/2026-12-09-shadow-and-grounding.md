# Fix briefs: contact-shadow smear and arena floor grounding

From Claude Code, 2026-12-09, for the two defects parked in HANDOFF.md. Both root causes are found; each fix
is small. Advice for the implementer; verify with renders before committing.

## 1. "Contact shadows are a stretched smear across the mat"

**Root cause: the key light is behind the fighters, so their shadows fall toward the camera.** The shadow pass
itself (`fit_shadow`, `shadow.wgsl`, `shadow_at`, `contact_shadow`) is correct.

| | Direction toward the light | Shadows fall |
|---|---|---|
| JS reference, `js/arena.js:86`: `sun.position.set(-6, 14, 10)` | (-0.33, 0.78, **+0.55**): up-left, **camera side** | behind the fighters, short and tucked under them |
| Rust, `crates/render/src/arenas.rs:116`: `Vec3::new(-0.65, 0.69, -0.30)` | (-0.65, 0.69, **-0.30**): left, **behind** the fighters | toward the camera, stretched across the visible mat |

`fit_shadow` places the light at `center + key * 40`, so `key_dir` means "toward the light" (same as three.js
`position`). The port flipped z (and strengthened x). Evidence: `scratch/u8app_smoke/fixed.png`, where both
shadows stretch right and toward the camera across the red mat.

**Fix (one line):** `crates/render/src/arenas.rs:116`

```rust
key_dir: Vec3::new(-6.0, 14.0, 10.0).normalize(),   // js/arena.js sun.position: up-left, camera side
```

- This also changes fighter shading (key light now from the front-left, as in the JS game). That is the
  intended look; check that fighters don't come out flatter. If they do, the fallback is to keep `key_dir` for
  shading and pass a separate `shadow_dir` (the JS direction) to both `fit_shadow` calls (`gpu.rs:698` and the test
  at `gpu.rs:951`). The shader reads `light_view_proj`, so shading and shadows can use different directions.
- Tests: `environments_are_finite_and_normalised` only checks unit length and `rim_dir.z < 0`; nothing pins the key
  z. `shadow_fit_contains_both_fighters` uses `env.key_dir` and stays valid.
- Verify: re-render `u8app_smoke` and the `u4-polish` showcase set. Shadows should sit short, behind and under each
  fighter; the contact blob (`CONTACT_RADIUS` 0.82) then reads as the grounding cue.

## 2. "Fighters sit on the sim's ground plane, not the arena's visible floor (up to ~0.19 m)"

**Root cause: `MatchRuntime::new` loads the `ArenaAsset`, hands it to the renderer and drops it**
(`crates/app/src/runtime.rs:133-147`), so nothing at draw time knows the floor height. The showcase
(`render/src/app.rs:60`) and `probe.rs` already seat fighters on `lane_support`; the app doesn't.

**Fix: a precomputed floor profile, applied at draw time only. The sim stays at y = 0.**

1. In `MatchRuntime::new`, while `a: ArenaAsset` is still in scope, sample the floor once
   (`lane_support` walks every triangle, so it is too slow per frame):

   ```rust
   /// Visible floor height along the lane (z = 0), sampled every 0.25 m across the arena.
   struct FloorProfile { x0: f32, step: f32, y: Vec<f32> }
   impl FloorProfile {
       fn sample(a: &ArenaAsset, half: f32) -> FloorProfile {
           let step = 0.25;
           let n = (2.0 * half / step).ceil() as usize + 1;
           let raw: Vec<Option<f32>> = (0..n).map(|i| a.lane_support(-half + i as f32 * step, 0.0)).collect();
           // Fill gaps (None) from the nearest sampled neighbour; all None -> 0.0.
           let y = (0..n).map(|i| {
               (0..n).filter_map(|j| raw[j].map(|y| (i.abs_diff(j), y))).min_by_key(|(d, _)| *d).map_or(0.0, |(_, y)| y)
           }).collect();
           FloorProfile { x0: -half, step, y }
       }
       fn at(&self, x: f32) -> f32 {   // linear interpolation, clamped at the ends
           let f = ((x - self.x0) / self.step).clamp(0.0, (self.y.len() - 1) as f32);
           let i = f.floor() as usize;
           let j = (i + 1).min(self.y.len() - 1);
           self.y[i] + (self.y[j] - self.y[i]) * (f - i as f32)
       }
   }
   ```

   Store it as `floor: Option<FloorProfile>` on `MatchRuntime` (None for no arena or a load error).
2. In `instances()` (`runtime.rs:231`), lift each fighter's transform by the floor under it, in both the
   anim-root branch and the stills branch:

   ```rust
   let lift = self.floor.as_ref().map_or(0.0, |f| f.at(x_world));   // x_world: p.root.position.x or m.f[i].x
   let transform = Mat4::from_translation(Vec3::Y * lift) * transform;
   ```

   Shadows and contact blobs follow automatically: `gpu.rs:695` derives `feet` from the instance transform.
3. Optional: apply the same lift in `frames_of` so the fight camera frames the visible floor; at most 0.19 m, so it
   can wait.
4. Test: turn `print_sim_plane_vs_arena_floor` into an assertion for the runtime's drawn feet: sole height minus
   `lane_support(x)` within ~0.02 m for every arena that has support at x = -2/0/+2.

Why draw-time only: the sim, its parity gates and the AI stay on their abstract plane; the floor is presentation,
like the camera.

## 3. Story text fix (from the user)

Hida Sachiko is about 35 (old for a samurai on the Wall), not fifty-plus. Her reveal line changed in
`docs/story-mode/fighters/sachiko.md`; please mirror it in `crates/story/src/content/sachiko.rs:71`:

```rust
beat(f("sachiko"), "I've been short-lived for thirty-five years! On the Wall, that's ancient. Come and get it!")
```

Sayo is young (Traveler canon: 18; the user recalls nearer 12), so "Auntie" doesn't fit. Changed in
`docs/story-mode/fighters/sayo.md`; please mirror in `crates/story/src/content/sayo.rs`:
- line 55: `"Hold on, boy. Auntie's coming."` → `"Hold on, Kenta. Your big sister's coming."`
- line 79: speaker `npc("Grandson")` → `npc("Kenta")`, text `"Auntie Sayo? Why are you holding a sword?"` →
  `"Sayo-nee? Why are you holding a sword?"`
- prologue: the old woman names him: "My grandson Kenta went to work at that tournament..."

Talk P18 (Rensei x Sayo) gains a closing line (user canon: Sayo's father was a Kakita duelist; she took his sword
from his body). Mirror in `crates/story/src/talks.rs` after Rensei's "I have so many questions..." line:
`Sayo: "He didn't need it anymore."`

## 4. Sayo as a Ronin Duelist (user-approved)

Sayo's moveset already opens with the Ronin Duelist school (236+S "The Wind Technique", rank 1). Rename two moves so
the school reads through (names only; frame data and behaviour unchanged). In the roster data shared by JS and Rust
(`js/roster.js` sayo entry, and wherever the Rust roster/story data mirrors it):
- 623+S counter `wolfsbite` "Wolf's Bite" → **"Taking the Measure"** (rank 2: read the opponent, punish the strike)
- super `dashed` "Dashed upon the Stones" → **"The Final Measure"** (rank 5: exploit every flaw for the finishing blow)
Keep the ids (`wolfsbite`, `dashed`) unless renaming them is free, so saves, sims and tests don't churn.

Story text (already in the docs): P18 gains Rensei "You strike before the duel begins. That isn't iaijutsu." /
Sayo "That's why it works." before her closing line; Sayo's ending gains an optional dock tag (see
`docs/story-mode/fighters/sayo.md`, ending step 4). Mirror both in `crates/story` when convenient.

## 5. Stage look decision (user, 2026-12-09: "quality over speed")

When porting `js/backdrop.js`: **painted 2.5D stages are the default** (as in the JS game, `js/arena.js:6`), and the
Hunyuan3D dioramas stay as an **option** (a CLI/settings switch, the equivalent of `?stage=3d`) and as the **automatic
fallback** when a painted stage fails to load (as `arena.js:80` does). Take the time to match the JS parallax
behaviour closely; the user prefers quality over speed.
