# Rust port — handoff

Updated at HEAD `77c1a9c`, branch `Qwen-4-test`. Current state is the
**"State (latest)"** section below; earlier sections are history.

**Release plan (ADR-011):** no interim release. The next GitHub release is the
ADR-004 cutover. The checked list is in MAP.md ("Cutover checklist").

## State

The **simulation core is complete**: U1 (Match/Fighter/input/training/dummy) and
U2 (the CPU opponent, `crates/sim/src/ai.rs`). A CPU-vs-CPU match runs headless
from constructor to match end, bit-exact against the JS game.

- `cargo test --workspace` (run from `rust/`, cargo at `~/.cargo/bin`): 113/113, 0 warnings.
- Strongest gate: `ai_soak_matches_oracle`: 30 full CPU-vs-CPU matches,
  194k frames, hashed every frame, checked every 50 frames.

## Workflow per unit

1. Node probe `rust/tools/probe_*.mjs` runs the real `js/` code and writes JSONL vectors to `crates/sim/tests/`.
2. Port the code, then write a parity gate in `crates/sim/tests/*_parity.rs`.
3. Write a scratch Python re-derivation (`verify_*.py`, not committed) plus a negative control.
4. Append a `CHANGELOG-live.md` entry. The file must stay pure CRLF, so append in Python with byte asserts.
5. Commit with explicit paths. Never stage `rust/target/`, because there is no .gitignore.


## State (2026-12-09 ~06:30)

`cargo test --workspace`: 265 passed / 0 failed / 2 ignored (GPU-only) / 0 warnings.
All pushed on `Qwen-4-test`; HEAD `57d5ded`.

Landed this session: U2 AI (`6021482`), U3b tracks (`accd9ab`), Mixamo 65-bone rigs
(`6ead15e`), U3c scene crate (`369c9d1`), ADR-012 + addendum (`a9dc5b1`, `b905259`),
U3 anim runtime + U4 renderer + U5 audio + U6 input (`8c2b3e7`, `a4ab74e`),
Tomb of Iuchiban stage (`497855b`), U4 polish wave (`7ec69d8`), U7 UI (`850e8a1`),
U8 stubs (`57d5ded`).

In flight (two agents): crates/app = game loop + modes (playable exe, ADR-004 bar);
crates/story = story mode per rust/docs/story-mode/ + rust/MAP-u8-story.md
(Traveler crossover, Iuchiban the Heartless boss).

Remaining after U8: cutover prep (settings/saves polish, Windows x64 packaging,
CI matrix Win/macOS/Linux, QA tools per ADR-003), then the GitHub release with a
binary asset. JS v0.91.2 stays as-is; js/ is reference only (ADR-012).

## State (2026-12-09 20:00)

`cargo test --workspace`: **312 passed / 0 failed / 2 ignored (GPU-only) / 0 warnings**
(verified by the parent, not taken on report). Branch `Qwen-4-test`, HEAD `0d1b5fd`.

Landed since the last entry:
- **U8 story crate** (`e5793fd`, 26 files / ~4.6k lines): ten traveler chapters, all 20
  match talks verbatim, 10 fixed brackets, Iuchiban the Heartless as data + a
  deterministic zero-RNG `PhaseMachine` (shared 1600 HP pool, reverse-defeat face cycle,
  mirror phase at <=60%, true form at <=30%, 30-frame telegraph with clean-state gating
  so a def swap can never land mid-combo), Wan 2.2 shot lists as DATA (unrendered),
  ADR-006 fresh-save progress, and a one-call `validate_all()` against real repo assets.
  Mitsue carries the true ending and the last word; Yosai the bad ending.
- **CI matrix** (`0d1b5fd`): `.github/workflows/rust-port.yml` — test on Win/macOS/Linux
  with a zero-compiler-diagnostics gate, plus a Windows x64 release artifact job gated on
  `crates/app/src/main.rs` existing. First run queued; adapter-less runners stay green
  because GPU tests are `#[ignore]`d.

Landed: **crates/app** (`rokugan-app`) — the port is now a playable executable.

- 21 app tests; suite **335 passed / 0 failed / 2 ignored / 0 warnings** (verified by the
  parent: test log, release build, smoke PNG, windowed run at 59.8 fps / 300 ticks in
  5.04 s). `cargo run -p rokugan-app --release` opens a window; `--smoke-frames N
  --png out.png` runs headless; `--window-secs N` for timed runs.
- **Floating-fighters bug found and fixed.** The first smoke PNG showed both fighters
  ~1 m above the mat. Cause: `AnimationController` already folds the rig's feet offset
  into `PoseFrame::root.position` (`fy - lowest_skinned_y`, else `fy - floor`), and the
  app then passed that root through `FighterAsset::placement_with_yaw`, which subtracts
  `feet_y` a *second* time. Foot-origin rigs hid it (akuro `feet_y = 0.0`); hip-origin
  rigs floated (natsuko `feet_y = -0.9644`). Fix: new
  `FighterAsset::placement_from_anim_root` (no re-compensation), used by
  `MatchRuntime::instances`. Gated by `crates/app/tests/grounding.rs`, which prints the
  old error next to the new one: hip-origin rigs went from 0.83-0.99 m off the ground
  plane to <= 4.7 cm; foot-origin rigs unchanged. Vision-checked the re-rendered PNG:
  both fighters now stand on the mat.

In flight (one agent, earlier attempt): **crates/app** = game loop + modes -> playable exe (ADR-004 bar).
The first attempt spent its whole iteration budget on API reconnaissance and wrote no
code; it left verified dumps in
`%LOCALAPPDATA%\hermes\cache\scratch\u8-app\cheatsheet.txt`, and the re-dispatch reads
that first and writes code within ~8 calls. Lesson recorded: give app-scale tasks a
write-first brief, not a recon brief.

Remaining after U8: cutover prep (Windows x64 packaging, QA tools per ADR-003; the CI
matrix is now in place), then the GitHub release with a binary asset. JS v0.91.2 stays
as-is; js/ is reference only (ADR-012).

Story-side open items for the app unit:
- Talk gestures (bow/shrug/laugh/facepalm/drink/nod/idle_talk) are not in the anim crate;
  stage them as neutral until then.
- Iuchiban is boss-only data, not a sim fighter: the actual per-frame def/moveset/model
  swap at `MorphComplete` is app+sim integration work (the machine emits the events).
- Wan clips are unrendered by instruction (GPU is shared); start frames are candidates in
  `image_todo` and need batch approval.

Known open items:
- **Contact shadows are wrong in the app render**: a stretched horizontal smear lies
  across the mat instead of a shadow seated under each fighter. Present in the pre-fix
  PNG too, so it is not a regression from the grounding fix — needs its own pass on
  `fit_shadow`/contact placement in `crates/render/src/gpu.rs`.
- **Sim ground plane vs arena floor**: fighters are seated on the sim's abstract plane
  (y=0), not each arena's visible floor. `lane_support` varies by up to ~0.19 m
  (kakita_garden -0.19, dragon_monastery +0.07/-0.05, scorpion_rooftops +0.06..+0.08).
  Closing this means threading the loaded `ArenaAsset` through `MatchRuntime`. The
  report-only test `print_sim_plane_vs_arena_floor` prints the current table.
- Linux CI needs `libdbus-1-dev` (added to the workflow): `libdbus-sys` panics in its
  build script without `dbus-1.pc`. Windows and macOS passed on the first run.
- Audio has had no ears pass (structural checks only) — needs listening on the dev box.
- Renderer: grounding verified at showcase positions only; lane probes still find gaps
  away from spawns on some dioramas; shrine interior reads as a blank plane in one shot.
- Wardrobe picks emit outfit IDs but do not equip/preview meshes (U8/app owns equipping).
- 23 orphan .ogg files in assets/sfx unreferenced by sfx.json — content question.
- Motion-pack clips still name old body sha256; roster-receipt keeps previous_glb_sha256
  for compatibility.

## State (2026-12-10 ~03:00 — HEAD `f6a986c`)

Suite **363 passed / 0 failed / 5 ignored (GPU-only) / 0 warnings** (parent-verified at
`f6a986c`). CI green on Windows/macOS/Linux. Nothing published.

Landed this session, each verified by the parent before commit:
- **Story wired into the app** (`a2acbc1`): traveler tournament runs with match talks,
  stolen/mirror forms, Tomb rendering in smoke; ten chapter flows tested headlessly.
