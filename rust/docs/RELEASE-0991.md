# Rokugan Showdown .991 — native Windows x64 release register

User target: full GitHub release `v0.99.1`, tagged source, verified full offline Windows x64 ZIP and SHA-256 sidecar. Local candidates are not releases. Work on `Qwen-4-test`, preserve the frozen JS baseline and unrelated edits. No premature tag, no force push, no overwriting existing releases. Check current HEAD, CI, working tree, HANDOFF, CHECKLIST and evidence before each pass. Record verified checkpoints and unresolved issues here.

## Verified checkpoint — December 11, 2026 (base `9410cd1`)

- Fixed a Mixamo batch provenance gap: `batch-native.py`, `refresh.py`, `fit-packs.py` and `packs.py` now select the extractor/writers beside the invoked checkout script rather than an older `work/mixamo-native` copy. Roster-consuming wrappers resolve the same checkout's roster; the caller's private asset paths are unchanged.
- Verification: `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake -v` passed all 7 tests, none skipped. Scratch dispatch tests inspected the actual subprocess arguments without launching Blender. The vector pack worker baked a two-frame fixture against the installed Natsuko GLB; its entire decoded record equaled the direct writer's, including tracks and target SHA. No production clips, GLBs or videos were written. This is not a new real-FBX or full-bank acceptance run.
- Next: reserve the shared queue before a fresh applicable-bank bake against a rebuilt export. Verify hashes and playback on the resulting records, not previously cached tracks. Story pilot and final acceptance remain open.

## Verified checkpoint — FBX joint extraction (base `4da83b3`)

- Fixed a silent overwrite before retargeting: `extract.py` now rejects two imported bones that resolve to the same joint, including collisions introduced by `--aliases`. The error identifies both original names. Numbered colonless names such as `mixamorig12Hips` now resolve to `Hips`; sampling still uses the original Blender bone in import order.
- Verification: `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake -v` passed 9/9 without skips. Two new fixture tests cover import order, original bone identity, namespace and alias collisions. Existing writer tests used the installed Natsuko GLB. No Blender import, full-bank bake, video render or gameplay acceptance was attempted. Next: reserve the shared queue for fresh real-FBX and applicable-bank validation on a rebuilt export.

## Verified checkpoint — fresh source dispatch (base `4da83b3`)

- `refresh.py --fresh-source "Defeated"` now bypasses both the extracted-source cache and target-hash clip skip. Extraction writes to a temporary sibling directory and promotes the result only after success; ordinary refresh and `--force` retain their cache policies.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake -v`: 11/11 passed without skips. Two isolated dispatch tests seeded both caches: the writer consumed the replacement sample despite a matching target hash, and a simulated partial import failure preserved both prior files without invoking the writer. No production FBX import, shared build or render was run. Next: reserve the queue for a real source take against a rebuilt export; full-bank and playback gates remain open.

## Verified checkpoint — exported Mixamo hierarchy (base `4da83b3`)

- `tools/motion-bake/real_smoke/smoke.py` now checks the direct parent of every named skin joint during target preflight, independently of palette order. Matching labels alone no longer admit a finger tip attached to the wrong hand or to two parents.
- Read-only roster check: running `smoke.target` for every fighter in `art/True3d/roster-receipt.json` verified the recorded byte hashes and 65-joint topology on 15/15 installed GLBs. `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake/real_smoke -v` passed 9/9 without skips, including both reparenting faults. This is structural evidence for those bytes only; weights, rebuilt-export rebakes, full-bank playback and story approval remain open. No heavy job or asset write.

## Verified checkpoint — exported skin weights (base `4da83b3`)

- Read-only command: `python -B tools/motion-bake/real_smoke/weight_audit.py`. All 15 receipt-pinned installed GLBs passed across 183,590 skinned vertex records. Every joint index was within its skin palette; every weight was finite and nonnegative. The largest absolute deviation from a unit sum was `2.9802322387695312e-08` (float tolerance `1e-5`). The checker rejects additional influence sets rather than ignoring them.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake/real_smoke -v`: 13/13 passed, none skipped. New cases exercise interleaved strides, second-vertex corruption, integer normalization and truncated views. This checks numeric validity, not anatomical weighting or deformation. Repeat on each rebuilt export before its fresh bank bake and playback review. No build, render or production asset write.

