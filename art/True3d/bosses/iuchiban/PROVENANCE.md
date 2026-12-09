# Iuchiban — native true-form provenance

Original Showdown art authored for the story-only final phase. The design sources are the repo's own descriptions in `rust/docs/story-mode/02-iuchiban.md` (patron robes, blank lacquer face, red fissure, and mist) and `03-lore-reference.md` (the brow ruby). The repo also contains Tomb stage art, not a true-form character model or reference portrait. No existing fighter mesh, weights, texture, imported skeleton, character image, raw mocap, external model, or private source was used to create this GLB.

`author_true_form.py` builds the fitted humanoid from Showdown's named-joint contract and original pivot coordinates, then constructs and hand-weights the robe layers, hands, collar, lacquer shell, and brasswork. It paints the shared embedded base-color atlas procedurally, including the fissure; the game adds the animated mist separately. Application playback uses its already-installed roster motion samples, adapted by name and bind axes, or original procedural gestures when the normal clip does not exist. No clips are stored in this asset.

- Runtime asset: `true-form.glb`, 558,324 bytes, SHA-256 `972fc3e94a87de21a6392ff31d6a65936752d0f3ce1967627a58506358b34b26`.
- Authored height: 2.153 m, Y-up/+Z-facing, soles at Y=0; one `Body_Base` skin primitive, 7,508 triangles, 65 canonical joints, and an embedded 1024×768 base-color PNG.
- Produced with Blender 5.3.0 (`02f0899d78e3`) in background mode. From the repo root with `SHOWDOWN_ART_SCRATCH` set to an external scratch directory:

  ```sh
  blender -b -t 2 --python-exit-code 1 --python art/True3d/bosses/iuchiban/author_true_form.py -- art/True3d/bosses/iuchiban/true-form.glb
  ```

The native packager allowlists only the GLB from this directory. It does not include the source script, any intermediate atlas, or reference/QA renders. The GLB is not a roster body and is not published through roster or wardrobe data.
