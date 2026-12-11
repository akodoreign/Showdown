# Real Mixamo writer smoke — local authoring host only

**2026-12-11: real import verified for this one take, 15 installed roster bodies and both writers (30 records).** Blender extracted 67 joints: 65 namespaced body joints plus the unprefixed LeftEye and RightEye. Both eyes are required on this specific source, not added to any target. Source arrays retain the original joint order; output checks use the exact 65 target names and hips position. Eight lightweight tests passed. This is not release acceptance. From the Showdown checkout root in Git Bash:

```sh
PY='C:/AI/StabilityMatrix/Packages/ComfyUI/venv/Scripts/python.exe'
"$PY" -B tools/motion-bake/real_smoke/smoke.py --dry-run
"$PY" -B -m unittest discover -s tools/motion-bake/real_smoke -v
```

**Lead only, when scheduled for the shared heavy slot:**

```sh
C:/AI/StabilityMatrix/Packages/ComfyUI/venv/Scripts/python.exe -B tools/motion-bake/real_smoke/smoke.py --run-with-shared-queue
```

This command acquires the host's existing `showdown-heavy-queue/heavyq.py` lock and releases its own unique job in `finally`. No steal/force; timeout or loss of lock means stop. Do not wrap this command in a second acquisition or run the individual commands in the plan by hand. It allows one Blender process (background, factory startup, one thread, no render), followed by two independent writers per fighter **serially**. Before each subprocess it requires 9 GiB available, no competing Blender/cargo/rustc/nvcc and its own lock. This does not replace lead coordination or grant permission to overlap another job. No change to Basalt.

## Inputs and evidence

- `C:/AI/mixamo-hf/animation/00041fd3325430d72c5a947e1171de3b.fbx`: original local `jasongzy/Mixamo` dataset asset, revision `b1c7f4975ea3261d3d0aa2379f6e24754ccde9d8`, SHA-256 `5b5c0156877d3b84ba7a9b7d50fdb02a5bda5a4c8fc504339db26484b0f47f4f`. The 32-character identifier is **not** the content hash. Preflight joins the local HF download metadata (revision and etag), actual bytes and dataset frame index (66). In these pinned bytes it checks binary FBX magic, `mixamo.com` stack marker and the exact 65 model labels. This is not an FBX evaluator, inference of a move name, or rights clearance. No network, secret, or catalog write is needed.
- Runtime `ROSTER` IDs are read with Node and reconciled with `art/True3d/roster-receipt.json`. All 15 installed body bytes are hashed and actual skin labels are compared with the canonical 65-joint set, including finger tips, head top, and toe ends. This case samples **all** extracted bones, not just bones that had direct FBX curves. Other takes with 62 sampled joints require a different documented expectation; a missing joint is never normalized away here.
- Each invocation prints its **new** `%LOCALAPPDATA%/hermes/cache/scratch/mixamo-smoke-*` directory. Dry run writes only `plan.json` (pins, exact labels, roster and subprocess argv). It does not acquire a lock, start Blender, stage the FBX or generate or reuse tracks. The real path stages a verified byte-identical scratch FBX, deletes that copy after import, and runs the checkout's `extract.py`, `retarget.py` and `retarget-vector.py` directly. No batch wrappers, prior native records or installed motion pack are inputs. Do not publish the extraction, FBX or scratch records.
- The verifier checks the actual source hash, action, clocks and motion; exact `.quaternion` and `Hips.position` target labels, target SHA, all key times and finite values; quaternion norms and sign continuity. It reconstructs global rotation changes for non-IK joints, measures FK ankle endpoints against source-derived leg targets, independently checks scaled root travel and the workspace-corrected hip translation, and compares both writers at every joint and time (quaternion sign invariant). The matching tolerances are `3e-5` radians and `3e-5` model metres. A failed numeric check is evidence to inspect, not permission to loosen a tolerance, skip a fighter or rewrite a hash.
- Only a complete real run writes `verified.json` with extraction digest and per-writer output hashes/measurements. On error see `failed.json`, `plan.json` if available, and `process.log` after subprocess launch. Scratch is temporary; the lead may retain the numerical receipts outside the checkout. The unit tests use a three-key synthetic source with a real GLB; neither their success nor a dry-run receipt is real import evidence.

Even a verified result is limited to **one source take × both writers × these installed bodies**. It is not a whole-bank rebake, a test of a future body hash, deform/weight/contact or visual approval, 60 Hz game playback, asset installation, or a release gate signoff.
