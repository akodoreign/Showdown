# Prompt for ChatGPT / Codex: make every fight animation awesome (full run)

Run this in Codex (Astra 6.3) **in Persist mode**, as a separate job from the character-model rebuild
(`2026-12-11-codex-model-test-prompt.md`). Paste everything below the line. It's written to stand alone.

---

**Use Persist mode for this task.** It's long: keep working until every deliverable is done and verified, then stop
for review.

You own **all character animation** in Rokugan Showdown's native Rust port: a 3D fighting game set in Rokugan
(feudal-Japan fantasy), being ported from a finished JavaScript/three.js version. This is a quality test: **the goal is
awesome**. The bar: at least the JS game's quality **including every animation**, and better where you can make it
better. Use your own judgement and any resource on this machine. Plan, build, check your work numerically and visually,
and keep iterating. If something can't be made great, say so plainly with evidence.

## Where things are

- Repo: `C:\Users\akodo\OneDrive\Documents\GitHub\Showdown`. Rust port in `rust/` (workspace; `cargo test
  --workspace` from `rust/`). Animation runtime: `rust/crates/anim` (controller, library, pose). Game app:
  `rust/crates/app`. The JS game (`js/`) is frozen and is the **answer key**.
- The JS animation system: `js/anim/animator.js` (550 lines; "crossfades between every state": `this.from` pose
  snapshot + `this.fade`/`this.fadeN`, head-lag spring, landing blend, reaction timers), `js/anim/humanoid-playback.js`
  (1,052 lines, clip playback), `js/anim/pose-math.js` (easing), `js/live-fighter.js`, and ~20 per-move pose modules in
  `js/anim/` (four-kicks, haruki-bo, natsuko-yari, impact-recovery, ...).
- Motion bank: `js/anim/local-motions-pack/<clip>/<fighter>.json` (68 Mixamo clips baked per fighter,
  `showdown.native-motion.v1`), bake pipeline `tools/motion-bake/`. Skeleton: the **65-bone `mixamorig:` rig**.
- State of the port and known issues: `rust/HANDOFF.md` (latest "State" section), `rust/docs/parity/CHECKLIST.md`,
  and the briefs in `rust/docs/briefs/` (start with `2026-12-11-motion-continuity.md`,
  `2026-12-11-animation-toolchain.md`, `2026-12-10-fight-parity-previews.md`).

## What the user sees today (the problem)

Each move looks right as a still, but **the motion breaks**: many broken frames, pops at hand-offs between moves.
Diagnosis so far: the Rust port reproduced the JS per-move pose recipes but **not the JS animator's glue** (the
from-pose snapshot and fade on every state change, springs, landing blends, reaction timing): the Rust controller only
crossfades at one layer's rate. Verification has relied on 6-frame screenshot samples, which can't see pops between
frames. Confirm or correct this diagnosis yourself before building on it.

## The job

1. **Motion glue:** give the Rust controller a complete transition system, at least equal to `animator.js`: snapshot
   the current pose and fade on every state change with sensible per-transition lengths, quaternion-hemisphere-safe
   blending, smooth weights, springs (head lag), landing blends, hitstop freezing clip time, reaction timing. Port JS's
   behaviour faithfully first; improve it where the result looks better.
2. **Every move, every fighter, every transition:** all 15 fighters' idles, walks, dashes, backsteps, jumps, crouches,
   normals, specials, supers, counters, throws, blocks (high/low), hit reactions (light/heavy/air), knockdowns and
   get-ups, turn-arounds on crossover, intros, taunts, wins and KOs. Cut and retime clips to the frame data so contact
   lands on the first active frame (anticipation → startup, contact → active, settle → recovery). The simulation owns
   position: no root drift.
3. **Replacements allowed (user rule):** if a better clip exists (the bank, the 2,453-clip Mixamo library at
   `C:\AI\mixamo-hf` (use `fetch.py`; the clips are unnamed, so identify them by motion), or a new Mixamo download the
   user can make by name), use it, as long as it's a **complete** replacement: every phase, both facings, every
   fighter that uses it, timed to the frame data, continuity-checked. Fill the bank's gaps the same way (getting up,
   crouch, jumps, back walk, 180 turn, low block, spear/staff strikes, victories).
4. **Weapons in motion:** grips that hold through every phase (grip registry: handle frame, palm frame, finger curl,
   support-hand contacts; the `fighting-anim-from-mixamo` skill, section 10), draw/sheathe/disarm.
5. **Story scene gestures:** talk, bow, point, laugh, shrug, nod and the rest for the in-engine scene player.

## Verification (required)

- A **frame-by-frame motion checker** at 60 Hz over every clip and transition for every fighter: pops, quaternion
  flips, bone stretch, foot slide, root jumps, clip-edge pops, weapon drift in the hand, cloth/hair clipping. A
  severity-sorted report (`rust/docs/parity/motion/REPORT.md`) and a test that fails on regressions. If the user can
  see a broken frame that the report misses, the checker is wrong.
- **Per-frame parity with the JS skeleton**: a node probe that runs the real JS animation for the same clips and
  transitions and writes per-frame joint rotations, and a Rust test comparing them within tolerance (accepted
  deviations recorded where you deliberately improved on JS).
- Visual review where the numbers point, at **every frame** of the flagged window, next to the JS equivalent. Tools:
  `rokugan-app.exe --preview <fighter> <clip>`, `--tour` (live demo; write `rust/tour-spotlight.json` to show your
  latest fix), smoke PNGs.
- `cargo test --workspace` green with zero warnings, and `rust/docs/parity/CHECKLIST.md` updated: entries count as
  passing only when continuity-checked.

## Coordinate with the model rebuild (running in parallel)

Another Codex job is rebuilding every character model on the same 65-bone `mixamorig:` skeleton. Work on the current
models now. When new GLBs land, the motion bank must be **re-baked** for them (`tools/motion-bake`, bound by
`targetSha256`); re-run your full checker on the new models and fix anything that breaks (clothing and hair clipping
especially). Don't edit the model job's assets; agree on interfaces through `rust/docs/fighter-rebuild/README.md`.

## Rules

- The local LLM lead (Qwen, via Hermes) has been doing animation work; **you own animation now**. Read its latest
  HANDOFF state, build on what's good, and replace what isn't.
- Machine: 32 GB RAM, one 12 GB GPU shared with the local LLM server (Basalt). Heavy jobs (release builds, Blender
  extraction over the Mixamo library, GPU renders) **one at a time**; GPU work with Basalt unloaded (`POST
  http://127.0.0.1:18140/v1/unload`, run, `/v1/load`); after ComfyUI jobs `POST http://127.0.0.1:8188/free`. Keep
  release builds light (`-j 2`) and check that no other cargo/rustc/nvcc build is running.
- Commit in checkpoints with clear messages; never leave hours of uncommitted work.
- Don't change the combat simulation's gameplay (frame data, hitboxes, damage): it's ported frame-exact from JS and
  locked by parity tests. Animation follows the sim, never the other way round.

## Deliver and stop for review

`rust/docs/animation-rebuild/README.md`: what changed, the checker report (before and after), JS parity results, the
moves you replaced and why, before/after frame strips and short clips for representative moves, and an honest verdict
(what's awesome, what's weak, what you'd do next). Then stop for the user's review.