## Verified checkpoint — parent-relative rest pose (base `4da83b3`)

- `C:/AI/comfy-3d/venv/Scripts/python.exe -B tools/motion-bake/real_smoke/rest_audit.py` compared exported node transforms to poses reconstructed from the inverse binds, including terminal finger joints. All 15 receipt-pinned installed fighters passed all 64 parent-relative transforms each. Largest absolute matrix-element error: `1.16348267e-07` (Yosai; tolerance `3e-5`). A common root transform cancels: this does not establish absolute units or root placement.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake/real_smoke -v`: 16/16 passed, no skips. New controls cover column-major matrices, rotated/scaled TRS, displaced or twisted finger tips, and invalid quaternions. Shared queue lock present; no build, Blender job, or asset write. Repeat on rebuilt exports before fresh source rebakes and playback.

## Verified checkpoint — inverse-bind byte ranges (base `4da83b3`)

- The Mixamo smoke verifier previously read matrices beyond a short buffer view if adjacent bytes existed in the GLB. `real_smoke/verify.py` now bounds the read to the declared view, embedded buffer and BIN chunk, honors both offsets, and rejects non-finite matrices before inversion.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake/real_smoke` passed 21/21; discovery in `tools/motion-bake` passed 11/11, no skips. Five new tests cover column-major decoding at nonzero offsets, view overrun, buffer padding, external data and NaN. Re-ran `real_smoke/rest_audit.py`: all 15 receipt-pinned installed exports passed, with 64 relative transforms each and maximum error `1.16348267e-07`. No build, asset mutation or heavy job. This does not verify a rebuilt export or its playback.

## Verified checkpoint — whole-skeleton rest placement (base `4da83b3`)

- `C:/AI/comfy-3d/venv/Scripts/python.exe -B tools/motion-bake/real_smoke/scene_bind_audit.py` checked every active skinned mesh against its joints using scene transforms and exported inverse binds. All 15 hash-pinned installed fighters passed 65 rest skin matrices each; largest absolute difference from identity was `5.84125517e-08` (Sachiko, tolerance `3e-5`). Unlike parent-relative checks, this detects an entire skeleton displaced relative to the mesh. A transform shared by both cancels; this is not a physical-unit or animated-deformation check.
- `-B -m unittest discover -s tools/motion-bake/real_smoke -v`: 25/25 passed; `-B -m unittest discover -s tools/motion-bake`: 11/11 passed. Four new controls cover a transformed common parent, shifted skeleton, second mesh and unreachable joint. Shared queue lock present; no build, render or asset update. Repeat on rebuilt exports before fresh FBX bake and playback.

## Verified checkpoint — export scale (base `36350f7`)

- `C:/AI/comfy-3d/venv/Scripts/python.exe -B tools/motion-bake/real_smoke/height_audit.py` measured the +Y extent of the active body mesh from decoded POSITION bytes and scene transforms. All 15 installed GLBs matched both receipt hashes and their recorded export heights (1.70179999–1.97353923 m; maximum measured discrepancy 0 m). The comparison uses `height_m`, not the runtime fighter height or accessor bounds.
- Same interpreter, `-B -m unittest discover -s tools/motion-bake/real_smoke`: 28/28; discovery in `tools/motion-bake`: 11/11. Controls cover interleaved data, scaled/translated parent, misleading bounds, a 100× unit error and buffer padding. This checks current export scale against receipts, not FBX retarget scale or gameplay. Repeat on rebuilt bytes before queued real-source rebakes. No heavy job or production asset change.

## Verified blocker — motion bank target hashes (base `0e127b6`)