- **Iuchiban true-form combat** (`0136f98`): phase-3 rotation steals all seven eliminated
  fighters' signatures in bracket order (advances only when a move starts); Heartless
  Grasp (grab steals Rage), Blood Script (low traveling projectile), Box of Faces (full
  Rage, three timed strikes); shared HP/rage/position and the 30-tick tell / 10-tick
  lockout preserved.
- **Native Windows x64 packager** (`8f8b276`, `rust/tools/`): pinned Git export -> locked
  offline build, static CRT, audited allowlist; candidates verified extracted at
  `a2acbc1`, `6e786cf` and `9ed1754` (ZIPs stay in scratch, unpublished).
- **Floor + cast-shadow fixes** (`6e786cf`): draw-time floor following per arena terrain
  (sim plane untouched; 26 supported samples within 2 mm) and an upstage-facing key light
  — longest near-floor dark runs 208->27 px Kaiu Wall, 338->55 Kakita Garden, 113->0
  Phoenix Temple. Resolves the two old open items (shadow smear, sim-plane grounding);
  re-confirmed by vision after the Basalt image-table fix.
- **User canon mirrored** (`38a303f`): Sachiko "thirty-five years", Sayo/Kenta/Sayo-nee
  beats, P18 iaijutsu exchange; Sayo move display names Taking the Measure / The Final
  Measure with ids `wolfsbite`/`dashed` unchanged.
- **Dedicated true-form rig** (`d4fa67c`): `art/True3d/bosses/iuchiban/true-form.glb`
  (2.153 m, 65 joints; authoring script + PROVENANCE committed; GLB is the only
  allowlisted art). Native GPU fixture on RTX 5070/Vulkan verified mirror -> tell (tick
  32) -> true form exactly at tick 62 with no validation errors, and GLB-removal fallback
  keeps the tinted mirror while combat still enters true form. Evidence:
  `C:/Users/akodo/Showdown-QA/iuchiban-tomb-d4fa67c/TOMB-GPU-QA.md`.
- **Painted Tomb backdrop** (`7872af6`): calibrated panorama + linear inverse-depth
  parallax; only the shadow-receiving 3D floor writes depth; missing/corrupt art falls
  back to the diorama. Headless smoke at `7872af6` vision-confirmed: painted panorama,
  grounded fighters, no hard seam; minor notes (one-side shadow smear on a kick pose,
  slight banding in the red glow).
- **Native story-window QA** (scripted OS input, not human play) at `6e786cf`: title ->
  Story Mode -> Natsuko -> prologue -> bracket -> QF vs Mitsue -> pause/resume -> loss ->
  retry with "Previously seen" and a full reset; WASAPI loopback recorded nonzero audio
  (-24.3 dBFS mean) but nobody has listened. Evidence:
  `scratch/showdown-native-story-6e786cf/STORY-WINDOW-QA.md`.
- **Tomb QA triage** (`1591f35`): final-tell camera is now a rigid eye+target truck (both
  heads stay in frame; previously the axis tilted toward the boss's feet and heads
  projected off-screen at peak kick); `instances()` clamps against the full posed-mesh
  extent gated at 2 cm so fall-flat knockdowns seat on the painted floor (Grasp min_y
  -0.985 -> -0.0000) while grounding's 2 mm probe contract holds; the d4fa67c "seam" was
  pixel-diffed to <=0.9 row-mean delta at HEAD (already fixed by `7872af6`; the soft line
  is authored mural content). New reusable harness `rust/crates/app/src/tomb_qa.rs`
  (ignored GPU test) drives all six QA contact frames through production BossBout +
  MatchRuntime + headless renderer into `TOMB_QA_DIR`. Evidence:
  `C:/Users/akodo/Showdown-QA/tomb-triage-9ed1754/{before,after}`.
- **Stage-look decision recorded** (`1917cd9`, brief section 5): painted 2.5D stages are
  the native default; Hunyuan3D dioramas stay as an opt-in switch (JS `?stage=3d`
  equivalent) and the automatic fallback when painted art fails to load. User: "quality
  over speed".
- **Scripted-input STORY VICTORY secured** on a pinned export of `9ed1754` (shipped
  `--difficulty 1`, PostMessage WM_KEYDOWN/UP only, zero state injection): three
  vision-verified KO wins — QF Hiruma Natsuko def. Shosuro Mitsue [2,0], Hida Sachiko def.
  Togashi Yosai [2,0], Hida Sachiko def. Akodo Shizue [2,1] after a real loss + retry of
  the same bout — plus five "Try again?" screens; the isolated save's `dialogue_seen` grew
  to 10 entries (natsuko.* and sachiko.* beats); steady 60.0 fps over 73,208 frames /
  1,221 s with a clean exit. Parent vision-checked the victory screen itself. Evidence:
  `scratch/showdown-native-story-victory-9ed1754/REPORT-v5.md`. Harness caveat: tracker KO
  labels misfired twice; all claims rest on vision-verified screens.
- **Painted backdrops for every stage** (`f6a986c`): the depth-parallax path now backs all
  eleven native stages by default, with a `--stage-mode 3d` opt-in persisted in saves and
  automatic per-stage diorama fallback when either half of a painted set fails to load
  (missing/corrupt verified e2e with logged demotion). Reprojection constants match the
  frozen JS depth-map mode exactly; a new test holds the 2 mm grounding contract on
  painted paths; the allowlist admits `_depth.png` and `audit_runtime` requires both
  halves. Evidence `scratch/showdown_painted/` (11 painted + 11 diorama smoke PNGs,
  CPU/GPU witnesses); parent re-ran suite, GPU depth witnesses, packaging tests 5/5 and
  vision spot-checks (unicorn_steppe weakest art, squid_shrine). Doc:
  `rust/docs/stages/painted_backdrops.md`.

Open (release gates):
- Late bracket bouts, Tomb morph through normal input, and ending/credits/unlock screens
  are NOT reached by scripted play (late-run CPU bouts defeated the d+j/l/i pressure cycle
  within the retry cap; save shows `completed_runs: []`, all unlocks false). The difficulty-0
  probe stopped before launch: AI maps 0 to tier 2; tier 1 is already the shipped minimum.
  Hands-on play at tier 1 remains the normal-input gate; headless story-flow tests cover
  logic separately. Audio still needs a listening pass.
- Fixture QA visual notes triaged (`1591f35`; evidence
  `C:/Users/akodo/Showdown-QA/tomb-triage-9ed1754/{before,after}`): the backdrop seam
  was already fixed at HEAD by `7872af6` (pixel diff of the reproduced rows); the tell
  camera push is now a rigid eye+target truck so both heads stay in frame (after-capture
  vision-confirmed); the Grasp floor-sink is fixed by clamping `instances()` against the
  full posed-mesh extent gated at 2 cm (min_y -0.985 -> -0.0000; grounding's 2 mm probe
  contract preserved). Reusable harness: `rust/crates/app/src/tomb_qa.rs` (ignored GPU
  test, drives the six QA frames through production code into `TOMB_QA_DIR`). Diagnosed,
  not fixed: Blood Script's projectile is sim-confirmed at the capture tick but has **zero
  native draw path** (`FrameScene` carries no projectile channel) — feature gap against
  the `docs/story-mode/02-iuchiban.md:56` spec, backlog. The true-form hand needle was
  traced to rigid finger stations under extreme donor curls. The rebuilt asset blends
  adjacent knuckles: the exact CPU reproduction drops from 15 flagged triangles to 0.
  The six-marker GPU fixture passes; close-up visual review remains open. No runtime
  finger clamp was added.
- Final ZIP rebuild at the final SHA + extended extracted verification, then release per
  ADR-011; interactive story and audio sign-off remain hold gates.
- Painted-stage residual gaps are parked in `rust/docs/stages/painted_backdrops.md`: JS
  layered far/middle parallax mode and load-time depth smoothing (JS-side features), the
  dragon_monastery apron-table mismatch, and unicorn_steppe's weak CPU-depth percentiles
  (strong GPU pan response) flagged for art review.
- Older open items: wardrobe equipping/preview, 23 orphan .ogg files, motion-pack stale
  body shas, shrine interior reads as a blank plane in one shot.

## State (2026-12-10 ~08:05 — HEAD `f8c9dec`)

Suite **386 passed / 0 failed / 6 ignored (GPU-only) / 0 warnings** (parent-verified at
`f8c9dec`). Packaging unittests green. Everything pushed on `Qwen-4-test`. Nothing published.

