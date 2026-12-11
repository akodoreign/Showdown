# Animation toolchain: build it once, now

From Claude Code, 2026-12-11. The user: "we're at the animation part, why redo and redo and redo" — so wire in every
useful tool now, not later. Delegates have full command access on this machine. Three lanes (two can run in parallel;
lane C needs lane B's catalogue for picking clips).

Machine rules (they matter): 32 GB RAM, one 12 GB GPU shared with Basalt (local Qwen, ~11 GB VRAM, ~15 GB RAM).
- CPU and network work (installs, downloads, extraction) can run any time, but **no two heavy builds at once**
  (check that no cargo/rustc/nvcc build is running and >= 10 GB RAM is free).
- GPU work (MIA inference, Blender rendering on GPU, ComfyUI) needs Basalt unloaded: use the same pattern as
  `C:\AI\wan-batch\batch_while_asleep.py` (queue the GPU jobs, end the turn, let the script unload Qwen, run, wake
  Qwen, report). Basalt now auto-restarts if killed; don't kill it, unload it via `POST /v1/unload`.
- Big files go under `C:\AI\...`, not the repo; commit only small outputs (catalogue CSV, chosen baked clips, docs).

## Lane A (astra): Make-It-Animatable v2, local auto-rigging

[jasongzy/Make-It-Animatable](https://github.com/jasongzy/Make-It-Animatable), MIT, CVPR 2025 Highlight. The **v2
branch** uses the Hunyuan3D 2.1 ShapeVAE backbone (our meshes come from Hunyuan3D) and outputs an animation-ready
character on the mixamorig skeleton (bones, skinning weights, pose), mesh input only. Demo:
https://huggingface.co/spaces/jasongzy/Make-It-Animatable-v2.

1. Install to `C:\AI\make-it-animatable` (v2 branch): its own Python 3.11 venv, `requirements.txt` (CUDA torch for
   sm_120), the pretrained weights from Hugging Face per the README, FBX2glTF for **Windows** (the README fetches the
   Linux binary; use the Windows release from facebookincubator/FBX2glTF), Blender if the app's Blender integration
   needs it (install a portable Blender under `C:\AI\blender` if none is present).
2. A CLI wrapper `C:\AI\make-it-animatable\rig.py <mesh.glb> --out <dir>` that runs inference headless (no Gradio)
   and writes a rigged GLB + FBX with `mixamorig:` bone names matching our fighters' 65-bone rigs.
3. Test on our meshes: `Showdown/art/setpieces/meshes/` (the oni hand isn't humanoid, so skip it), a Hunyuan3D
   human from the Traveler pipeline (`_art/sources/human3d/`), and one existing fighter GLB for comparison. Apply a
   bank clip to each result and render a 6-frame strip to check the rig moves sensibly.
4. Document in `rust/docs/tools/make-it-animatable.md`: install, the command, VRAM/RAM use, time per mesh, quality
   notes. Use: NPCs for story scenes (Commander, Norie, the old woman, officials, the masked attendant / Jama Suru),
   future fighters, and any Hunyuan3D humanoid from the Traveler work.

## Lane B (sol): the Mixamo dataset as a searchable motion catalogue

Source: Hugging Face `jasongzy/Mixamo` (the user is logged in; access granted; index already in
`C:\AI\mixamo-hf\index\`). 2,453 clips with **no names** (content-hash file names + frame counts only).

1. Fetch all clips with `C:\AI\mixamo-hf\fetch.py get ...` (a few GB) plus `bones.fbx`, `try_import_blender.py`,
   `character_old_fbx.txt`, and `character_refined/` (95 animatable Mixamo characters).
2. Use the dataset's own Blender tools (`apply_animation_blender.py`, `utils.py`: `load_mixamo_anim`, `set_action`,
   `get_rest_bones`) headless to apply each clip to `bones.fbx` and extract per-frame mixamorig transforms.
3. Features per clip: hips height curve, foot heights and speeds, wrist extension and speed, root yaw change, root
   travel, loopability, symmetry, length. Auto-tag: idle, walk fwd/back, run, crouch, jump, land, get-up, fall, punch,
   kick, sweep, sword, two-handed thrust (spear/staff), block, hit reaction, taunt/victory, dance, other.
4. Outputs: `C:\AI\mixamo-hf\catalog.csv` (hash, frames, tags, feature values) and per-tag contact sheets of small
   preview strips (`C:\AI\mixamo-hf\catalog\<tag>.png`), commit a copy of the CSV to `rust/docs/parity/motion/`.

## Lane C (sol, after B): fill the bank's gaps and the NPC stand-ins

1. For each gap (get up, crouch idle/block/attacks, jump up/air/land, back walk, backstep, 180 turn, low block, spear
   and staff strikes, victory per fighter, stagger): top-3 candidates from the catalogue, vision-review the strips,
   pick one, bake per fighter with `tools/motion-bake` (strip horizontal hips travel: these are regular, not In Place,
   clips), run `mixamo-motion-qa`, and wire it into the matching state per `fighting-anim-from-mixamo`.
2. Story NPCs: pick stand-ins from `character_refined/` (or auto-rig Hunyuan3D NPCs with lane A once it works),
   bake the talk clips (`downloads--humanf/humanm-talk01-*`) onto them, and use them in the scene player.
3. Spotlight each visible result (`rust/tour-spotlight.json`) so the live demo shows it.

Skills to load: `fighting-anim-from-mixamo`, `mixamo-motion-qa`, and the repo skills `blender-animation`,
`blender-character-rigging`, `threejs-animation`.