- `python -B tools/motion-bake/real_smoke/bank_provenance.py` exited 1: all 1,005 installed records across 68 manifest clips and 15 roster fighters had a `targetSha256` different from the SHA-256 of the corresponding installed GLB bytes. The audit includes installed fits outside a clip's preview cast. This establishes a provenance failure, not a visual playback verdict; source hashes were not cleared by this run.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake/real_smoke` passed 31/31. Controls cover changed GLB bytes with an unchanged receipt, wrong source hash, missing cast records and extra installed fits. No assets modified. Next: reserve the shared queue, bake from real sources against the rebuilt exports into a separate candidate bank, and check target hashes and both-facing playback before replacement. Do not repair metadata in place.

## Verified checkpoint — reject invalid bind data before baking (base `0e127b6`)

- Both production retarget writers now check inverse-bind type, palette length, byte ranges and finiteness before skinning. Previously a short declared view could silently borrow bytes from the rest of the GLB. The smoke verifier remains independent of the writer implementation.
- `C:/AI/comfy-3d/venv/Scripts/python.exe -B -m unittest discover -s tools/motion-bake -v`: 11/11 passed; discovery in `tools/motion-bake/real_smoke`: 31/31 passed, no skips. Both writer subprocesses rejected a temporary Natsuko export with its view shortened by four bytes but all original BIN bytes intact; neither wrote a record. Both baked the two-frame fixture on the unmodified installed export with its receipt hash. No production asset write or heavy job. Fresh real-source bank rebakes and both-facing playback remain open.

## December 12 — release direction and active blockers (base `0e127b6`)

- The user authorized publication **after feature completion**. Realism is the art target. The approved Dragon’s Breath look is the procedural study `Documents/Showdown-Dragon-Breath-Study.mp4` (source `scratch/pyro16.py`), not the illustrative brushes. Carry that look into the game and verify both sides and HUD before promotion. Keep illustrated reels for YouTube only. No local generative models for production; use authored work and local integration, rendering and tests. Keep Basalt paused.
- The Same Courtesy: `scratch/encounter-visible11/run-939066c8ed004977ad16eaef166b925b` passed the muted moving-pattern window test, resize, termination and restoration after allowing the initial host paint to settle. Separate handoff harness: 3/3 passed. Neither proves the real voiced film, audible output, or playable fitted costumes. All three assets remain outstanding.
- CI run `48897134554` failed: Windows and Ubuntu controller test threads overflowed their stacks; macOS produced 18,440 non-special packets with a different floating-point hash. Resolve and verify at the release SHA. Do not retag or publish a partial build.

## December 12 — Mixamo smoke plan now pins the bind decoder (base `6851620`)

- Both writers import `target_binds.py`, but the smoke plan omitted its hash. The plan now includes it in the before/after drift check. A scratch mutation of only that dependency reproduced the false pass before the fix; the real_smoke suite then passed 32/32 without skips.
- Real `smoke.py --dry-run`: 15 receipt-matched installed skins, 30 writer jobs planned, none launched (shared queue occupied). Verified the stored decoder SHA-256 against checkout bytes: `7f8b5f948f767df27ce53c14d941448cd23a64f6b52d6bbb909a98399a0b2779`. Evidence: `C:/Users/akodo/AppData/Local/hermes/cache/scratch/mixamo-smoke-2e3zt5at/plan.json`. This does not clear fresh rebuilt-export, full-bank, or playback acceptance.
- CI update: Rust port run `49020297268` succeeded at `68516204604e803a834ff5136a17fed15cb8978a`; it covers that commit, not the working tree or a final release SHA.

## Verified checkpoint — real Mixamo source import in isolation (base `1cafd5d`)

- `C:/AI/comfy-3d/venv/Scripts/python.exe -B tools/motion-bake/real_smoke/source_only.py` acquired and released the shared slot. Blender 5.3.0 imported the pinned FBX `00041fd3325430d72c5a947e1171de3b` and evaluated `Armature|mixamo.com|Layer0`: 66 samples at 60 Hz across 67 imported joints. Source SHA, finite transforms, quaternion norms, sample times and nonstatic hip translation/rotation passed the existing extraction verifier.
- Evidence: `C:/Users/akodo/AppData/Local/hermes/cache/scratch/mixamo-source-6dg9_jw1/` (`verified.json`, `blender.log`, `extracted.json`). Reopened extraction SHA-256 `8116341407952d806e95abc27e62654e2221604881ad8e5b62149c622792582e`; verification passed again and rejected a frozen copy. `test_source_only.py`: 2/2 passed (queue denial launches nothing; invalid extraction is not promoted).
- Source import only. All 15 tracked base GLBs were absent in this checkout; none were restored or substituted. Next: once a rebuilt export is available, retarget against its actual bytes, check the applicable bank and review deformation and contact during both-facing playback. No story or release acceptance claimed.

