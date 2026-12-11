# Make-It-Animatable v2: local Showdown rigging CLI

**Install status (2026-12-11): CPU-verified; first GPU acceptance run pending.** Use this as an authoring tool for story NPCs (Commander, Norie, the old woman, officials, masked attendant / Jama Suru), future fighter candidates and Traveler humanoids. Do not replace an approved fighter or ship an NPC based on a green export alone.

## Run on the shared workstation

Install root: `C:\AI\make-it-animatable`. From PowerShell:

```powershell
cd C:\AI\make-it-animatable
# Safe while Basalt serves: validate input + dependencies, without loading a model.
.\.venv\Scripts\python.exe rig.py inputs\shared_male_source.glb --out runs\single --check
# List and validate the three-job queue; no HTTP requests to Basalt.
.\.venv\Scripts\python.exe gpu_batch.py
# Only at end of turn. Launch detached, then end the turn.
Start-Process -WindowStyle Hidden -WorkingDirectory 'C:\AI\make-it-animatable' -FilePath 'C:\AI\make-it-animatable\.venv\Scripts\python.exe' -ArgumentList 'C:\AI\make-it-animatable\gpu_batch.py','--fire'
```

For a single character **only when the GPU has already been released**, use `.\.venv\Scripts\python.exe rig.py <mesh.glb> --out <empty-dir>`. It emits `<mesh>.fbx`, `<mesh>.glb` and `rig-metrics.json`. The CLI neither starts Gradio nor sends assets to the public demo.[4] It will not overwrite a rig. If the GPU is serving Qwen, use the queue instead; the direct CLI checks capacity but does not manage the server. For a custom unattended batch, stage plain `.glb` names under `inputs` and edit the explicit `INPUTS` list and expected count in `gpu_batch.py`.

## Installation record

- Upstream v2 commit `10d2f2a05452f44c9e757745e4311090810d0d55`, recursively initialized submodules. The mesh-only v2 uses the Hunyuan3D 2.1 ShapeVAE.[2] The root MIA LICENSE is MIT; that does not relicense the backbone or datasets. Consult `util/Hunyuan3D_21/LICENSE` and the original dataset terms before distribution. Keep weights and donor assets out of Showdown Git.
- Dedicated `.venv`: Python 3.11.9 x64, torch 2.8.0+cu129 (compiled `sm_120`), torchvision 0.23.0+cu129, torch-cluster 1.6.3+pt28cu129, pytorch3d 0.7.8+pt2.8.0cu129, xformers 0.0.32.post2, NumPy 1.26.4. `logs/installed.txt` is the full freeze. All 30 direct requirements satisfy the upstream specifiers. No CUDA source build. The venv requires `bpy==4.3.0` for in-process MIA operations; import `bpy` before torch on Windows. Its published wheel filename targets cp311 but its internal WHEEL tag says cp39: `pip check`/`uv pip check` flag **only bpy**, even though this interpreter imports it and passes actual FBX/GLB round trips. Do not 'fix' this by substituting fake-bpy. Installed Blender 5.3.0 handles independent QA; no new portable Blender.
- Paths: `output/best/new/`, `output/best/v2/`, `models/tencent/Hunyuan3D-2.1/hunyuan3d-vae-v2-1/`, `data/Mixamo/bones.fbx`, `util/FBX2glTF.exe`. All 11 payloads (6,260,248,650 bytes) verified against pinned HF LFS SHA-256 or Git blob ID, plus a recorded local SHA-256. The README specifies globs, not hashes.[2] Evidence: `logs/checksums.json`, `logs/hf-verified.log`. No training or example collection is needed for this CLI. Windows FBX2glTF 0.9.7 SHA-256 `8d90fb5e0a8d186a3d9a7ff8c75eaee541c3975ce4df0d80351f20092ae0877f`.
- Rebuild pointers: clone `jasongzy/Make-It-Animatable` at the pin with submodules, `py -3.11 -m venv .venv`, install `torch==2.8.0 torchvision==0.23.0 xformers==0.0.32.post2` from `https://download.pytorch.org/whl/cu129` into it, then install `-r requirements-windows.txt` into that venv. This file is the upstream requirements list with Windows wheel URLs and compatible version bounds. Copy the local adapter files, apply `logs/windows-export.patch`, run `py -3.11 build_headless.py`, and restore `inputs/` or collect the cited source bytes again. Run `py -3.15 fetch_weights.py` using the workstation's authenticated HF installation; no credential belongs in the tree. Restore the official FBX2glTF Windows v0.9.7 release and verify its hash. `rig.py` resolves the local ShapeVAE and runs offline. The generated `mia_core.py` contains only the pinned model/data paths and inference functions, not the Gradio server.

## Skeleton and QA