Landed since `f6a986c`, each parent-verified before commit:
- **Iuchiban finger-weight blend** (`d46135c`) + fixture QA re-run at HEAD:
  `tomb_fixture_gpu_qa_markers` passes; grounding holds (min_y -0.0001 on every frame). The
  close-up hand review is done (evidence crops
  `scratch/showdown-farfx-f8c9dec/qa-hands/`): gross spikes/pinching are gone; only thin
  residual needle slivers remain at the fingertips of extended hands in dark light. The
  optional 60-degree relative knuckle clamp in `boss_visual.rs` is deferred as a user
  decision — low severity at gameplay distance.
- **Sayo's optional dock ending beat** (`ae1a838`).
- **Layered backdrops preferred over the depth fallback** (`46a345f`): stage resolution is
  now layered -> calibrated depth -> diorama (explicit `--stage-mode 3d` still wins),
  mirroring js/backdrop.js:64-77, with a per-stage FarSlot extension point for far-layer
  effects; the packaging allowlist admits `_far.webp`/`_middle.webp`.
- **Dragon apron + opt-in depth smoothing** (`5e6f595`): the frozen JS `APRON` table is
  mirrored on the depth tier only (dragon_monastery [1.6, 2.4]; every other stage keeps the
  native [0, 2.6] fold and 0.60 darkening), and load-time depth smoothing lands as an
  R16Float path behind `ROKUGAN_SMOOTH_PAINTED_DEPTH=1`. Tomb witness gate: archived ==
  fresh pin == patched-off exactly; the candidate moves only top-third scenery (88,433 px,
  max delta 39) with zero near-floor change and identical alpha; vision found no
  halo/banding/seam/warp; inverted-depth witnesses pass in both modes. A portrait probe
  (720x1280) proved the apron fold fires confined to the front-floor band (92,695 px at
  y>=1151) when the camera sees floor in front of the painting's bottom edge — the default
  16:9 framing never reaches over>0, so its zero diff is correct JS parity.
- **Set-pieces phase 1** (`c88de22`, `08aff89`): deterministic fight-hook bus
  (round_start / super_flash / big_hit / ko / round_index), pause-aware presentation clock
  and round-based time-of-day state; generated steppe art committed (Persimmon + oni-hand
  meshes, Wan grass/hawk/cloud-camp loops, manifest); `rust/docs/stages/set_pieces.md` is
  now tracked. Pilot placement is an in-flight lane (below).
- **Kaiu/Tomb far-layer effects** (`f8c9dec`): CPU-side deterministic schedules
  (`render/src/backdrop/far_effects.rs`) drive the layered far hook through a packed tail on
  the existing group-1/binding-3 uniform. Tomb: 36 trap anchors, six shapes, wrapping
  chains; Kaiu: parity against frozen js/kaiu-siege.js (ash fields, fire-stone arcs,
  13-arrow volleys, jade flashes). Story wake latches 0 / 0.4 / 1 per boss phase; all
  schedules hold through freeze/hitstop/KO slow and never advance from render calls.
  Additive light is capped (+0.12 linear RGB Kaiu; Tomb 0.154-0.224 pre-grade). A/B witness
  vs `08aff89`: the kakita_garden control is pixel-identical (0/921600 changed), Kaiu
  animates across ticks (3.5-7.4% of pixels, max delta <=92), and the Tomb fires sparse
  event flashes plus a soft right-margin glow with no artifact edges (the baseline has zero
  warm light there). Still-frame gate passed; the motion playback review is the human gate.
  Evidence: `scratch/showdown-farfx-f8c9dec/`, A/B baseline `scratch/showdown-farfx-ab/`.

In flight (three delegated lanes, external archives of `f8c9dec`, patch+HANDOFF
deliverables; the lead merges after review): Blood Script projectile draw path — the fixture
trace confirms the sim spawns the projectile with full state at tick 763, so the gap is
render-only; Unicorn Steppe pilot placement (Persimmon + Wan cards on `unicorn_steppe` via
the phase-1 bus); mode-parity audit + attract tour (or training hitbox draw).

Open (release gates):
- Human gates unchanged: hands-on play at tier 1 through the ending/credits/unlocks, the
  audio ears pass, and the far-effects motion playback review. Blood Script protrusion
  re-check follows its lane merge.
- Final ZIP rebuild at the final SHA + extended extracted verification, then release per
  ADR-011.
- Painted-stage residual gaps: the JS layered mode, depth smoothing and apron table are now
  closed (`46a345f`, `5e6f595`); unicorn_steppe's weak CPU-depth percentiles still await art
  review (the steppe pilot placement will exercise it).
- Older open items: wardrobe equipping/preview, 23 orphan .ogg files, motion-pack stale
  body shas, shrine interior reads as a blank plane in one shot.

## State (2026-12-10 ~09:20 — HEAD `58a69b2`)

Suite **405 passed / 0 failed / 6 ignored (GPU-only) / 0 warnings** (parent-verified at each
merge: 391 -> 397 -> 405). Packaging unittests 8/8. Everything pushed on `Qwen-4-test`
(origin verified via ls-remote at `58a69b2`). Nothing published.

Landed since `f8c9dec` — three delegated lanes from external archives, applied with --reject +
hand-porting where seams conflicted:
- **Native attract tour** (`5e629fb`): idle-entered (900 quiet main-menu ticks) or via the
  explicit Attract menu item; seeded CPU-vs-CPU demo loop over ten frozen-JS pairs / fifteen
  fighters and ten stock arenas, seed 5000+counter, first-to-two Master CPUs, 60 s timer,
  12,000-tick cap; any input returns to title and re-arms the idle clock. A windowless test
  runs a real bout to completion (rollover, dismissal, manual re-entry). The live-window check
  is deferred to the human-gate session. The shipped mode audit: versus / CPU / Training /
  story playable at `f8c9dec`; the Road of Blades ladder was the last gap (lane dispatched).
- **Blood Script draw path** (`8de0605`): low red projectile with pulsing halo, kanji streak and
  fading motes; the sim projectile snapshot advances only on non-held ticks, so it holds through
  super freeze, hitstop and KO slow-motion; presentation jitter is deterministic. GPU witness:
  Tomb fixture rerun — 9/10 frames pixel-identical to `f8c9dec`, only `05_blood_script` changed
  (30,851 px, max delta 151, bbox inside the projectile region); vision confirms the crimson
  core/halo/streak/glyphs composite behind fighter legs with no occluder artifacts. Trace: cast
  at tick 763, done at 884, markers all.
- **Unicorn Steppe pilot** (`58a69b2`): phase-1 bus on `unicorn_steppe` only when the stage
  resolves Layered. Persimmon (no horn) grazes outside the lane cut (CPU mesh sweep: 0.318 m
  clearance), 23-tick ear flick on big hits, head lift + canter-out after KO slow leaving the
  baked fruit; three Wan cards animate on the pause-aware clock with manifest-verified SHAs;
  round time-of-day tints key/fog and the painted plate. Draw corridor ordered layered -> steppe
  -> arena (non-painted) -> blood script -> fighters. GPU witness: Persimmon graze/reset/canter-off
  and cards verified in captures; Kaiu/Kakita controls pixel-identical to `f8c9dec` at tick 240;
  the round-3 tint is subtle numerically (sky mean delta ~ -3 RGB vs tick 60). **User sign-off
  pending before rollout to other stages.**

Witness note — late-tick smoke PNGs can show missing fighters, and that is a pre-existing harness
artifact, not a regression: `run_smoke` builds its PNG after exactly one `update_camera(aspect,
1/60)` call, but `FightCamera` smooths exponentially from the intro framing, so long CPU-vs-CPU
bouts wander fighters out of frame (natsuko,sayo @ kakita seed 7: both visible at tick 240, one
clipped ~400-500, zero from ~970; round-intro resets re-show; identical in `--stage-mode 3d`,
ruling out backdrop depth). Neutrality proof: a pre-merge `8de0605` export reproduces the merged
captures byte-for-byte — sha256 prefix `78173315` at tick 240 and `239a4e9f` at ticks 980/984,
zero changed pixels. The camera warm-up fix is a dispatched wave-2 lane.

In flight (wave-2 delegated lanes on `58a69b2`, external archives, patch+HANDOFF deliverables;
the lead merges after review): smoke-camera warm-up (sol); Training hitbox debug draw mirroring
js/train-viz.js (sol); Road of Blades arcade ladder (astra).

