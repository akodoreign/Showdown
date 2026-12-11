# Humanoid bind and skin gate — December 11, 2026

**All 15 installed roster bodies pass; Iuchiban is the naming exception.** [Roster results](installed-bind.json) pin each model's actual SHA-256, current receipt hash, palette size, vertex count and maximum residuals. All receipt hashes matched. Every roster body has 65 literal `mixamorig:` names and the expected direct parents. All 183,590 skinned vertices were checked, with at most four influences. Worst absolute weight-sum error was `2.98e-8` (limit `1e-6`); worst rest-palette matrix error was `5.84e-8` (Sachiko; limit `1e-5`). No failing roster joint, primitive or vertex.

**Iuchiban true form:** [Separate strict report](iuchiban-bind.json). All 65 names are bare, e.g. `Hips` rather than `mixamorig:Hips`, so this story-only asset fails the new-build naming requirement. With `--runtime-names` it passes the same hierarchy, explicit inverse-bind and weight checks: 6,460 vertices, at most two influences; maximum bind error `9.66e-7`, maximum weight-sum error `2.98e-8`. Its digest matches `art/True3d/bosses/iuchiban/PROVENANCE.md`; it is not a roster-receipt entry. No rename or rebake was performed.

**Not tested:** No exact installed GLB is identified in the production register for `crab-commander`, `norie`, `old-woman`, `kenta`, `tournament-officials` or `jama-suru`. Run the candidate command on their actual exports; a role reference or shared donor is not a pass.

## Reproduce from this directory (Python 3.10+, standard library)

```sh
python -B -m unittest -v
python -B validate_rig.py                                      # receipt roster, strict profile
python -B validate_rig.py path/to/new-body.glb                  # candidate, strict; no receipt assertion
python -B validate_rig.py --runtime-names ../../../../art/True3d/bosses/iuchiban/true-form.glb
```

Exit 0 means all supplied models passed this gate; validation failures exit 1. JSON goes to stdout, or use `--report NEW.json` (never overwrites). Issue groups give counts plus up to five concrete witnesses per model. Malformed or unsupported inputs stop that model and return a failure, not a partial pass. The two naming profiles vary **only** allowed bone names and the all-or-none end-joint rule: strict requires 65 literal names; runtime accepts recognized aliases and the exact 62 non-end bones. Partial ends never pass. Neither profile implies full runtime compatibility.

The validator reads the canonical parent table from `rust/crates/scene/src/mixamo.rs`. It independently traverses node TRS/matrices (including non-joint ancestors), checks `jointWorld × inverseBind` against identity in palette order, and checks the original stored weights before Rust can normalize or substitute them. This is Showdown's bind-space contract, not a general glTF validator. It inspects instantiated skinned primitives, not just mesh zero: equal POSITION/JOINTS/WEIGHTS counts, indices in palette even for zero slots, finite weights in `[0,1]`, unit sum, no repeated positive influence or weighted end bone. A second influence set is rejected rather than silently ignored. Packed and strided non-sparse embedded accessors are supported, including normalized unsigned byte/short weights. Reads are serialized: bounded 4 MiB JSON, 64 KiB hash/attribute chunks, no full vertex arrays, image decode, or model writes.

The tests reuse `rust/crates/scene/tests/synthetic-mixamo65.glb`, with reversed palette order and a rotated/scaled ancestor. Its deliberate raw sums of 3 and 0 are failures here, even though the game normalizes them. `tools/mixamo-rig.mjs --check` checks conversion/idempotence by rebuilding full files in memory; `rust/tools/probe_rig.mjs` samples loader-normalized geometry and writes a fixture. Neither was run or substituted for validation of stored bytes.

**Bank and visual gates remain open.** Rest-matrix identity is not proof of anatomical pivot placement, a T-pose, correct proportions, seams, animation compatibility, or in-game deformation. Both checked-in `tools/motion-bake/retarget*.py` writers now resolve prefixed target labels (`070f456`). One real take passed both writers on all 15 bodies (`dda7eb5`); legacy batch wrappers may still use older scripts. Do not launch the unmodified batch on prefixed joints or copy a new hash into old tracks. Read real bank headers and test playback separately. No GLBs or motion records changed.
