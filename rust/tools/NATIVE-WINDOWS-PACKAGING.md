# Native Windows x64 offline candidate

This packages the `rust/crates/app` native build. It does not use the legacy `desktop/` launcher or `tools/build_windows.py`. It creates local review files only; do not distribute the U8 candidate before the remaining app/release gates are checked.

## Build and verify

From the repository root on Windows, use Git, Python 3.11+, and Rust with the `x86_64-pc-windows-msvc` target and a working MSVC linker. Populate the Cargo cache for the pinned lockfile if needed (`cargo fetch --locked --target x86_64-pc-windows-msvc` from a source export of that commit). The build itself runs Cargo with `--offline --locked` and needs no network. Example in Git Bash:

```bash
commit=a2acbc1e2a917e375ec064a339f71f79d5491960
scratch=C:/Users/akodo/AppData/Local/hermes/cache/scratch/showdown-native-a2acbc1
zip="$scratch/Rokugan-Showdown.a2acbc1-Native-Windows-x64-Offline.zip"
python -B rust/tools/package_native_windows.py "$zip" --commit "$commit" --scratch "$scratch"
python -B rust/tools/package_native_windows.py "$zip" --commit "$commit" --verify
python -B -m unittest discover -s rust/tools -p test_package_native_windows.py -v
python -B rust/tools/smoke_native_windows.py "$zip" --commit "$commit" --evidence "$scratch/smoke" --window
```

The packager refuses to overwrite the ZIP or its `.zip.sha256` sidecar. It has no prebuilt EXE input: it exports the named commit with `git archive` into temporary scratch, builds `rokugan-app.exe` from that export, validates both PE32+ x64 executables, and automatically checks member hashes and the sidecar. Use the default fresh target directory or pass `--target-cache` pointing only to a trusted external build cache. `manifest.json` records the exact app/asset commit, Cargo lock SHA-256, build method/toolchain/target, credited motion tree, tool-source hashes, and each other ZIP member's SHA-256 and size. This records provenance, not a signature or a guarantee of bit-for-bit rebuilds: the pinned app embeds its Cargo manifest directory. The native launcher is built separately from the local `rust/tools/native_windows_launcher.rs`, not claimed as part of the pinned app commit.

Extract all files and run **Rokugan Showdown.exe**. The pinned internal `rokugan-app.exe` otherwise falls back to a compile-time source path. The launcher resolves its own directory, supplies `ROKUGAN_ROOT` only to the child, preserves the caller's working directory and CLI args, and propagates the child exit code. The game finds audio next to the app, with the launcher checking for the bundled audio sentinel first. Playing requires a compatible Windows graphics driver, but no Git checkout, Rust, Python, browser, WebView2, local server, or separately installed VC redistributable (both EXEs link the MSVC CRT statically). Settings and story progress still use `%LOCALAPPDATA%\RokuganShowdown`; the ZIP is relocatable, not a portable-save build.

Smoke verification opens the supported launcher from a fresh extraction (path with spaces), starting in a separate empty directory with inherited `ROKUGAN_*` and motion overrides removed and saves isolated. It requires an AI match to finish with hits and a real 800×450 PNG. It reruns identical short bouts with a packaged fighter GLB, arena GLB, or motion manifest temporarily removed, requiring both the expected load warning and a different rendered image for each. It also checks the audio-root guard and launcher's exit-code forwarding. `--window` adds a timed native-window boot with actual rendered frames; this does not prove interactive story or audio behavior. Logs and PNGs are in the evidence directory (which must not yet exist).

### Optional native wardrobe payload

`--outfits off` (also the behavior when the flag is omitted) ships the wardrobe catalog but no outfit GLBs. In app builds with wardrobe equipping, unavailable outfit meshes resolve to Stock; do not advertise wearable outfits in an `off` package. `--outfits default` ships the first listed outfit for each fighter in the pinned version 1 catalog (not an automatic equip), and `--outfits all` ships every registered outfit GLB. All modes ship the full catalog unchanged, so unbundled looks in a partial package can still be listed and fall back to Stock. The meshes only affect app commits that support equipping them. Stock companion attachments — hair portraits, signature bands, Natsuko's shoulder guard and the Stock prop kits above — are exact required paths shipped in every mode; ordinary fights mount them without any wardrobe selection.

Append `--outfits default` or `--outfits all` to the build command above to opt in. Unregistered assets are not included. Verification reads the mode recorded in the ZIP manifest (`source.outfits` for opt-in builds), so the `--verify` command is unchanged.

## Pinned runtime asset inventory