Open (release gates):
- Human gates: Steppe pilot sign-off; hands-on play at tier 1 through the ending/credits/unlocks;
  the audio ears pass; far-effects motion playback review; attract-tour live-window check.
  Optional: hand knuckle clamp decision (`hand-clamp-optional`).
- Final ZIP rebuild at the final SHA + extended extracted verification, then release per ADR-011.
- unicorn_steppe's weak CPU-depth percentiles still await art review (the pilot exercises it).
- Older open items: wardrobe equipping/preview, 23 orphan .ogg files, motion-pack stale body shas,
  shrine interior reads as a blank plane in one shot.

## State (2026-12-10 ~09:35 — HEAD `a85e1e0`)

Suite **417 passed / 0 failed / 6 ignored (GPU-only) / 0 warnings** (trajectory across the
wave: 405 -> 406 -> 413 -> 417, parent-verified at each merge). Packaging unittests green.
Everything pushed on `Qwen-4-test`. Nothing published. **The mode-parity audit is fully
closed**: versus, versus CPU, Training (+ hitbox overlay), attract tour, Tournament of Masks
story and the Road of Blades ladder are all native now.

Landed since `58a69b2` — wave-2 delegated lanes (external archives of `58a69b2`), merged in order:
- **Smoke-capture camera convergence** (`b76ee2f`): `run_smoke` built its PNG after exactly one
  `update_camera` call while FightCamera smooths exponentially, so long CPU-vs-CPU bouts left
  fighters wandering out of an un-converged intro framing. `MatchRuntime::smoke_camera` now
  solves the existing arena-clamped framing directly at the final `fighter_frames()` and renderer
  aspect — the fixed point of smoothing — with no extra sim/anim ticks or RNG. GPU witness:
  kakita@980 (natsuko,sayo seed 7 — previously ZERO fighters visible) composes both head-to-toe;
  @240 is a normal centered two-shot; steppe@5985 stays byte-identical, proving the render path
  itself is untouched. The full-frame pixel deltas at the kakita ticks (93-96%) are the intended
  re-framing, not renderer drift.
