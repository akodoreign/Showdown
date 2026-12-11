# Fight-parity checklist (live status)

Companion to `rust/docs/briefs/2026-12-10-fight-parity-previews.md`. Status as of HEAD
`547910c` (branch `Qwen-4-test`). The JS game frozen at v0.91.2 under `js/` is the answer key;
the native gallery/render evidence lives in the Hermes scratch root
(`C:/Users/akodo/AppData/Local/hermes/cache/scratch/`, paths below are relative to it).

Verification levels: **MEASURED** = numeric comparison against frozen JS traces/frames,
**CPU-REVIEWED** = CPU-raster boards vision-reviewed, **GPU-ACCEPTED** = rendered on the
merged HEAD and vision-reviewed by the lead. Anything not marked GPU-ACCEPTED still owes a
live-window/GPU pass (RAM reserve gated at the time of writing).

## §2 Foundations (brief order)

| # | Item | Status | Evidence / commits |
|---|------|--------|--------------------|
| 1 | Facing | FIXED — yaw premise refuted; neutral-pose composition repaired | `b0851f3`; MEASURED in `showdown-facing-measure/`. Residuals: Chihaya neck ~4 cm back (open, cosmetic). No JS turn anim exists — planted pivot is a post-parity upgrade. |
| 2a | Locomotion — idle base | FIXED | `b0851f3`; chest bearings within ~3° of JS, ankle gaps ≤0.014 px (`showdown-idlebase/sheets/`). |
| 2b | Locomotion — gait family, block roles, back-hop | MERGED, GPU-ACCEPTED (back-hop airtime CLOSED by measurement) | `891df98` (patch `showdown-blockgait/`, sha `baf2da24…`). Low guard sits 0.214–0.292 m below high (zero on the pin); GPU boards A/C/D in `showdown-gpu-accept/`: guards + Sachiko/Rensei walks PASS. Natsuko back-hop: receipt arc (`fight:backhop-468`) peaks **0.30 m over a 0.267 s window** vs the frozen-JS analytic hop vy0=4.5/60, GRAV=-30/3600 → **0.3375 m / 18 ticks** (`js/fighter.js:218,7,170-173`) — same ballistic shape within ~12% on both axes; the earlier "reads subtle in stills" verdict was montage scale and the 0.067 m figure was frame-0 launch only. Residual tighter amplitude is an optional post-parity upgrade (ADR-012); no sim change without new evidence. Normal-speed readability rides the human-gate window session. Walking yari dip: closed by the weapons merge (row 2d). |
| 2c | Attacks & reactions | FIXED | Hit routing `18a42c4` (heavy→#10024, low→#10021, light→#10005); compositor `53d6f8f` (equipped base + legacy ImpactRecovery #174/#171 + donor overlay; 12/12 torso measurements within 0.00001° of JS; ±5° gate kept, not weakened). |
| 2d | Weapons — mount + playback | Mount FIXED, GPU-ACCEPTED; PLAYBACK MERGED (CPU-REVIEWED; GPU witness owed) | Mount `34b0fdf`: Natsuko yari via HeldProp right-hand bind from the tracked stock JS `Held_Yari` GLB; Mitsue portrait-hair mounted. GPU-ACCEPTED (`showdown-gpu-accept/boards/E-idle-props.jpg`). Playback `3fb2b1e` (patch sha `704d7e79…`, stacked gate 488/0/6/0): walk carry oscillates on the JS distance-driven rock blend (**≤0.001°** pitch error both facings), dash/backstep follow the posed palms (≤0.02° / ≤1.77°), seven blades draw from / return to hip `Hip_Saya` mounts (seated transforms agree 1e-5; Katsuo nodachi stays in hand), disarm drop/pickup observes the sim records with no combat-rule change, Sachiko late Heavy lift matches JS at f42. Lead vision PASS on the lane boards (`showdown-weapons/boards/`). **OPEN:** Sachiko frame-21 contact orientation (spec in weapons HANDOFF §Sachiko), crHeavy/jHeavy routes, production tetsubo mount, blade/saya GLBs not yet in the packaging allowlist, GPU witness. |
| 2e | Outfits by default | AUDITED — implementation next | Read-only audit `showdown-outfits-audit/` (REPORT.md + mapping.csv, 15 fighters): frozen JS **ordinary fights use the same base kit as native** — the gap is 14/15 fighters missing native hair/accessory/weapon/finish binds (Yosai matches); Akuro's Arcade CPU garment is already selected natively but his hair is not mounted; the 15 fully dressed Title looks are separate and all garment packages exist natively (`7462007` equip machinery + MatchSetup.outfits). Implementation lane follows the weapons merge (now unblocked). |
| 2f | Knockdown / wake-up | FIXED, GPU-ACCEPTED | `1e20a1a` (patch `showdown-kd-impl/`, sha `79c92e0c…`): bank #7 launch / #366 fall+touchdown / #350 rise anchors over the procedural base, v2 decoder reused. GPU board A (`showdown-gpu-accept/`): real fall ending supine+grounded, progressive seated→crouch→stand getup, both directions clean. Lethal KO/HUD stays out of the ordinary KD gate. |
| 2g | CPU rhythm | CLOSED — **no defect** | Read-only audit `showdown-cpurhythm/`: 64 matched unscripted matches / 156 rounds / all difficulties + 16 player-control bouts; every logged fight tick equal native vs frozen JS (378k ticks/engine); attack cadence 0.478/fighter-s both engines; witness Natsuko–Sayo seed 7 diff 2 = Sayo 51 attacks / 27 hits identical. Cadence parity proven — human-likeness NOT claimed; do not tune AI to mask presentation gaps. |

## §4 UI parity

| Screen / element | Status | Evidence |
|---|---|---|
| Title | THEMED, typography parity | wave-1 `94bd582`; wave-2 `8a295c2` (exact `Arcade — Road of Blades` / `Versus — 2 Players` form; native-only rows kept styled to spec). Sheet `showdown-ui-wave2/sheets/01-title-default.png`. |
| Character select | FULL PARITY (static art) | wave-2: 15 tiles, BOSS tags, colour-key legends, readable captions; near-identical to JS per lead vision (`sheets/06-character-stock.png`). Live menu actors/portrait glow/sound cues = post-parity upgrades. |
| Stage select | Parity + polish | wave-1/2: painted backplates, lone JS Random hint, Tomb unlock kept (`sheets/10/11`). |
| VS screen | ADDED (static art) | wave-2 split red/blue portrait panel + names/titles (`sheets/14-vs-bust.png`); JS live-fighter VS + real partial percentages = follow-up. |
| Loading | ADDED (indeterminate) | wave-2 cue over a prior redraw, no invented percentages (`sheets/15-loading-in-progress.png`). |
| HUD — KO banner | FIXED | wave-2 removed the centered dimming panel (ROI luma 72.32→127.66 uniform wash) for the high red 一本！Ippon! brush under the clock + toggleable flash (`sheets/ko-native-old-vs-new.png`, lead vision PASS). User-recorded "KO banner greys the fighters" = resolved here; verify live. OPEN: ISSEN super presentation, Iuchiban boss HUD, arena-only (not whole-scene) dim needs a renderer seam. |
| Pause / options / wardrobe screen / training overlay / results + win quote | WAVE-3 MERGED (Partial / Parity-adapted per sheet labels) | `547910c` (patch sha `59df6610…`, stacked gate 488/0/6/0): pause lacquer overlay with red selection over the visible stopped scene; options modal (Audio/Video/Gameplay, sliders, gold flash checkbox, pad preset, binding lists); wardrobe painted-stage picker with gold field + preview on the native equip page; training chrome (input/frame-data/tool columns, chips, legend — wirebox renderer untouched); results/victory quote (clan ribbon, expressive winner, desaturated loser, italic quote, score rows, KO-window footer plaque). Lead vision PASS on all 11 sheets (`showdown-ui-wave3/sheets/`). **Follow-ups:** loser desaturation + score-line presence on GPU, pause tint toward JS near-black lacquer, BOSS tags / P2 border on the wardrobe picker; browser-only Motion library / Move List and screen-shake deliberately not copied (no inert controls). |

## Acceptance owed (GPU / live window)

1. Normal-speed fight review: guard entry/exit, armed hands + props through reversal/stop/rail, back-hop landing (blockgait HANDOFF §Merge risks 2).
2. Back-hop lift measurement — DONE (row 2b): native receipt arc parity with the JS analytic hop within ~12%; the only remaining check is normal-speed readability in the human-gate window session.
3. UI wave-2: live window/GPU, DPI scaling, physical pad, flash comfort, load pacing, intro-audio sync (synchronous loader fires intro voices before the VS hold ends — may need signal handoff).
4. Human-gate session rides: scene player sign-off, far-effects motion review, wardrobe/dynamic looks, story endgame capture (scripts in respective lane HANDOFFs under `showdown-*/`).
5. Weapons GPU witness on the merged HEAD: yari walk/dash/backstep strips, sheath draw/resheath and disarm drop pickups vs JS gallery crops; Sachiko late-lift strip. (Lane evidence is CPU boards + numeric tables; GPU acceptance owed per fight-parity rules.)
6. UI wave-3 acceptance: live-window/GPU composite of all five screens, non-1× DPI, physical pad, results loser desaturation + score-line check.
7. Packaging allowlist for the blade/saya GLBs used by `3fb2b1e` — required before any release-candidate rebuild (`fa66203` covered yari + portrait hair only).

## Evidence & regeneration pointers

- JS answer-key gallery: `showdown-parity-js/out/` (`index.json`, 1,596 strips; `NAMING.md`; rendered from unmodified v0.91.2 + compatible art export `b905259`).
- Native pre-fix capture set: `showdown-parity-capture/out-rust/` (450 strips) + `boards/` (15 fighter boards).
- Post-merge GPU acceptance: `showdown-gpu-accept/` (19 strips on `8a295c2`, receipts in each `strip.json`; boards A–E + `smoke.png`). Note: headless `--png` smoke captures the 3D pass; the egui HUD composite is verified separately (wave-2 sheet `23-hud-ko.png` via the production overlay path).
- Pairing/checklist tooling: `showdown-parity-sheets/` (`production_pairing.py`, `seed_checklist.py`, `REVIEW-PACK.md`, 453 seeded rows; `sheets-production/MISMATCHES.tsv`).
- Triage of the original 91-wrong board set: `showdown-board-triage/TRIAGE.md` + `triage.csv`.
- Per-fix lane HANDOFFs (anchors, trajectories, merge risks): `showdown-hitroute/`, `showdown-idlebase/`, `showdown-ui-wave1/`, `showdown-reactionfix/`, `showdown-kd-spec/`, `showdown-kd-impl/`, `showdown-appearance/`, `showdown-blockgait/`, `showdown-ui-wave2/`, `showdown-cpurhythm/`.
- Native re-capture: `rust/target/release/rokugan-app.exe --preview <fighter> <clip> --facing left|right --frames N --png-dir <root>` with `ROKUGAN_ROOT` set (refuses to overwrite existing strips; contract in the preview-mode lane HANDOFF).