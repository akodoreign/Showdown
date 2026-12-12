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

**Next:** review HipSurface64, DigitCross67 and Spine67 results when available. Improve the center hip transition without dragging the opposite thigh; try coordinated neighboring weight changes, not another unconstrained blur. Measure per-face reversals and exact crossing pairs, not just extrema. Recheck all six HipStress64 poses through entry and return, crouch and guard, and replay real motion. Compare matched visual boards. Check candidate dependencies before merging. No runtime or wardrobe acceptance yet.

`take68.py --run` is pinned to arm68-2 and uses the shared queue. `skin68.py <fresh-work-dir>` checks that run. `hip69.py` currently expects scratch `nat68-rb5d32u6`; if pruned, reproduce take68 and point the diagnostic to the verified fresh directory. FBX SHA-256 `5b5c0156877d3b84ba7a9b7d50fdb02a5bda5a4c8fc504339db26484b0f47f4f`. Re-pin scripts to the exact next export and rerun both writers, not a metadata substitution.

For each subsequent fighter append: ID/version, original and approved surface hashes, candidate path/hash, test commands and evidence, failed approaches, open gates and next action. Never copy sign-off or vertex IDs between fighters.
