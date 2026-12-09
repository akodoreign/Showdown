# MAP — Rokugan Showdown whole-engine port to Rust

Carries the port between sessions (rust-anything whole-app method). Read this
first, then `HANDOFF.md` if it exists, then `DECISIONS.md` for the live ADRs.
Pointers only — nothing here copies another file.

## Goal

The whole engine in Rust: a native app (winit + custom wgpu stack, ADR-001) that
plays Rokugan Showdown with sim parity (ADR-002) against the JS game, which stays
as the parity oracle and reference until cutover at the first fully-playable
Rust milestone (ADR-004). Cross-platform targets from day one (ADR-005). QA tools
are in scope (ADR-003). Determinism first (ADR-007).

## ADRs

`DECISIONS.md` ADR-001 … ADR-009 (shape/stack, equivalence bar, scope, cutover,
targets, saves, seeded-PRNG unit #0, checkpoint cadence, upgrade-over-keep policy).
Supersede, never edit.

## Unit index and states

Measured state: `rust/plan.md` (rust-anything analyze --whole-app, commit 48a94c1)
and `rust-anything map --write` output when crates exist. States: `open`,
`claimed by <session> <date>`, `done` (with gate + replay results).

- Wave 0 leaves (`js/fit/`, decal data, playtest leaves): open.
- Wave 1 (`tools/`, `vendor/jsm/loaders/`): open — loaders are REPLACED not
  ported (ADR-003); `tools/` QA units rework dynamic-code blockers per kit rule.
- Wave 2 engine core — analyzer says `js/`, `js/anim/` = one tangled 13,838-line
  piece. Kit rule: take a tangled core as one piece, BUT the port decomposes it
  into claimable sub-units (MAP owns the decomposition):
  - U0 rng/determinism (JS side, ADR-007) — DONE 2026-12-05 (js/rng.js mulberry32;
    25 seeded draws across 22 lines: ai.js 17 occ/16 lines + game.js 8 occ/6 lines;
    Match.rng shared with both AI; ?seed= session cursor; evidence: same-seed
    1500/1500 ticks identical, diff-seed diverges t98, smoke 15/15, tour 8/8 0 err)
  - U1 sim-core: fighter.js + game.js match resolution — DONE 2026-12-07 (U1-P1..P6f)
  - U2 ai.js CPU — DONE 2026-12-08 (6021482; full-frame + 194k-frame soak gates)
  - U3 anim: animator + motion clips + rig playback — open
  - U4 renderer: live-fighter/showcase/fx → wgpu — open
  - U5 audio graph — open
  - U6 input (keyboard/pad, facing-relative intent) — open
  - U7 UI/screens (select/HUD/cards/options/dojo) — open
  - U8 modes/flow: arcade road (tournament) + NEW story mode inside the tournament
    (ADR-012; story content written with the user: docs/story-mode/ (start at 00-overview.md),
    Traveler repo = lore reference, read-only),
    versus, training, attract tour — open
  (Sub-unit boundaries are proposals; refine when claimed. One session claims one
  unit at a time; claimed units are not touched by others.)
- Waves 3+ QA tools (53 blocked units): open — rework per ADR-003, ported with
  the pieces that use them.
- `vendor/` (three 31k lines, jsm utils): REPLACED — not ported (ADR-003);
  tracked via research topics below.

## Research (rust/research/, primary sources only, cited)

- record-harness.md — DONE 2026-12-05 (364 lines): Node-stub recording harness design,
  EMPIRICALLY VALIDATED (real Match+step()+render() headless in Node; same-seed byte-identical,
  diff-seed diverges; 5400 frames in 2.6s; exhaustive stub surface + 14 traps). Next: promote
  the probe → rust/tools/record-sim.mjs (record0), browser-CDP demoted to visual QA only.
- renderer-wgpu.md — DONE 2026-12-05 (462 lines): three r160 → wgpu parity fact base;
  flat-vs-smooth RESOLVED (flat shading IS the approved look — body/arena GLBs ship without
  NORMAL); gltf 1.4.1 + custom 43-bone palette skinning + instanced-quad particles; camera
  lock reproduced as asymmetric projection; 20 traps + screenshot-diff plan. Read before U4.
- audio-rust.md — DONE 2026-12-05 (wave-2, deleg_7370e882): U5 audio graph fact base. Two-system
  graph (WebAudio SFX+voice under a -14dB/ratio-4 compressor; BGM = HTMLAudio element, bypasses
  it); all 813 assets ogg/vorbis (music 12×57-84s streamed, sfx 51 names/189 takes ≈25MB loaded,
  voice lazy ~2.7MB/fighter-lang); `voice()` returns duration (intro timing); 4 cosmetic
  Math.random sites → seeded cosmetic Rng; duck = music-only snap/hold/0.6s-linear. Decision:
  kira 0.12 (cpal+symphonia defaults) — tweened sub-track ducking, StaticSoundData for SFX/voice,
  StreamingSoundData+loop_region for BGM; rodio fallback (mid-rewrite, issue #901); `paw` = no
  such audio crate (name is a 2019 CLI parser). 8 open questions (0.6 delay factor, music-
  through-compressor sign-off, compressor knee gap, WASAPI latency measurement). Read before U5.
- input-motion-clip.md — DONE 2026-12-05 (398 lines, wave-2): U6+U3 fact base. winit
  PhysicalKey::Code == JS e.code namespace (1:1 keymap, no translation table); gilrs 0.11.2
  for pads (needs a W3C→SDL button translation layer); CommandReader + fighter buffer are pure
  sim structs (port as-is, headless-proven); clips = showdown.native-motion.v1 JSON (68 folders,
  1005 per-fighter files, targetSha256-bound to fighter GLBs) + legacy 59-byte direction bank;
  the game NEVER uses AnimationMixer (grep-verified) — hand-rolled ~200-line sampler on glam
  (Quat::slerp == three's slerpFlat shortest-path); retargeting stays offline (the baked JSONs
  ARE the retarget). Read before U3/U6.
- ui-native.md — DONE 2026-12-05 (51.9KB, sourced; U7 verdict: egui 0.37 + egui-wgpu 0.37 on the
  port's own winit 0.30.13/wgpu 30 loop, no eframe/WebView; epaint-painted HUD; MenuNav from the
  U6 action layer; Shippori Mincho OFL-1.1 bundled + fontique system fonts; floem/iced set aside;
  `makeui` nonexistent). Research 5/5 DONE.

Read a topic's file BEFORE porting any unit it covers.

## Open questions (round-2 frontier)

- ~~First-unit approval~~ — ANSWERED 2026-12-05: U0 approved → DONE (unit index).
- ~~Recording harness shape~~ — ANSWERED 2026-12-05 by record-harness.md: Node-stub CLI
  harness (`rust/tools/record-sim.mjs`, argv→JSONL) wired into `app record/replay` with
  --float-tolerance 1e-9 --no-traps; browser-CDP only as optional cross-check.
- ~~UI approach for the native screens~~ — ANSWERED 2026-12-05 by ui-native.md: egui 0.37 +
  egui-wgpu on the port's own winit/wgpu loop (3D scene first, egui paint jobs onto the same
  swapchain pass), hand-painted epaint HUD, MenuNav input from U6. Research 5/5 complete.
- ~~Motion-pack bake pipeline missing~~ — RESOLVED 2026-12-05 (user: "include the motion bake
  pipeline we made that is license cleared and available on git"). The authoring pipeline lives
  in the companion workspace `work/mixamo-native/` (not git); copied verbatim into the repo at
  `tools/motion-bake/` + README (chain: extract.py → retarget.py/retarget-vector.py →
  batch-native.py/refresh.py orchestrators; fit-packs.py verify; baked clips license-cleared
  per CREDITS.md + the v0.91.2 motion-pack record). Re-bake required after any fighter GLB
  change (clips bind via targetSha256).
- ~~U5 player-facing sound sign-off~~ — APPROVED 2026-12-05 → ADR-010 (music-through-compressor,
  0.6 delay-factor normalization, compressor knee gap: post-gate U5 upgrades; output-only, so
  ADR-002 sim parity unaffected; recordings/harness stay verbatim).

## Out of scope

- The 121 hidden test-dependency files under tools/playtest (stay hidden).
- The published v0.91.2 release (ZIP/assets untouched; next release ships Rust).
- akodoreign/Traveler + akodoreign/Squirrel repos (READ-ONLY lore reference).
- Camera framing changes (VIEW=2.0, feet ~82% are user-locked; ADR-002).

## Session log

- 2026-12-05 ~05:00 — kit installed (fork @ a17a9e70, v2.0.0); analyze --whole-app
  committed (rust/plan.md, 48a94c1); round-1 grill answered; ADR-001…008 written;
  GLOSSARY seeded; research dispatched (5 topics). Next: round-2 answers → U0.
- 2026-12-05 ~05:30 — round 2: U0 approved (start now). User steering: prefer
  upgrade over keep wherever a choice exists → ADR-009. renderer-wgpu research
  task FAILED (host RAM floor 719MiB<1024MiB) — re-dispatch after batch completes.
  U0 site map confirmed: ai.js 16 + game.js 6 = 22 sim sites to seed; fx/audio/
  ui/main/arena sites are flow/cosmetic/ambient → later units (U6/U8), not U0.
- 2026-12-05 07:15 — U0 DONE + VERIFIED: js/rng.js (mulberry32, Rng, randomSeed,
  nextSeed); ?seed= URL param + per-match cursor in startMatch (lastOpts seed
  stripped so rematches advance); determinism probe evidence in the unit index;
  CHANGELOG 07:15 entry. Wave-1 research (record-harness, renderer-wgpu)
  re-dispatched after the RAM-starved 5-way batch failed — still running.
  Next: U1 sim-core port prep once record-harness.md lands.
- 2026-12-05 ~07:45 — Rust workspace skeleton: rust/Cargo.toml (workspace) +
  crates/sim (rokugan-sim). U0's mulberry32 ported to Rust (src/rng.rs); JS
  behavior recorded as parity vectors (rust/tools/gen_rng_vectors.mjs →
  tests/rng-vectors.json: 5 seeds × 1000 draws + int6 + nextSeed chain);
  gate tests/rng_parity.rs 3/3 bit-exact. Found serde_json's float parser is
  not correctly rounded (1-ulp on seed 1234 draw 2) — gate uses core
  str::parse instead. Record→port→diff workflow proven at unit scale.
  Next: U1 sim-core port prep once record-harness.md lands.
- 2026-12-05 ~09:50 — Wave-1 research LANDED + verified on disk (record-harness.md 364 ln,
  renderer-wgpu.md 462 ln; tree clean besides rust/research/). Determinism claim
  independently re-checked: probe traces a.jsonl == b.jsonl sha256 12b8b55c… (seed-43
  trace differs). Harness shape decided: Node-stub CLI (rust/tools/record-sim.mjs) wired
  into app record/replay. Next: record0 — promote probe, first app-record baseline →
  rust/app-cases/. Wave-2 (input-motion-clip, audio-rust) still running; ui-native queued.
- 2026-12-05 ~11:15 — Wave-2 research LANDED + verified: input-motion-clip.md (398 ln) +
  audio-rust.md (617 ln; the audio child flipped its own MAP research line — reviewed, kept).
  Decisions: U6 = hand-port js/input.js onto winit PhysicalKey + gilrs 0.11 (CommandReader/
  buffer stay pure sim structs); U3 = keep native-motion.v1 JSON + hand-rolled glam sampler
  (no crate fits; the game never uses AnimationMixer); U5 = kira 0.12 with sfx/voice/music
  sub-tracks under a compressor, Tween-based ducking. ui-native dispatched (last topic,
  deleg_ac46bddb). Research: 4/5 DONE. Next: record0 — promote probe →
  rust/tools/record-sim.mjs → first app-record baseline → rust/app-cases/.
- 2026-12-05 ~12:10 — User corrections + approvals: (a) "include the motion bake pipeline we
  made that is license cleared and available on git" — pipeline located in the companion
  `work/mixamo-native/` (the `retarget.py` already committed under
  `.cursor/skills/blender-animation/scripts/` is a DIFFERENT, older script — it has no
  native-motion.v1 writer); the 9-script bake chain copied verbatim → `tools/motion-bake/`
  + README (re-bake after GLB edits — clips bind via targetSha256; licensing per CREDITS.md
  + the v0.91.2 motion-pack record). (b) "U5 player facing sounds upgrade approved" → ADR-010.
  (c) record0 approved. Next: build record-sim.mjs from the validated probe + baseline.
- 2026-12-05 ~12:35 — record0 DONE: rust/tools/record-sim.mjs promoted from the validated probe
  (CLI --p1/--p2/--seed/--cpu/--difficulty/--rounds/--timer/--frames/--arena/--training; --script
  deliberately errors until U1; unknown options rejected; harness error = one {kind:'error'} line
  + exit 2, unexpected crash = stderr + exit 1 so the kit rejects invalid runs). Frame schema
  FROZEN (probe snap/projSnap verbatim). Evidence: promoted harness reproduces probe a.jsonl
  frame+final lines byte-identical (diff 0); double-run sha256 identical (6d842e24…); `app record`
  13/13 → rust/app-cases/ (14MB; the 5400f super soak carries the rngCalls-2583 canary +
  super×3/ko×1/roundStart×2 profile == probe); `app replay` 13/13 passed (replay-report.md).
  Coverage: disarm/weaponDrop (:475), moveSuper+cutIn (:545), spear/quake projectiles (:596
  puff-adjacent), grasp/throwBreak, training + rage, rounds1/timer0. GAP: poison never triggers
  in any baseline case (0 pouch frames, zero '"poison"' in all traces) — U1 scripted-input cases
  must force pouch usage. Also committing ui-native.md (research 5/5) — statuses above updated.

## Cutover checklist (ADR-011, checked twice 2026-12-08)

Pass 1 = the U-plan; pass 2 = audited against the repo (js/*.js 8,254 lines,
js/anim 6,089 lines, assets/, art/True3d, desktop/ packaging, ADR-004 feature
list). Items added by pass 2 are marked (+).

- [x] U0 determinism · [x] U1 sim core · [x] U2 CPU AI
- [ ] U3 anim — [x] U3b track sampler + native records (accd9ab); [ ] U3c rig foundation
      (GLB skeleton + three-exact Object3D transforms, shared with U4); motion bank loader (humanoid-motions.json/.bin + local-motions-pack),
      sampler/retarget (fighter-pose.js, pose-math.js), animator.js state→clip,
      humanoid-playback.js, per-character pose modules (js/anim/*: grips, flourishes,
      evasion, impact/ko fits, emotes) — parity gate vs JS-sampled bone transforms
- [ ] U4 renderer — winit+wgpu app crate; locked camera (VIEW=2.0, feet ~82%);
      gltf + 43-bone palette skinning; flat-shaded approved look; arenas + stage
      parallax layers (assets/stages *_far/_middle/_depth); live-skin + fighter-noon
      lighting; (+) decal-v2 hair/character/outfits/accessories/weapons; (+) per-
      character attachments (mitsue hair flow, chihaya ponytail, katsuo ink aura,
      tamotsu yumi/scimitar, portrait hair/headwear, axillary folds, body-scale);
      fx particles/trails; train-viz hitboxes; screenshot diff vs JS per wave
- [ ] U5 audio — kira: sfx, voice (intro/win lines), music, duck; ADR-010 upgrades
- [ ] U6 input — winit keys + gilrs pads, rebinding, pad ownership, MenuNav
- [ ] U7 UI — title, character select, stage select, HUD (bars/rage/combo/
      callouts/popups/stamps/cut-ins/victory), pause/options, results, dojo panel,
      (+) wardrobe/tailoring outfit picker, credits
- [ ] U8 modes — versus (1P/2P), versus-CPU, arcade road, training, (+) attract
      tour/demo (tour.js, showcase.js), embed/URL-param equivalents as CLI flags
- [ ] Cutover prep — (+) settings/save (ADR-006), (+) packaging: port
      tools/build_windows.py to ship the native exe + assets, (+) CI matrix
      (ADR-005), QA tool rework (ADR-003) — then GitHub release with binary asset