Against Showdown `a651163483f3f1a0d254b89d64f837a8b0820a65`, `art/True3d/natsuko/natsuko_base.glb` has 65 skin joints. MIA learns 52; the adapter adds **13 terminal bones, not 13 inferred joints**: ten `Hand{Thumb,Index,Middle,Ring,Pinky}4` (left/right), `HeadTop_End`, `LeftToe_End`, `RightToe_End`. Each endpoint starts at the predicted parent tail, inherits the terminal axis and carries no learned skin weights. Export verifies the full names and parent map, not order or identical proportions. The fighter is used for names/parents only, never as a donor of geometry or weights. Source transforms are restored before the predicted rest pose is applied. The converter produces the GLB from the delivered embedded-texture FBX. A correspondence check handles reordered or split UV vertices; bad correspondence or invalid skin weights fails the job.

Three inputs are staged; both oni-hand GLBs are excluded. Traveler's `shared_male_source.glb` is the shared anatomy source from `...\copilot-worktrees\Traveler\akodoreign-solid-potato\_art\sources\human3d`, not a final dressed NPC. Natsuko's approved current rig is the comparison: the learner reads its **mesh only**. `setpiece_persimmon_horse_00001_.glb` is the remaining setpiece; treat it as out-of-domain stress, not evidence of a successful humanoid rig.

The bank's `fighting-idle/natsuko.json` targets an older 62-joint GLB. The exact donor bytes were recovered read-only from Showdown `f11deea40ba5054ccaaa35dea130270659bd47fe` and checked against `targetSha256` (`e76012e2b8237987b7cdb10c0efce0831ffe34f66e3a3c842d33e0481b7512df`). The diagnostic transfers the donor's world-space rotation deltas to each new bind pose, scales vertical hip displacement by leg length and strips horizontal travel. It emits all 63 channels over 199 samples; it does **not** relabel a stale target hash or create production motion records. Blender evaluates the skinned surface; a CPU triangle renderer writes six shaded frames at a common scale (no bone display widgets). Baseline: `checks/baseline/strip.png`, visually inspected, and `motion-qa.json`. All three geometries passed a separate export/skin round-trip with **synthetic weights**. Neither test is an inferred rig.

For the live batch, review `runs/<timestamp>/batch-report.json`, each `job.log`, `rig-metrics.json`, `motion-qa.json`, `animated.glb` and `strip.png`. A strip is an audition, not motion sign-off: check hand-side assignment, fingertip identity, shoulder/robe collapse, feet, rest-pose facing, materials, scale and sockets. Use the real per-fighter motion bake/QA and an in-game review for production. Scout the horse separately; do not use a horse pass/fail to accept or reject the two humanoids.

## Time and memory

Table 1 in the original CVPR paper reports about **0.5 s on an 8k-vertex test mesh**; that is not a cold v2 CLI, FBX export or strip benchmark.[6] The README's A100 80G setting is for **training**, not an inference requirement or promise.[2] No local inference time or peak RAM/VRAM is claimed. The first successful runs record elapsed seconds, Windows peak process working set and PyTorch peak allocated/reserved memory; the latter excludes other GPU processes/driver allocation. The 12 GB RTX 5070 shares memory with Basalt: the batch admits one job at a time only after at least **10,500 MiB free VRAM**, **10 GiB available physical RAM** via `GlobalMemoryStatusEx`, and no cargo/rustc/nvcc/MSVC compiler/linker. It retries a busy Basalt unload and wakes by API on exit, including errors. An OOM is still possible. Do not kill Basalt or start another heavy build to work around a failed admission check.

## GPU acceptance run (2026-12-11)

The first full batch (`runs/20261211-104238`, RTX 5070 shared with Basalt via the batch-while-asleep pattern) completed 3/3 jobs, `verified_skin_joints=65` each, peak process working set ~3.8 GB, PyTorch reserved 2.84 GB, `motion-qa.json` clean (no large-step flags). Inference elapsed: natsuko_base 18.2 s, shared_male_source 74.3 s, persimmon horse 12.4 s.

Vision review of the QA strips (`strip.png`, six sampled frames each):

- **natsuko_base — PASS.** Limbs connected, no exploded/inverted vertices or spikes, feet grounded, coherent fighting idle on all six frames; only mild armpit shading pinch (normal skinning).
- **shared_male_source — PASS.** Same criteria clean on all six frames.
- **setpiece_persimmon_horse_00001_ — FAIL.** The tail/hind region collapses into flat blade-like spikes in every frame; frame 118.8f shows a detached floating hoof and a mis-aimed hind limb; frame 158.4f bends a limb backwards toward the head with the body tilted off the ground.

Verdict: MIA v2 auto-rig is production-ready for **humanoid** meshes only. Quadruped/set-piece meshes need a different rig path (hand-painted weights, repair of the MIA output under `mixamo-motion-qa`, or a bespoke rig) before they can ship as scenery — do not feed their `animated.glb` straight into a stage.

## Sources

[2] https://github.com/jasongzy/Make-It-Animatable/tree/v2
[4] https://huggingface.co/spaces/jasongzy/Make-It-Animatable-v2
[6] https://openaccess.thecvf.com/content/CVPR2025/papers/Guo_Make-It-Animatable_An_Efficient_Framework_for_Authoring_Animation-Ready_3D_Characters_CVPR_2025_paper.pdf
