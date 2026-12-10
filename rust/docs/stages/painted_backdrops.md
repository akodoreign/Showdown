# Painted backdrops on every stage (native port, 2026-12-10)

The Tomb-only painted pilot (7872af6) now backs **all eleven installed stages**.
Per the recorded decision in `rust/docs/briefs/2026-12-09-shadow-and-grounding.md`
§5 ("quality over speed"): painted 2.5D stages are the **default**; the Hunyuan3D
dioramas are an **opt-in** (`--stage-mode 3d`, saved setting `stage_mode`) and the
**automatic fallback** whenever a painted set fails to load — the same ladder as
`js/arena.js:80` ("painted stage missing, using the 3D diorama").

## How a stage resolves (rust/crates/app/src/runtime.rs)

1. **Painted (default):** `assets/stages/{id}.webp` + `{id}_depth.png` + calibrated
   `top`/`bot` slopes from `stages.json`, drawn by `backdrop.wgsl` over the hidden
   diorama bounds (bounds also carry shadow-debug geometry and lane support).
   Fighters seat on the analytic Y=0 plane (`lift=false`), as in JS painted mode.
2. **Diorama fallback:** any load failure of the atomic painted set (missing file,
   corrupt PNG, constant depth, aspect mismatch, uncalibrated slopes) warns on
   stderr and draws the GLB diorama with lane-support lift — unchanged pre-port look.
   Missing GLB too ⇒ authored still quads (`stage_still`) ⇒ solid fog colours.
3. **Opt-in:** `--stage-mode 3d|diorama` (or `paint|painted`) for one launch; the
   value seeds fresh saves and persists in `%LOCALAPPDATA%\RokuganShowdown`.
   Legacy save files without the field default to painted (`#[serde(default)]`).

## Per-stage verification (2026-12-10)

Every stage: paint 2688×1088, depth 1344×544, all four art files git-tracked.
CPU pan witness = 2 m camera translation → scenery ΔU at the depth map's p90/p10
(upper half); GPU witness = |original − inverted-depth| bytes over the top third at
rest vs panned. Both `--ignored` GPU witness tests were re-run on the exclusive lane
and pass: `painted_catalog_stages_responds_to_depth_and_pan` (all ten catalog
stages) and the shipped pilot `painted_pass_responds_to_depth_when_camera_pans`.
Smoke PNGs: `--smoke-frames 240 --arena {id} [--stage-mode 3d] --png ...`, all rc=0,
zero fallback warnings in painted mode.

| Stage | CPU pan ΔU near/far | GPU Δ rest/pan | Status |
|---|---|---|---|
| kaiu_wall | 0.0379 / 0.0124 | 4 / 1,824,672 | ported + verified (painted & 3d PNGs) |
| kakita_garden | 0.0423 / 0.0266 | 4 / 4,914,627 | ported + verified |
| dragon_monastery | 0.0225 / 0.0124 | 44 / 5,174,498 | ported + verified (see apron note) |
| lion_ford | 0.0298 / 0.0124 | 4 / 3,476,880 | ported + verified |
| phoenix_temple | 0.0451 / 0.0124 | 10 / 4,241,361 | ported + verified |
| scorpion_rooftops | 0.0324 / 0.0124 | 6 / 1,702,857 | ported + verified |
| unicorn_steppe | 0.0173 / 0.0124 (WEAK) | 1 / 2,245,684 | ported + verified; narrow CPU depth percentiles — see note |
| river_bridge | 0.0445 / 0.0173 | 10 / 3,304,721 | ported + verified |
| squid_shrine | 0.0225 / 0.0124 | 28 / 7,352,790 | ported + verified |
| plains_of_thunder | 0.0345 / 0.0124 | 11 / 3,932,743 | ported + verified |
| tomb_of_iuchiban | 0.0266 / 0.0124 | (pilot test) | unchanged; pilot GPU witness still passes |

Fallback ladder e2e (scratch `ROKUGAN_ROOT`, corrupted/missing depth copies):
missing depth ⇒ `app: squid_shrine painted backdrop unavailable (...); using the
diorama` + diorama PNG; corrupt depth ⇒ same warning (`Invalid PNG signature`) +
diorama PNG; intact set ⇒ painted with no warnings. All rc=0.

Evidence: `%TEMP%/../Local/hermes/cache/scratch/showdown_painted/` (sweep PNGs +
stderr logs, `cpu_witnesses.txt`, `gpu_witnesses.txt`, `fallback_*.png/.log`).

## Honest parity gaps vs the JS reference (js/backdrop.js, frozen v0.91.2)

The native shader is a faithful port of JS **depth-map mode** (`makeBackdrop`
with `useLayers=false`, i.e. what JS itself draws on `?parallax=depth` or when
layer textures fail): identical reference camera (PAINT_EYE = REF), K_INV=2.0
decode, DF=15/KC=0.12 far fold, 72/8-step-equivalent march+bisect (24+5 native),
edge mirroring, sky fade above the top row, apron ping-pong fold with straight
columns and viewer-side darkening. Known deviations, documented not forced:

1. **Layered mode is native.** It composites `{id}_middle.webp`/`{id}_far.webp`
   with independent `middleFollow`/`farFollow`; calibrated depth remains the
   fallback. `tomb_of_iuchiban` and `kaiu_wall` subscribe to the layered shader's
   far-color hook. Trap and siege light is masked behind the middle plate,
   never writes effect depth, and is not drawn by depth or diorama mode. The
   renderer schedules samples on the CPU from unfrozen match ticks. Kaiu keeps
   the JS particle recipe, in bottom-up far UV; Tomb uses the authored top-down
   anchors and boss-phase wake. No wall clock or combat RNG drives either effect.
2. **No load-time depth smoothing.** JS runs an edge-preserving blur into a
   half-float texture to remove 8-bit terracing ("stair-stepped poles"); native
   samples raw R8 with linear filtering. Parked: changing the pilot-validated
   texture path risks regressing the shipped Tomb look; flagged for a follow-up.
3. **dragon_monastery apron.** JS uses `APRON = { dragon_monastery: [1.6, 2.4] }`
   (frozen table in js/backdrop.js:57); native folds a fixed 2.6 m band with no
   x-offset, as the pilot shipped for Tomb (Tomb has no APRON entry, so it matches
   exactly). Only dragon_monastery's foreground floor fold differs slightly from
   the JS reference; smoke PNG shows no seams or artifacts. `stages.json` carries
   no apron field — adding one would be new calibration, not a port.
4. **unicorn_steppe depth art.** Its upper-half 8-bit percentiles are narrow
   (p90=2, p10=1 → 0.0049 U over 2 m; below the Tomb pilot's 0.01 U richness
   gate). The GPU witness still shows a strong pan response (2.2 MB inverted-depth
   delta), so it renders with parallax, but the authored depth map has less range
   than the other ten. Not "missing" — flagged for art review; nothing fabricated.
5. **`projectFloor: false`** (scorpion_rooftops, kaiu_wall) now gates native layered
   floor texture reprojection, as in JS. The native analytic floor still receives
   combat shadows and writes its usual bounded depth.

## Packaging (rust/tools/package_native_windows.py)

The allowlist and runtime audit require `{id}.webp`, `{id}_depth.png`,
`{id}_middle.webp`, and `{id}_far.webp` for every stage, plus each non-Tomb GLB.
Both effect sources are compiled into the renderer. The packager includes the
Tomb shader in its source snapshot, not in the runtime art payload.
