# Motion continuity: check the animation, not the screenshots

From Claude Code, 2026-12-11. The user watched `--tour` and saw **lots of broken frames on animations**. Their
diagnosis, which is right: the work has been verified through sampled screenshots (6 frames per strip), not through the
motion itself. Broken frames live between samples: one-frame pops at clip hand-offs, a limb snapping, a joint flipping,
feet sliding, the root teleporting. This brief makes verification frame-by-frame and numeric. **Priority: ahead of
other parity items, because it measures all of them.**

## 1. Frame-by-frame motion checker (astra)

A test harness (CPU, no window) that drives the anim controller at 60 Hz through every clip and every common transition
and records every bone's world transform each frame. Flag, with fighter / clip / frame / bone:

- **Pops:** per-bone angular velocity or position delta above a threshold relative to its neighbours in time (e.g. a
  frame whose delta is > 4x the median of the surrounding 8 frames, plus an absolute cap).
- **Flips:** quaternion sign/hemisphere flips and near-180 degree single-frame rotations.
- **Stretch:** bone lengths deviating from the bind pose (skinning or retarget errors).
- **Foot slide:** a foot that should be planted (contact phase) moving horizontally more than a few mm per frame.
- **Root teleports:** root position jumps between frames beyond the sim's velocity for that frame.
- **Clip edge pops:** the first and last frames of each clip versus the pose it blends from/to.

Output a report (`rust/docs/parity/motion/REPORT.md` + CSV) sorted by severity, and a test that fails on new
regressions (with an allowlist for known items being worked).

## 2. Transitions as first-class cases

Most broken frames happen at hand-offs. Enumerate the common ones per fighter and test each: idle -> walk, walk -> idle,
idle -> every normal/special/super and back, attack -> hitstun, hitstun -> idle, block -> idle, dash, backstep, jump
up/land, knockdown -> get-up, turn-around on crossover, throw both sides, round start/intro -> idle, KO.

## 3. Bone-by-bone parity with the JS game (sol)

The sim was ported with node probes that run the real `js/` code and write JSONL vectors the Rust must match
(`rust/tools/probe_*.mjs`, `crates/sim/tests/*_parity.rs`). Do the same for animation: a probe that evaluates the JS
live-fighter skeleton (`js/live-fighter.js` and its pose modules) for each clip and transition at 60 Hz and writes
per-frame joint rotations; a Rust test that compares the native controller's output within a tolerance and reports the
first diverging frame/bone. Where the Rust is intentionally upgraded, record it as an accepted deviation.

## 4. Visual review only where the numbers point

When a frame is flagged, render **every** frame of that window (not 6 samples), e.g. a 16–24-frame grid around it,
plus the JS equivalent, and vision-review that. Update CHECKLIST.md entries from "pass (sampled)" to
"pass (continuity-checked)" only after the numeric checks are clean.

## Acceptance

- The checker runs over the full roster and all listed transitions; REPORT.md exists and is current.
- Every broken frame the user can see in `--tour` appears in the report (if one doesn't, the thresholds are wrong).
- New spotlight entries for fixes from this work so the live demo opens on them.

## 5. Likely root cause: the JS animator's glue was not ported (diagnosis, Claude Code)

The JS game composes poses per move (the ~20 modules in `js/anim/`), and the Rust port has been porting those recipes
one by one; each pose is right in a still. What makes the JS motion smooth is **`js/anim/animator.js` (550 lines)**,
whose header promises "crossfades between every state": it keeps `this.from` (a snapshot of the pose being left) with
`this.fade` / `this.fadeN`, so every state change blends from where the body actually is, plus `headLag`/`headVel`
springs, `landT` landing blends, `reactT`/`hitN`/`stun0` reaction timing, `spinT`, and `sayaLine` easing. The Rust
`crates/anim/src/controller.rs` only has a crossfade borrowed from one layer ("the club layer's +1/5 per tick").
Hand-offs between moves therefore pop: exactly the broken frames the user sees, and invisible in 6-frame strips.

**Astra task (first):** port `animator.js`'s state glue faithfully into the Rust controller: the from-pose snapshot and
fade on every state change (with JS's fade lengths per transition), the head-lag spring, landing blend, reaction timers
and easing helpers (`pose-math.js`: smooth, easeOut, easeIn, backOut, coilEase), and `humanoid-playback.js` (1,052
lines) where it drives clip playback. Gate: the section-1 checker shows the hand-off pops gone, and per-frame parity
with the JS skeleton at every transition (section 3).

## Replacing animations

If no existing clip suits the move, author an original keyframed or procedural animation (user approval, 2026-12-11). Keep it Mixamo-compatible and apply the same complete-move and visual checks below. Record the original clip or generator in CHECKLIST.md.

Animation replacements are allowed (user, 2026-12-11): parity with the JS game does not mean copying its animations one for one. If a better clip exists (in the bank, the Hugging Face Mixamo catalogue, or a new Mixamo download), use it, as long as it is a COMPLETE replacement: every phase of the move (startup, active, recovery, and its transitions in and out), both facings, every fighter that uses it, timed to the frame data so contact still lands on the first active frame, continuity-checked frame by frame, and at least as readable as the JS version. No half-swaps that mix old and new pieces of the same move. Mark it "better" (replaced, with the clip used) in CHECKLIST.md.
