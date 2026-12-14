# tools/motion-bake — motion-pack bake pipeline

Bakes Mixamo FBX source animations into the game's native motion clips
(`showdown.native-motion.v1` JSON, consumed at runtime by `js/anim/native-motion.js`,
stored per fighter under `js/anim/local-motions-pack/<slug>/<fighter>.json`).

Copied verbatim 2026-12-05 from the authoring workspace (`work/mixamo-native/`) per user
direction ("include the motion bake pipeline we made that is license cleared and available
on git"). The scripts are original project code; the baked clips are license-cleared per
`CREDITS.md` and the v0.91.2 motion-pack licensing record (companion workspace:
`outputs/Showdown-motion-pack-prune-2026-12-04/` manifests).

## The chain

1. `extract.py` — Blender headless FBX reader:
   `blender --background --factory-startup --python extract.py -- source.fbx extracted.json`
   → bone names, rest pose, per-frame transforms (7 floats/bone: quat + position).
2. `retarget.py` — **the writer**: `extracted.json` + a fighter GLB → one v1 record
   (`bindLegLength`, `times`, `rootTravel`, `feet`, 62 bone-quaternion tracks + Hips.position,
   and `targetSha256` = SHA-256 of the target GLB bytes). Needs numpy + scipy.
   `retarget-vector.py` — variant with a different pelvis-drop / leg-workspace IK block.
3. `batch-native.py` / `refresh.py` — orchestrators: iterate the fighters in
   `art/True3d/roster-receipt.json` and run the retarget per fighter (`refresh.py` also
   re-extracts via the Blender runtime when a source extraction is missing).
4. `fit-packs.py` — batch fit/verification (stable-order hash compare of evaluated
   rotations, translations, axes and sample times).
5. `fbx-catalog.py` / `packs.py` — catalog downloaded source FBX (they use a vendored
   `io_scene_fbx` parser from the authoring Blender runtime — not bundled here).
6. `summarize.py` — QA montage builder (PIL).

## Name compatibility and lightweight checks

Both retarget writers match the native scene loader's case-sensitive Mixamo names:
`Hips`, `mixamorig:Hips`, numbered prefixes, and their colon-less equivalents.
Matching is for lookup only. Track names, including the root position track, use
the exact target skin labels; the writer hashes the entire unmodified input GLB.
Ambiguous source or target names and missing required bake joints are errors.
Unsampled optional end joints remain in the rig and are not given invented tracks.

From the repository root, run `python -B -m unittest discover -s tools/motion-bake -v`.
Resolver and Natsuko skin/receipt checks use the standard library. With NumPy and
SciPy the suite also runs both writers on the actual GLB with a temporary two-frame
synthetic source. This checks channel binding, not FBX import or gameplay quality.
Invoke these checkout entry points by path from the authoring workspace. The batch
wrappers now use their sibling extractor/writers and the checkout's roster, while
private inputs and outputs stay under the caller's `work/mixamo-native/`. A cached
output or extraction is not evidence of a new bake. Reserve the shared heavy queue
before running a batch. For a fresh take and all its roster fits, run `refresh.py
--fresh-source "Defeated"` from the authoring workspace. Unlike `--force`, this
imports the downloaded FBX again even when an extracted source already exists.

## Notes

- **Re-bake after any model change**: `targetSha256` binds every clip to its fighter GLB,
  so editing a GLB (L4-5 quality pass, U4 renderer work) invalidates that fighter's clips —
  rerun the chain for the affected folders.
- Scripts keep their authoring-workspace absolute paths (`work/mixamo-native`,
  `C:/Users/akodo/Downloads`, the Blender runtime under `work/yosai-cervical/`).
  Parameterizing those paths and/or a Rust rewrite is a post-gate upgrade (ADR-009).
- The full authoring copy (QA batch scripts, `private/` extraction data, render passes)
  stays in the companion workspace; this directory carries the bake chain only.