| Runtime consumer | Files shipped |
| --- | --- |
| Native fighter rendering / roster UI | `art/True3d/<id>/<id>_base.glb`, `art/True3d/roster-receipt.json` |
| Native held weapons | Exact `art/True3d/<fighter>/weapons/<fighter>_<weapon>.glb` paths for Natsuko (yari); Rensei, Yasurugi, Shizue, Sayo and Shogen (katana); Mitsue (tanto); Chihaya (kodachi); Katsuo (nodachi); Gendo and Haruki (bo); Sachiko (tetsubo); and Tamotsu's normalized idle scimitar. All are required by the runtime audit in every outfit mode |
| Native hip saya | Exact `art/True3d/<fighter>/weapons/<fighter>_saya.glb` paths for the five katana fighters, Mitsue and Chihaya. All seven are required; Natsuko, Katsuo and the bo/tetsubo/yumi kits have no separate saya |
| Native stock prop kits | Exact paths for Gendo's left-palm jitte, Tamotsu's Spine2 quiver plus horsearcher yumi and nocked/flight arrow (drawn from live sim projectiles), and Mitsue's shuriken flight visual. Required in every outfit mode; a missing optional prop degrades to no draw at runtime, so the package must ship them |
| Native fighter appearance attachments | `art/True3d/hair/<id>/portrait.glb` Stock portrait hair for the 14 roster fighters with an authored portrait (all but Yosai; Mitsue included), plus `hair/shizue/signature-band.glb`, `hair/sachiko/signature-band.glb` and Natsuko's right-arm `natsuko/wardrobe/Armor_Shoulder_R.glb` guard. Required in every outfit mode. Previous-iteration hair (e.g. Mitsue's courier alternate), a Yosai portrait, fit/headfit metadata and Rensei's unmounted tanto stay excluded |
| Native story boss only | `art/True3d/bosses/iuchiban/true-form.glb` (no authoring source or references) |
| Native wardrobe | `art/True3d/wardrobe/catalog.json` in all modes; registered outfit GLBs only with `--outfits default` or `--outfits all` |
| Arena renderer and stage/story UI | `assets/arenas/<id>.glb`, `assets/stages/stages.json`, and each stage's four painted runtime inputs: `<id>_middle.webp` + `<id>_far.webp` for the layered default, `<id>.webp` + `<id>_depth.png` for calibrated depth fallback. The audit requires all four. Source paintings and stage-effect experiments do not ship |
| Story portraits | `assets/busts/<fighter>/<mood>.png` |
| Audio | `assets/sfx/sfx.json` and Ogg takes, `assets/music/*.ogg`, `assets/voice/{en,ja}/<fighter>/{voice.json,*.ogg}` |
| Animation | `js/anim/local-motions-pack/manifest.json` and exact reviewed game-format clip JSON tree |
| Notices | Pinned `CREDITS.md`, `LICENSE-Traveler.txt`, `tools/foley/SOURCES.md`, embedded font's OFL notice |

Shaders, story data and the UI font needed by the executable are compiled in. The allowlist intentionally excludes the web game and launcher stack, extra weapons and unregistered wardrobe meshes, artwork references, stage parallax layers and legacy WGSL not loaded at runtime, raw FBX, untracked/private art, and WebView2. `CREDITS.md` is preserved unchanged, including its historical WebView2 paragraph, which does not describe this native candidate.

### Motion provenance and limits

The pinned commit's motion directory is Git tree `c45c445d688e5fb0c7c71f9420978f8118e705d0`, **identical** to `v0.91.2` (`d4edea08888bc81f9860ade2a6d206be7573fa1d`). That tag's `desktop/README.md` describes the 68 bundled clip sets, and its `tools/build_windows.py` includes `js` in the packaged paths. Pinned `CREDITS.md` explicitly identifies 66 Mixamo sets and two Kevin Iglesias Talk01 sets as retargeted game-format data authorized for this game, with no raw redistribution. The packager accepts only that exact tree, checks the 68 sets and 1,005 records, and verifies the packaged model bytes against their current roster receipt. The clips still name the pre-upgrade models. Following the native `TargetCheck` current/previous policy, the packager accepts a previous hash only when it also matches the v0.91.2 receipt for that fighter. No clips or hashes are rewritten. Manifest `previewActors` describes previews, not the entire set of baked files. This is repository licensing/packaging evidence, not a new license determination or inspection of the remote legacy ZIP. Earlier references to a private pack do not clear any other pack, raw source or later clip. A changed tree requires a separate review before expanding the gate.