- **Training hitbox overlay** (`21147a2` + `83dc0e6`): G / the Hitboxes button now draw the sim's
  boxes per js/train-viz.js parity — closed cyan hurtboxes (#39d7ff), red active-hitbox outlines
  (#ff3355), opacity 0.95, no depth or tone mapping, sampled after fixed ticks; additive
  `render_with_wire_overlay` + CPU clip-space line-list builder (lazy pipeline, zero work on empty
  input) and a read-only `MatchRuntime::training_boxes`. Commit-order note: the first commit
  accidentally staged only `lib.rs` (hidden pathspec failure), briefly leaving origin
  non-compiling; repaired forward with the module-complete `83dc0e6` instead of force-pushing.
- **Road of Blades arcade ladder** (`a85e1e0`): title -> one traveler, six distinct installed
  regulars drawn without replacement on a dedicated Mulberry32 session stream (seeded replays),
  Akuro final on Plains of Thunder (Katsuo fallback when P1 is Akuro), home stages for bouts 1-6,
  difficulty base+1 capped at 4 for stages 6-7, win-only progression, unlimited continues against
  the same opponent, boss-intro and traveler-ending cards with explicit acknowledgment, and no
  persistence or story-unlock writes. Also fixes a real determinism defect: the audio engine's
  Instant-based prior-voice deadline survived `reseed`, so a previous bout's voice cooldown changed
  the next intro's duration (same seed: 1113 vs 1038 ticks); `reset_bout_voices` clears that state
  at Road launches only, leaving sim and other modes unchanged.

Open (release gates):
- Human gates: hands-on play at tier 1 through the ending/credits/unlocks; the audio ears pass;
  far-effects motion playback review; live-window checks for the attract tour, Road ladder cards
  and Training overlay visuals; Steppe pilot motion verification (rollout is gated on it).
- Final ZIP rebuild at the final SHA + extended extracted verification, then release per ADR-011.
- Older open items: wardrobe equipping/preview (lane being dispatched), orphan .ogg inventory +
  motion-pack stale body shas (audit lane), the shrine interior blank-plane shot, and
  unicorn_steppe's weak CPU-depth percentiles awaiting art review.

## State (2026-12-10 ~10:30 — HEAD `7462007`)

Suite **427 passed / 0 failed / 6 ignored (GPU-only) / 0 warnings** (wave-3 trajectory:
417 -> 422 (traincli) -> 427 (wardrobe), parent-verified at each merge; both lane pins also
measured 422/0/6/0 in their own exports). Everything pushed on `Qwen-4-test`
(`cd584be -> 291582a -> 7462007`, origin ls-remote verified). Nothing published.

- **traincli (astra, `291582a`)**: `--training on|off` through cli.rs / headless.rs / game.rs —
  native smoke and windowed launch can select Basic Training; default/omitted is
  byte-identical to the previous behavior; the Training smoke receipt prints its overlay-box
  count (two boxes of valid extents at 120 and 600 ticks, seed-stable repeats); invalid values
  exit 2 naming the value. Closes no mode gap by itself but makes Training reachable from CLI
  receipts for QA.
- **wardrobe (sol, `7462007`)**: Title > Wardrobe — all 15 fighters x 4 catalogued looks with
  static CPU bind-pose textured previews; per-player-slot picks are session-local and flow
  through `MatchSetup.outfits` into Versus/CPU/Training (Road/Story/Tour keep their own picks);
  unknown, foreign-fighter, missing or structurally incompatible packages fall back to Stock
  with all-or-nothing mounting. All 60 garment GLBs (143.8 MB, exact catalog sha matches)
  verified mounted on the stock rig; a 600-tick seeded stock-vs-dressed replay matched sim state
  and RNG. Closes the wardrobe item from the section above. **Packager note**: the Windows ZIP
  still excludes outfit GLBs (catalog ships), so packaged builds fall back to Stock — a
  packopts lane (`deleg_1faaea78`, base `cd584be`) is measuring bundle-all / curated-subset /
  keep-excluded behind a default-OFF opt-in plus packaging tests; the release owner decides.
- **hygiene audit (sol, report-only — no patch by design)**: of 813 tracked .ogg files, 7 of the
  23 historical suspects are Rust-referenced (`Sfx::EXTRA`) and stay; 16 are runtime orphans
  (buff/heal/shout/special takes) that the packager still ships — 257 KB, prune-or-keep deferred
  to release prep. Motion pack: all 1,005 clip `targetSha256` values match the v0.91.2 mesh bytes
  and each receipt's `previous_glb_sha256`, so zero stale under the native verifier's policy;
  relabeling to current-body hashes would falsify bake provenance and fail `motion_policy()`.
  Native/legacy-JS acceptance policies differ (`anim/library.rs` accepts Previous, js only
  glb_sha256) — documented, no change. Evidence: scratch/showdown-hygiene/REPORT.md (1,950 lines)
  + evidence/*.csv. Closes the .ogg/motion-sha item from the section above.

Open after wave 3: GPU visual check of wardrobe previews and equipped looks in a live window
(rides the human-gate session with farfx playback review, Steppe motion, Road and Training
overlay); shrine interior blank-plane shot; unicorn_steppe weak CPU-depth percentiles; the ZIP
outfit-GLB decision; all standing human gates (story-win audio ears pass, ending/credits/Tomb
morph via normal input, set-piece rollout).

## Workflow (unchanged)

Per unit: implement -> `cargo test --workspace` from rust/ (log to file, check EXIT +
warning count) -> append CHANGELOG-live.md through Python with CRLF-purity asserts
(currently 80 CRLF lines) -> commit explicit paths (never `git add -A`; rust/target is
gitignored now) -> push with GIT_TERMINAL_PROMPT=0. Subagents never commit; the parent
reviews and commits. Do not pin subagents to Opus (`option: deep`) — the user is out of
Anthropic tokens; default route only.
## State (2026-12-10 wave-4 — HEAD `014b813`)

Wave-4 merge close-out (2026-12-10): packopts + wardrobe secondary motion + Story endgame; witness green; docs current.

- **`b0623b9` packager `--outfits off|default|all`** (sol lane deleg_1faaea78). Default-OFF: omitting the flag keeps the payload byte-identical to pre-packopts. Measured ZIP deltas over the 217,089,002 B asset-only baseline: default (first look per fighter, 15 GLBs) +31,671,146 B (+14.59%); all (60 GLBs) +106,851,570 B (+49.22%). catalog.json always ships; membership derived from the v1 catalog. Packaging tests 12/12 offline. Bundle policy stays a release-owner decision (ask at the release gate).
- **`590f7e0` wardrobe secondary motion** (sol lane deleg_1f6d1b8e task-0). Frozen-JS oracle audit (v0.91.2 mount path, all 60 packages ticked) proved only **12 looks have runtime cloth motion**; the legacy skirt/kusazuri/sleeve/collar solvers are never invoked on native wardrobe mounts — the other 48 are authored skin-only in BOTH engines. Ported the shoulder-fall spring: pre-skin position morph, per-actor state off the posed Neck and match phase frame, one prepared vertex buffer shared by main+shadow passes; fail-closed to skinning for unsupported cuts. CPU fit matches JS movable-vertex counts for every look (23,415 vertices total; travel delta < 5e-6 m). Sim/RNG/Stock untouched; suite 431/0/6/0. Dynamic-look GPU silhouette/shadow check rides the human-gate session.
- **`014b813` Story endgame reachability** (astra lane deleg_1f6d1b8e task-1). Diagnosis: HARNESS GAP, not a flow bug — the old scripted window run lost bouts out before winning any bracket, and Story routes a finished match to Results during redraw so tick-only drivers stalled in Match. The fix extracts the pre-existing results block as `GameApp::resolve_results` (production call site unchanged) and adds one continuous CPU tier-1 regression: fresh save, real key map, Mitsue wins QF/SF/final 2–0 (3141/3374/3110 ticks) + Tomb 1–0 (2628 ticks), asserts the 30-tick Mirror→True Form morph and MorphComplete, reaches the Traveler ending card and credits, then verifies persisted unlocks via an independent SaveFile reload. Two independent runs identical; suite 432/0/6/0. The lane HANDOFF (scratch/showdown-storyend/HANDOFF.md) carries the exact physical-window capture script for the human-gate session (fresh empty LOCALAPPDATA, `--difficulty 1 --seed 7`, Mitsue TRUE ENDING route, S/D/J recipe, per-beat capture points). Pre-closes the story-win-audio verification half; ears stay human.
- **Wave-4 GPU witness GREEN at `014b813`**: kakita@240 / kakita@980 / unicorn_steppe@5985 all byte-identical to the wave-2/3 baselines (sha 15e931b3…, 09e0aed6…, d7a46365…; identical sizes) and every smoke receipt matches. The warbdyn render-path rework and the storyend extraction are render- and sim-neutral for Stock on both the kakita_garden and the Steppe set-piece stage. Evidence: scratch/showdown-merge/wave4-witness/.
- Suite trajectory 427 → 431 → 432 with zero warnings at every gate; packaging tests 12/12. CI: remaining "failures" classified as macOS runner capacity/cancellation (docs d66eeb2 macos job cancelled, ubuntu+windows green; wardrobe run fully green incl macOS); runner backlog congested — re-check at the final SHA per the release-gate rule.
- In flight: pkg-smoke lane (deleg_842403c3) verifying an extracted `--outfits all` ZIP (catalog membership + hashes vs source; native wardrobe load from the packaged root).
- Open human gates unchanged: live-window motion review (Steppe, far effects, attract, Road, Training overlay, wardrobe previews + dynamic looks), audio ears pass, physical-window Story endgame capture per 014b813 lane HANDOFF, outfit-bundle decision at the release gate.

## State (2026-12-10 ~20:30 — HEAD `8a295c2` + parity docs)

Fight-parity wave closed 2026-12-10 ~20:45 CST. Suite trajectory since the last docs pass:
441 (`8efa76c`) → 449 (`ea3b1eb`) → 451 (`18a42c4`) → 454 (`b0851f3`) → 457 (`94bd582`) →
463 (`53d6f8f`) → 469 (`1e20a1a` + `34b0fdf`, one combined gate) → **478 passed / 0 failed /
6 ignored / 0 warnings** (`891df98` + `8a295c2`; gate log `scratch/showdown-merge/blockgait-uiwave2-suite.log`,
prediction written before the run, aggregate matched exactly).

- `8efa76c` scene player merged (staged story presenter; visual-novel fallback kept for no-GPU/skip). Candidate ZIP v2 sits at this SHA — STALE for parity testing, rebuild owed at the final SHA.
- `ea3b1eb` native `--preview <fighter> <clip> --facing left|right --frames N --png-dir …` mode + parity phase 1: JS answer-key gallery (1,596 strips from unmodified v0.91.2), native capture set (450 strips), 453 paired sheets, and board triage of the 91-wrong clusters (`scratch/showdown-board-triage/`).
- `18a42c4` hit routing: heavy → #10024 big-side-hit, low → #10021 kick-to-groin, light → #10005 reaction (frozen donors).
- `b0851f3` facing / idle base: the global-yaw premise was refuted by measurement; neutral-pose composition repaired. Chest bearings within ~3° of JS, ankle gaps ≤ 0.014 px (`scratch/showdown-idlebase/sheets/`).
- `94bd582` UI wave 1: title / character-select / stage-select themed over painted backplates — the brown-screen-with-buttons look is gone.
- `53d6f8f` reaction compositor v2: equipped base + legacy ImpactRecovery (#174 high / #171 low) + donor overlay; 12/12 torso angles within 0.00001° of JS; the ±5° gate was kept, not weakened.
- `1e20a1a` knockdown/getup: bank #7 launch / #366 fall+touchdown / #350 rise anchors over the procedural base (v2 decoder reused). GPU-accepted 2026-12-10.
- `34b0fdf` weapon/hair mounts: Natsuko's yari via a HeldProp right-hand bind from the tracked stock JS GLB (no new geometry); Mitsue's portrait-hair GLB mounted — root cause of "flat white" Mitsue was the missing hair mount, body atlas was always fine. GPU-accepted.
- `891df98` block roles + gait family: distinct `fight:block-high` / `fight:block-low` composites keyed off the defender's crouch-guard latch (hips 0.214–0.292 m lower on low, zero separation on the pin), #468 Back_Jump back-hop on the existing sim arc, fighter-specific walk/dash steppers from measured displacement, Sachiko club donors fitted locally; the preview donor oracle now expects the evaluated block composites (hits keep their frozen manifest IDs).
- `8a295c2` UI wave 2: centered KO dim panel replaced by the high red 一本！Ippon! brush plus a uniform wash (measured ROI luma 72.32 → 127.66) with an optional flash toggle; VS split-portrait screen and indeterminate loading cue added; character select at full 15-tile / BOSS-tag / colour-key parity; title typography to spec keeping native-only rows.
- CPU rhythm CLOSED by read-only audit (`scratch/showdown-cpurhythm/`): tick-for-tick cadence parity with the frozen JS over 64 matched unscripted matches / 156 rounds / all difficulties plus 16 player-control bouts (378k fighter-ticks per engine; attack cadence 0.478 starts per fighter-second in both; witness Natsuko–Sayo seed 7 difficulty 2 identical at 51 attacks / 27 hits). No AI defect — do not tune the AI to mask presentation gaps, and human-likeness is NOT claimed by this audit.
- GPU acceptance witness on the merged HEAD (`scratch/showdown-gpu-accept/`, 19 strips + smoke frame): KD Natsuko PASS (real fall ending supine and grounded; progressive seated → crouch → stand getup, both directions), block high/low PASS (visibly deeper low guard at matched ticks), Sachiko walk-forward PASS (club at belt/chest height), Rensei walk-back PASS (rear-led, planted feet), Mitsue hair + Natsuko yari idle props PASS, integrated smoke frame healthy. Headless `--png` carries no egui HUD by harness design — confirmed against the wave-4 baseline witness, not a regression. Back-hop airtime CLOSED by measurement after the wave: the native receipt arc (`fight:backhop-468`) peaks 0.30 m over a 0.267 s window vs the frozen-JS analytic hop vy0=4.5/60 with GRAV=-30/3600 → 0.3375 m / 18 ticks (`js/fighter.js:218,7,170-173`) — same ballistic shape within ~12% on both axes; the earlier "reads subtle in stills" verdict was montage scale and the 0.067 m figure was frame-0 launch only, not the apex. The residual tighter amplitude is an optional ADR-012 upgrade, not a defect; normal-speed readability still rides the human-gate window session.
- New `rust/docs/parity/CHECKLIST.md` tracks live per-item parity status for brief §2/§4 with verification levels (MEASURED / CPU-REVIEWED / GPU-ACCEPTED) and evidence pointers; the governing brief is committed alongside it.

Open items queue: outfits-by-default (native fights still render stock base bodies where JS shows authored looks — measurement audit dispatched before any implementation), weapons playback (yari walking grip/orientation + stride dip, sheath/disarm parity, Sachiko Heavy club-guide mismatch), UI wave 3 screens (pause, options, wardrobe, training overlay, results/win quote, story-presenter polish), live-window human gates, and the package allowlist fix (natsuko_yari.glb + Mitsue hair GLB) before any release-candidate rebuild.

## State (2026-12-11 — HEAD `547910c`, docs through `6ecd353`)

Fight-parity wave continued: weapons playback + UI wave 3 merged on one stacked
gate (suite **488 passed / 0 failed / 6 ignored / 0 warnings**, 66 summaries,
predicted exactly). Suite trajectory 478 → 488.

- `3fb2b1e` weapons playback (lane patch sha `704d7e79…`, zero rejects at `5f3cb59`):
  Natsuko's yari carries with the JS distance-driven rock blend while walking
  (≤0.001° pitch error vs frozen JS, both facings) and follows the posed palms on
  dash/backstep (≤1.77°); seven blades draw from / return to hip `Hip_Saya` mounts
  per the JS mounted-blade smoothstep (seated world transforms agree to 1e-5);
  disarm drop/pickup presentation observes the sim-owned weapon records with no
  combat-rule change; Sachiko's late standing Heavy lift matches the JS guide at
  frame 42 (+34.0° → +51.7°). OPEN: her frame-21 contact still points rearward
  (lane HANDOFF carries a same-frame opponent-target / chest-relative palm
  implementation spec), plus crHeavy/jHeavy routes, the production tetsubo mount,
  and packaging allowlist admission for the blade/saya GLBs before any RC rebuild.
  GPU visual witness owed. Evidence: `scratch/showdown-weapons/`.
- `547910c` UI wave 3 (lane patch sha `59df6610…`, zero rejects): pause overlay,
  options modal, wardrobe presentation, training-overlay chrome and results /
  victory-quote screens restyled to the frozen JS CSS spec under strict menu* +
  crates/ui ownership (zero runtime/render/anim/sim hunks; `resolve_results`
  reused untouched). Lead vision review of all 11 sheets passes against the
  lanes' declared Partial/Parity-adapted labels. Follow-ups: results loser
  desaturation + score-line presence on GPU, pause panel tint toward the JS
  near-black lacquer, BOSS tags / P2 border on the wardrobe picker; live-window/
  GPU/DPI/pad acceptance rides the human-gate session. Evidence: `scratch/showdown-ui-wave3/`.
- `5f3cb59` docs: back-hop airtime CLOSED by measurement — native receipt arc peaks
  0.30 m over a 0.267 s window vs frozen-JS analytic vy0=4.5/60, GRAV=-30/3600 →
  0.3375 m / 18 ticks; same ballistic shape within ~12% on both axes (residual
  tighter amplitude is an optional ADR-012 upgrade). CHECKLIST row 2b corrected.
- Outfits-by-default audit DONE (read-only, `scratch/showdown-outfits-audit/`):
  frozen JS ordinary fights use the same base kit as native; 14 of 15 fighters
  have missing native hair/accessory/weapon/finish bindings (Yosai matches);
  Akuro's Arcade CPU garment is already selected natively but his hair is not
  mounted; the 15 fully dressed Title looks are separate and all garment packages
  exist natively. Implementation lane briefs next — the weapons merge unblocked
  the equip pipeline.
- Packaging: `fa66203` admitted the runtime yari + Mitsue portrait-hair GLBs to
  the ZIP allowlist; the blade/saya GLBs used by `3fb2b1e` still need the same
  treatment (tracked follow-up) before the final candidate rebuild.

Open items queue: outfits-by-default implementation, Sachiko contact/palm stage,
weapons GPU witness, blade/saya packaging allowlist, UI wave-3 live-window
acceptance, and the standing human gates.

## State (2026-12-11 — HEAD `77c1a9c`)

Fight-parity wave continued: the weapons GPU witness was adjudicated, then three
lanes merged on one stacked gate (suite **494 passed / 0 failed / 6 ignored /
0 warnings**, 66 summaries, predicted exactly). Suite trajectory 488 → 491
(outfits) → 494 (+ ISSEN/HUD); packaging lane is Python-only.

- `6ecd353` docs: weapons GPU witness verdicts at `0b8c7a2` (`showdown-weapons-gpu/`).
  PASS = Natsuko yari walk-forward/dash/backstep + Rensei Heavy ≈ JS gallery.
  OPEN = Sachiko late lift absent from rendered arms despite controller parity
  (prop-driven composite hypothesis) and the Rensei seated katana mis-anchored
  near the hands. Receipts' `move_frame` is the alignment authority — preview
  captures run ~0.8× move-frame pace. CHECKLIST row 2d + acceptance item 5.
- `478a33b` outfits-by-default implementation (lane patch sha `03a686f1…`, zero
  rejects, red-first receipts): all 15 fighters now mount the JS stock attachment
  layers — rigid hair portraits + signature bands at canonical `Head`, Natsuko's
  single right upper-arm guard from joint-local `RightArm`, Gendo bo+jitte (both
  vanish when disarmed), Haruki bo, Tamotsu idle scimitar + Spine2 quiver +
  horsearcher yumi/nocked-arrow with arrow flight from live sim projectiles, Mitsue
  shuriken, Sachiko's studded tetsubo seated from sampled palms. No Title-outfit
  promotion; Stock/explicit/Road selection semantics unchanged; paired-guard
  suppression only after a successful wardrobe mount; missing optional props
  non-fatal. Hair decal policy ships default-off per brief — frozen JS defaults to
  `auto` sheen, logged as an ADR-012 upgrade candidate. GPU witness owed, and the
  packager still excludes 40 of the 42 stock companions in every outfit mode
  (`stock-companion-packaging`, release blocker). Evidence: `showdown-outfits-impl/`.
- `933bb81` ISSEN activation cut-in + Iuchiban boss HUD (lane patch sha
  `f9cd0aa1…`): frozen-JS activation timeline (48-tick retained freeze, bust +
  clan band + authored name, reverse slot order on simultaneous starts) and
  one-identity/shared-life boss vitals across forms with the shared KO/victory
  presentation. The super-FINISH ISSEN label is deliberately NOT shipped: the sim
  never retains the finish cause on `Match` (identical Debug snapshots for super
  vs ordinary launch KO proven in the lane's `native.log`); the seam is queued as
  `superko-discriminator`. All 8 sheets lead-vision PASS; follow-ups: quote glyphs
  on the victory plaque, cracked-mask emblem art. Evidence: `showdown-issen-hud/`.
- `77c1a9c` packaging: the 15 blade/saya GLBs referenced at `0b8c7a2` admitted to
  REQUIRED with per-mesh audit enforcement and sibling negatives pinned; raw delta
  +48,352,392 B (46.112 MiB), payload files 1,980 → 1,995; unittests 13/13 on the
  merged tree. The stock companions mounted by `478a33b` remain excluded pending
  the follow-up lane. Evidence: `showdown-pkg-weapons/`.

Open items queue: post-merge GPU witness (all-15 outfit mounts, Sachiko Heavy
re-witness with the tetsubo mounted, seated-saya re-check, sheath draw/resheath +
disarm strips), stock-companion packaging allowlist, Sachiko contact/palm spec +
runtime-prop defects (`sachiko-contact`, `weapons-runtime-prop-gpu`), super-KO
discriminator seam, ISSEN/HUD UI follow-ups, UI wave-3 live-window acceptance,
and the standing human gates.

## State (2026-12-11 — HEAD `b5ecd7c`)

Fight-parity wave closed on every lane it opened: the GPU outfits witness at
`f33b2fc` was adjudicated (11/15 fighters clean PASS, exe `4d48788f…`), then the
contact and idle-mount fixes merged with exactly predicted gates, re-witnessed on
GPU, the packaging blocker cleared, and the super-KO seam shipped. Suite
trajectory 494 → 497 → 499 → **507** (507 passed / 0 failed / 6 ignored /
0 warnings across 67 summaries at `b5ecd7c`).

- `f2eb3ab` Sachiko standing-Heavy CONTACT + Rensei belt fit (gate **497/0/6/0**
  exact): mf21 signed forward −0.855 → **+0.568** both facings (JS +0.541) against
  the opponent's same-frame posed Spine2, strict reach gates, clamped .13–.22 m palm
  gap, 12°/18° tanh lean cap; mf42 lift retained (+51.698°). Rensei's idle saya was
  forearm-occluded, not mis-seated (seated transforms agree 1e-5) — a Rensei-only
  depth-tested belt fit lifts hilt visibility 1/3 → 2/3 both facings. Evidence:
  `showdown-sachiko-runtime/`.
- `7ebdd29` idle mount gaps (gate **499/0/6/0** exact): Haruki's bo gets an armed
  grounded fight-idle display fit (tip-minus-Head −0.2441 → +0.3221 m, JS +0.3212;
  display-only, not stored in donor history) and Sachiko's tetsubo a standing-upper
  overlay under a 0°/4° tanh cap (hips translation/rotation and legs untouched; mf0
  intentionally inherits the corrected ready pose). The Gendo "missing jitte" witness
  call was CORRECTED by packet probes: present, seated <2e-5 m, low-contrast only.
  Hair-tone trace: all three portrait GLBs hash-match frozen JS; the deltas are native
  material seams (fixed .5 alpha cutoff vs authored MASK .375, no tangent-normal/
  roughness/metallic inputs, no Chihaya ponytail deformation) → `hair-material-upgrade`,
  no recolor. Evidence: `showdown-mount-gaps/`.
- GPU RE-WITNESS at `7ebdd29` (exe `8473019b…`, boards `showdown-outfits-gpu/boards/rw-*.jpg`):
  ALL PASS — heavy contact forward extension mf21–32 + mf42 lift, idle tetsubo gripped,
  Haruki bo two-handed diagonal, Rensei sword hip-seated, Natsuko control intact.
  Residuals: Sachiko mf53 return beat / mf0–10 transition (lane-documented open items),
  Gendo jitte contrast (material pass).
- `19deaba` stock-companion packaging (Python-only): 25 GLBs admitted to REQUIRED —
  13 hair portraits, shizue+sachiko bands, Natsuko Armor_Shoulder_R, 9 prop-kit GLBs —
  each audit-enforced (25/25 per-file rename probes per lane receipts); negatives
  re-decided from code (`rensei_tanto` stays out: roster rensei = katana, no tanto arm
  in `supported()`); unittests 13/13 re-verified on the live tree; payload 1,995 →
  2,020 files, +74,251,860 B raw. RELEASE-CANDIDATE BLOCKER CLEARED. Evidence:
  `showdown-pkg-companions/`.
- `b5ecd7c` super-finish discriminator (gate **507/0/6/0** exact; prediction written
  pre-gate): `Match::super_finish` retained round-scoped beside ko_winner (written in
  ko() from the lethal move's super_move flag, cleared at start_round, forced false at
  time_up; never in the recorded frame schema so JS-parity pins hold). The KO brush now
  reads 一閃 ISSEN / 一本！Ippon! / Time! per cause; delayed-projectile KOs attribute to
  the projectile's frozen cast move (game.js:580), gated both directions. Sheet
  follow-ups closed in the same patch: victory-plate “ ” quote glyphs (ui.js `<q>` +
  style.css:209) and cracked-mask emblem code-polish (no new art). Evidence:
  `showdown-superko/`.

CI green through `7ebdd29` incl macOS; `19deaba`/`b5ecd7c` runs in flight at write time.

Open items queue: sheath draw/resheath + disarm drop/pickup GPU strips (harness —
acceptance item 8), `hair-material-upgrade` incl the Gendo jitte contrast witness,
Sachiko mf53 return beat + crHeavy/jHeavy routes, sheet-scale emblem/brush visual
check after `b5ecd7c`, UI wave-2/3 live-window acceptance, arena-only KO dim renderer
seam, and the standing human gates (scene-player sign-off, story endgame capture, ears
pass). Final ZIP rebuild owed at the true final SHA.

## State (2026-12-11 — HEAD `cee91c5`, pre-mitsue-fix)

Weapon-state acceptance harness and the companion material pass both merged with
exactly predicted gates, then ran their GPU witnesses. Suite trajectory
507 → **509** (`f6fe6dd`, 68 summaries) → **512** (`cee91c5`), every gate
predicted before the run and matched exactly; CI green through `cee91c5`.

- `f6fe6dd` weapon-state capture harness (lane `deleg_cc717b7b` task-0, sha
  `4c2e7336…`): opt-in `--weapon-capture ID --facing left|right|both --seed N`,
  sibling of --preview with CPU (`--receipt-dir`) or headless-GPU (`--png-dir`)
  output. Two six-frame strips per actor — weapon-draw-resheath (Heavy whiff
  from C: seated → draw-blend → right-hand → resheath) and weapon-drop-pickup
  (real landed super disarm mirroring game.js:355-359/416/473-485, knockdown →
  arc apex → landed → walk-back → pickup). No direct hit/disarm calls; receipts
  carry signed facing, drop owner/id, both progress clocks, posed blade/saya
  transforms. CPU evidence: 28 strips / 168 frames all seven hip-saya fighters
  both facings, 8× byte-identical seeded receipts, 1,200-record non-invocation
  neutrality vs the pin. Evidence: `showdown-weaponstates/`.
- **GPU weapon-state acceptance at `cee91c5`** (exe `64f11b61…`, artifacts
  `showdown-weaponstates/gpu-accept/` — 28 receipts / 168 PNGs): rensei PASS
  deep both strips + left spot-check; chihaya PASS both facings; sayo PASS
  key-beats clean; shizue/shogen/yasurugi PASS after duplication flags were
  re-adjudicated as saya-stub misreads at 1.2× body-window resolution (apex
  blades positively confirmed at receipt `blade_screen`; rensei left beat-4
  'vanished sword' resolved by native-frame scan). **One defect found — the
  harness earning its keep:** mitsue's tanto never renders in held/sheath
  states though her receipts track moving transforms through every beat, while
  her sim-drop ground state does render (triple native-resolution confirmation;
  `find art -iname '*tanto*'` is empty despite the `("mitsue","tanto")` arm at
  held_prop.rs:174). Diagnosis lane `deleg_a1f3b3a9` pinned `cee91c5`,
  JS-parity-gated first (honest non-fix allowed), plus a steered programmatic
  instance-count check across all hip-saya fighters during sim-drop beats.
- `cee91c5` companion material pass (lane `deleg_cc717b7b` task-1, sha
  `b9dc64cc…`, render-only): stock companions select a companion-specific main-pass
  shader by material presence — authored alpha cutoff (.5 only when omitted; Gendo
  +4,130 texels at MASK .375), tangent normals (UV-derivative frame), linear packed
  roughness/metallic × scalars (Natsuko's guard = first packed-MR user), GGX by
  metalness, mirrored winding. **Matched-lighting A/B witness** (`lead-witness.sh`,
  pin `0b7c7c0` vs candidate exports; 136 receipt/frame pairs; receipts identical →
  no pose drift): vision-PASS gendo/natsuko/chihaya/sachiko both facings — jitte
  marginally more legible (no authored MR maps on the prop GLB), guard glint
  tightened, hair edges fuller with zero tone shift, Sachiko's auburn unchanged,
  no regressions anywhere. Evidence: `showdown-material-pass/matched-witness/`.

Open items queue: mitsue held/sheath tanto gap (lane running — may become a fix or
a JS-parity non-fix), sheet-scale emblem/brush visual check, Sachiko mf53 return
beat + crHeavy/jHeavy routes, Chihaya ponytail deformation (anim-owned), UI wave-2/3
live-window acceptance, arena-only KO dim renderer seam, and the standing human
gates (scene-player sign-off, story endgame capture, ears pass). Final ZIP rebuild
owed at the true final SHA.

## State (2026-12-11 — HEAD `8d38230`, pre-wave-8)

Wave 7.5 — acceptance item 8 CLOSED. The one real defect found by the new
weapon-state harness is fixed, gated and re-witnessed; suite trajectory
512 → **513** with the prediction written before the gate and matched exactly.

- `8d38230` mitsue standing-Heavy display pose (lane `deleg_a1f3b3a9`, patch
  sha `b1df6b18…`; 3 files +215/−1). ROOT CAUSE, correcting the earlier
  witness read: the authored tanto GLB exists and was submitted in every state —
  native playback held the idle wrist through `GAP_ATTACK` (hilt .1236 m behind
  the hips, blade near-vertical, ~10 readable steel pixels), so three
  native-resolution reviews called it absent. Frozen JS gallery Heavy frames show
  the tanto extending from the reaching hand both facings. The fix fills only
  armed/visible/grounded Mitsue's standing-Heavy right arm on an explicit
  `GAP_ATTACK`, with bounded wrist targets measured from frozen JS mf15/mf20;
  mesh, saya mount, draw timing, disarm/drop/pickup and physics untouched.
- Evidence: CPU depth pixels per facing at full draw **10→24** and recovery
  **11→28** with every other beat unchanged; arm segment lengths stable to
  2.73e-7 m; receipts neutral — lane run 26/28 byte-identical, changed strips
  differing only in `blade_transform`/`blade_screen` at drawn+recovery.
  Steered disarmed sweep: all 56 drop-beat samples across the seven hip-saya
  fighters have exactly one dropped primary + one separate saya — the
  duplication question is settled at program level (saya-stub misreads).
- Lead GPU re-witness at `8d38230` (exe `e88bf720…`, artifacts
  `showdown-mitsue-tanto/lead-{cpu,gpu}/`): drop strips byte-identical to the
  archived pin receipts; both draw strips differ only in the blade keys at the
  two beats (`lead-compare.py` PASS). Native side-by-sides of frames 2/3 and
  blade-screen-centred crops, both facings: **all PASS** — single solid
  fist-originated tanto, hip saya retained (and matrix-identical), no
  duplicates, distortion or clipping. Partial-draw/resheath beats stay partly
  obscured by design (depth-hidden steel matches the lane's packet table).
- CI: runs for `683268a` and `8d38230` recorded with the wave sweep; prior
  chain green through `cee91c5`.

Remaining queue unchanged minus mitsue: sheet-scale ISSEN/emblem visual check,
Sachiko mf53 return beat + crHeavy/jHeavy routes, hair-auto-finish (optional),
Chihaya ponytail deformation (anim-owned), UI live-window acceptance, arena-only
KO dim renderer seam, the standing human gates, and the final ZIP rebuild at the
true final SHA.

## State (2026-12-11 — HEAD `4bd5706`, wave 8)

Wave 8 closed — both code lanes merged with exact stacked predictions and GPU
witnesses; the audit lane's verdict reshapes the remaining attack-route work.
Suite trajectory 513 → **515** (`42b78b0`) → **517** (`4bd5706`), every gate
predicted before running and matched exactly (68 summaries throughout).

- `42b78b0` Sachiko standing-Heavy follow-through (lane `deleg_882b917f` sa-0,
  3 files +113/−27): the bare idle donor's upper-body rotation was composited
  on top of the slash at mf53, pointing the club into the camera; frozen JS
  composites the club layer UNDER a fading idle underlay. Ported that order —
  signed forward −0.16371 → −0.88057 (exact JS value), club pixels 229→892 /
  227→897 both facings, mf21/mf42 and all 48 yari rows byte-identical. The
  mf0–10 wind-up residual does not reproduce on the pin (native matches JS to
  5 decimals at mf0); pitch/timing deltas documented, not re-timed. Hardware
  re-witness (`--preview sachiko heavy --frames 6`, exe `c85eebe2…`): vision
  PASS both facings vs the frozen gallery — club visible/mounted at all beats,
  no distortion or clipping.
- `4bd5706` arena KO dim (lane sa-2, 10 files +178/−10): deterministic
  painted-backdrop seam; factor from existing freeze/slow-mo state at exactly
  1/6 per fixed tick (JS wall-dt easing removed). GPU witness: normal play
  bit-identical (0 changed px), freeze factor 0.6799 (+840,307 px), ko-slow
  0.5500 (+845,908 px); vision PASS both modes — stage dims and stays readable,
  fighters untouched, no bars or banding. Story/VN, 3D arenas, props excluded.
- Audit (`showdown-crouching-jumping-audit/`, report-only): crHeavy/jHeavy
  opponent targeting is correctly absent (native = JS on 30/30 pairs; the
  standing-Heavy chest solver must not be extended), but pose playback stalls
  on all 30 pairs — prior source held at 0.250 s across 2,044 ticks vs JS
  0.217–0.873 m body-shape change. Wave 9 dispatched (`deleg_3515b65b`, pin
  `42b78b0`): shared-pose port (anim-only scope, red-first Δshape packets,
  kit mounts deferred) + Tamotsu scimitar branch-provenance probe (report-only).
- CI: `cee91c5`, `683268a`, `8d38230`, `a1dbd17` all success; runs for
  `42b78b0`/`4bd5706` queued at push time.

Remaining queue: wave-9 lanes (shared crHeavy/jHeavy pose + Tamotsu probe),
wave-10 kit mounts if the audit leftovers hold, Chihaya ponytail deformation
(anim-owned, separately authorized), hair-auto-finish (optional ADR-012),
UI live-window acceptance + sheet-scale emblem/brush check (human gate), the
standing human gates, and the final ZIP rebuild at the true final SHA.

## State (latest — HEAD `d56d120`)

Wave 9 closed — the crHeavy/jHeavy pose gap is fixed, gated and witnessed; the
Tamotsu provenance question is settled. Suite trajectory 517 → **519** with the
stacked prediction written before the gate and matched exactly (68 summaries).

- `d56d120` crHeavy/jHeavy body playback (lane `deleg_3515b65b` sa-0, 5 files
  +761/−10, anim-only): crHeavy had no grounded gameplay row and fell into
  GAP_ATTACK; jHeavy went to GAP_AIR — both held the prior source frozen at
  0.250 s. Two procedural sources now select before the gap fallbacks: crouch
  home → load → contact at startup+1 → follow-through → return over the real
  move clock, jump keys over a y/vy-driven air home, per-rig two-bone IK,
  grounded poses only; Akuro/Yosai keep the fists-uppercut distinction, Sachiko
  gets her local crouch tetsubo key + shared armed air key. Red-first: both
  packet tests failed on the pin with thresholds fixed at 0.12/0.14 m before
  implementation. Mounted CPU packets: 30/30 pairs, 60/60 traces, 2,044/2,044
  ticks gap-free; Δshape crHeavy 0→0.142–0.563 m, jHeavy ≤5e-7→0.279–0.742 m;
  saya blades seated/drawn to palm-local ≤9.54e-7; Katsuo/Gendo sockets stable.
- GPU witness at `d56d120` (exe `0029168a…`, `showdown-crouching-jumping-poses/
  lead-gpu/` + boards): 16 strips, all rc=0; receipts prove
  source=attack:crHeavy / attack:jHeavy with gap=false and mf/60 clocks on every
  capture. Full-resolution vision PASS for crHeavy crouch development (rensei
  drawn katana clean, akuro coiled uppercut bare-fisted by design, mitsue deep
  lunge); mitsue's recovery-beat tanto absence MATCHES the frozen-JS gallery
  beat-for-beat (draw moment between samples; CPU packets cover it). Sachiko's
  crouch renders but her tetsubo alignment floats low vs raised hands (left
  beat 3) with slight floor penetration (right beat 3) — wave-10 two-palm-mount
  carry-over, exactly the prop-side scope the lane excluded. jHeavy sampled
  beats match frozen JS's grounded-low downward-sword pattern in both engines;
  air apex not covered by gallery sampling → live-window human gate.
- Tamotsu probe (report-only): actor-bound overhead `one-hand-sword-combo` ran
  on 24/24 archived crHeavy/jHeavy samples (864/864 vertex coordinates matched
  at gallery precision; withholding the record diverges every frame). Floor
  rule fires only crHeavy mf20–23 (tilts .054–.219 rad), never jHeavy. Do not
  early-out at weight zero. horsearcher is STOCK-relevant: Ranged_Yumi visible
  12/12 ticks, Nocked_Arrow only mf0/8. Full anchor tables in
  `showdown-tamotsu-probe/REPORT.md` for the wave-10 brief.
- CI: green through `a1dbd17`; runs for `42b78b0` (48769183325) / `4bd5706`
  (48771082734) / `d56d120` queued at close.

Remaining queue: wave-10 kit mounts (Natsuko handoff, Haruki grounded stroke,
Tamotsu overhead mapping + horsearcher, Sachiko two-palm), Chihaya ponytail
deformation (anim-owned ADR-012), gap census across remaining normal routes
(kicks/directional normals/KD air phases — same class the audit excluded),
hair-auto-finish (optional), UI live-window acceptance + emblem/brush + KO-dim
in motion + jHeavy arc observation (human gate), standing human gates, final
ZIP rebuild at the true final SHA.
