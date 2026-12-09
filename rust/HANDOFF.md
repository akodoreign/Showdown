# Rust port — handoff

Updated 2026-12-09 20:00, branch `Qwen-4-test`, HEAD `0d1b5fd`. Current state is the
**"State (2026-12-09 20:00)"** section below; earlier sections are history.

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

## Workflow (unchanged)

Per unit: implement -> `cargo test --workspace` from rust/ (log to file, check EXIT +
warning count) -> append CHANGELOG-live.md through Python with CRLF-purity asserts
(currently 70 CRLF lines) -> commit explicit paths (never `git add -A`; rust/target is
gitignored now) -> push with GIT_TERMINAL_PROMPT=0. Subagents never commit; the parent
reviews and commits. Do not pin subagents to Opus (`option: deep`) — the user is out of
Anthropic tokens; default route only.