## Exact-source inventory for game-bank rebakes (base `aff3e83`)

- New read-only `tools/motion-bake/real_smoke/catalog_sources.py`: compare a source SHA from one preview record per manifest clip (and the manifest pin where present) to the pinned HF snapshot's metadata; rehash actual FBX bytes before reporting any match. Target GLBs are not needed. Three isolated tests passed: matching and changed bytes, same name with a different pin, and conflicting manifest provenance.
- Real run: 68 folders, 68 distinct witness SHA-256s, 2,453 indexed FBXs, zero exact candidates. This excludes that indexed revision as a byte-identical source for those witnesses; it does not rule out equivalent motion, check every actor, or prove loss of the originals. Evidence: `C:/Users/akodo/AppData/Local/hermes/showdown-0991/evidence/mixamo-catalog-3wgidepr/report.json`, SHA-256 `479d9010d803ccf8c28256f6b44a59e42ecc246a448c32659992441c48a1b384`.
- Recovery worker paused: the documented Downloads intake has neither loose FBXs nor the referenced source packs. Need the current read-only location of the original game-bank FBXs/ZIPs to verify exact bytes before rebaking. No substitutions, builds or production changes. Fighter rebuild and story work remain independent and unapproved.

## Blocking acceptance

- **Every rebuilt humanoid must work with the user's Mixamo library and the existing game motion bank.** The local intake is `C:/AI/mixamo-hf/fetch.py`, with 2,453 source FBXs under `animation/` at intake. Do not ship raw source FBXs. Check the shared 65-joint Mixamo hierarchy, rest transforms, units, finger chains and valid normalized weights on the actual exported files. A clip with 62 animated joints is not permission to drop three terminal bones. Resolve bare vs `mixamorig:` names in the bake tool without ambiguous matches. Prove library import with real source takes, rebake every applicable game clip against each new GLB, verify `targetSha256` from the actual bytes, then run deformation, contact, both-facing 60 Hz and game playback checks. Never relabel old tracks. Preserve old assets through user review per the cast brief.
- Combat, movement, AI, inputs, audio, complete menus, Training, Versus, Arcade, wardrobe and story routes must work. Verify AI changes without hiding unrelated regressions. Check all routes, boss phases, endings, skip/fallback and live demo. Do not equate test counts with visual acceptance.
- Story video: audit against `rust/docs/story-mode/`, actual scene scripts and read-only Traveler sources. Current pilot is NOT approved. The trade chest is a proxy, not the Iron Box. Preserve Mitsue's hidden single heartbeat versus the separate open-heart ending. For reveal, place the patron's overflowing wooden mask box on a stand at dusk, circle the patron and transition into the Tomb. Replace floating cutout edges and repeated portraits in the hall with convincing reflections and distinct geisha, merchant and magistrate disguises. Review scripts, sources, every decoded frame, seams and actual playback under dialogue. Check `C:/AI/showdown-wan/` reports before retrying; never overwrite an active job.
- Serialize all heavy work with the shared heavy queue, no bypass on timeout; never overlap cargo, Blender sweeps, GPU or release jobs. Basalt settings unchanged; use the approved sleep/free/wake workflow. Keep independent light work moving.
- Review and commit scoped changes with evidence. Follow `rust/tools/NATIVE-WINDOWS-PACKAGING.md` (not WebView2), bundle cleared playable assets including wardrobe, test extracted gameplay offline, verify manifest and checksums, required human acceptance and CI at final SHA. Only then publish from that SHA and verify remote tag and release asset digests. Stop once verified, or report any required human decision.
