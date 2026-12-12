# Fighter rebuild | resume here

## 2026-12-12 — Natsuko v003, NOT approved or installed

Read `../COMPLETION-0991.md` and `showdown-fighter-base` → `references/rig-deformation.md`. Finish Natsuko’s rig and motion checks before advancing. Keep her four looks next in checklist order, then Rensei. No video generation or release builds. Basalt stays paused. Traveler is untouched. The owner intentionally recycled the old Showdown roster bodies, wardrobe models and separate shoulder armor; do not restore them, even for tests. Iuchiban is preserved. Historical installed-baseline assumptions in older notes no longer apply.

Authoring root: `~/Documents/Showdown-Fighter-Rebuild/Natsuko/`. Paths below under `Combined61/` unless noted. All are technical trials, not accepted assets. Do not reuse their weights on another fighter.

| File | SHA-256 | Decision |
|---|---|---|
| combined61.glb | `7e9f0ad0d5ea41b719a4e25dfb3f131992badf6b8383c144a14d874698736728` | Same-body hip control. |
| hip63.glb | `630cada8791643db9289a8bf70cb884ca1e1d9f331d191729c36e0afae0a23b0` | Reject broad smoothing. Peak local stretch 6.279× → 2.327× on one take, but opposite hip p95 drag on unilateral raises increased 11.6 → 40.2 mm and 12.1 → 42.1 mm. See `../HipStress64/REPORT.md`. |
| fit66.glb | `6242a3c65ed9bd44b628a8f232d628269ae110df9a4ca65ebc851bd0e20c3236` | Finger trial inherits hip63. Local sharp-fold occurrences 720 → 531, none added in tested poses. Check actual crossings separately. Do not blindly combine Palm62. |
| arm68-2.glb | `dfab121c94c166d1a10e61b3bfb083544f7cd7bcdd3ded57bf56cc8b11155a92` | Retain as upper-body comparison only. Guard shirt pixels 2218 → 1764; no new local edge threshold violations or sharp folds over 66 real and 61 synthetic guard samples. Inherits hip63. See `arm68.py`, `arm68.json`, `fold68.py`. |
| hip69.glb | `cf938c5c6b2e8a57138bba8f4b6109d2340b23040fdd8f6fccb559e0dca4b69e` | Diagnostic only. Restored Combined61 hip rows, adjusted only inside ±15 mm of center, held exterior weights exactly. No new threshold crossings in sampled stress test, but peak wide stretch still 8.56×. Not a solution. |

**Current control:** `control70.glb` SHA-256 `013b0ac50c941471c6b606a69ffba7649f7bf4254309a66df9e78cfbbd9c660d` = Combined61 plus only the arm68-2 elbow change (1,675 weight rows; guard shirt pixels 2218 → 1764). Strict rig clean. `take70.py --run` produced identical records from both writers at 66 samples, SHA-256 `0802f96c9ae7677e9a85c4550f9ccecdcaa2d2978eeb21bbc8f5420a8e2451e4`, scratch `nat70-2qpb7i2i`. No installation. Excludes hip63 and fit66: `../DigitCross67/REPORT.md` found 496 new hand crossing pair-frames despite improved edge ratios. `../HipSurface64/README.md` separates inner hip folds from hand-to-thigh crossings (51 pairs at key 65). Treat older trial metrics as comparative, not clearance.

**Elbow review:** The user notes that the inner bend is natural given the volume under the biceps. Do not target zero visible shirt pixels or erase the crease. Check for tearing, unnatural collapse and intersections in motion. Adding upper-arm bulk is a separate anatomy change, not a weight correction.

**Additional regression gates:** `../Crouch62/README.md` records 17 new hip foldbacks and four severe area losses (29568, 58397, 61330, 64342) on Combined61 vs Bind48; control70 inherits its lower body. Neither Crouch62 trial cleared. Keep the constrained control70 elbow, not Elbow62 alone. Palm62 improved synthetic thumb opposition, but its isolated 66-frame comparison on control70 is still pending. Check face-pair crossings independently of sharp folds before any merge.

**Hip trials on control70 (not promoted):** `hip71.py` coordinated thigh-only redistribution in the central 15 mm each side made no meaningful peak improvement. `hip72.py` moved weight symmetrically toward the pelvis and reduced the take peak 6.279× → 4.355× but added 123/107 reversed faces on left/right raises. `hip73.py` attenuated offending rows to avoid new threshold crossings, but left/right raise peaks worsened to 6.221×/6.242×. Keep control70. Next test independent left/right/pelvis weights together, constraining orientation and opposite travel during fitting rather than attenuating afterward. Use `nat70-2qpb7i2i` for these scripts.

**Next:** review Spine67, Palm71, Knee70 and Contact70 results against this control. Recheck hand crossings on any new fit. Improve the center hip transition without dragging the opposite thigh; try coordinated neighboring weight changes, not another unconstrained blur. Measure per-face reversals and exact crossing pairs, not just extrema. Recheck all six HipStress64 poses through entry and return, crouch and guard, and replay real motion. Compare matched visual boards. Check candidate dependencies before merging. No runtime or wardrobe acceptance yet.

`take68.py --run` is pinned to arm68-2 and uses the shared queue. `skin68.py <fresh-work-dir>` checks that run. `hip69.py` currently expects scratch `nat68-rb5d32u6`; if pruned, reproduce take68 and point the diagnostic to the verified fresh directory. FBX SHA-256 `5b5c0156877d3b84ba7a9b7d50fdb02a5bda5a4c8fc504339db26484b0f47f4f`. Re-pin scripts to the exact next export and rerun both writers, not a metadata substitution.

For each subsequent fighter append: ID/version, original and approved surface hashes, candidate path/hash, test commands and evidence, failed approaches, open gates and next action. Never copy sign-off or vertex IDs between fighters.
