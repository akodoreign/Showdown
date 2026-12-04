# Native wardrobe acceptance (no browser, Blender, or GPU)

From the checkout root, use the same recent Node installation as `wardrobe-preview.mjs` (`node:module.registerHooks` is required). Shell examples below use Git Bash. `WARDROBE_TEST_INDEX` may point to another absolute path to the **actual** `Traveler-outfits-for-Showdown/Wardrobe-index.json` with the accompanying fighter source directories. By default it resolves the supplied Codex companion output under the home directory. Set `$QA` to an existing evidence directory **outside** the checkout. `$BUILD` below is the companion `Showdown-wardrobe-fit/roster-live-build` directory.

```bash
# Original Gendo mirror tests, and the independent real select-control suite:
node --test --test-concurrency=1 tools/playtest/wardrobe-preview.mjs tools/playtest/wardrobe-select.mjs

# Light scope: four rows x two sides. No skip inside the chosen fighter.
WARDROBE_TEST_FIGHTER=gendo node tools/playtest/wardrobe-roster-live.mjs

# Before publication: use the actual ready candidate bytes. GLBs must be at their checkout paths.
# No WARDROBE_TEST_FIGHTER means exactly 60 designs / 120 independent dressed sides.
WARDROBE_TEST_CATALOG="$BUILD/candidate-catalog.json" \
  WARDROBE_TEST_RECEIPT="$QA/full-cpu.json" WARDROBE_TEST_SHEETS="$QA/sheets" \
  node tools/playtest/wardrobe-roster-live.mjs

# After publication: against installed catalog and real server. No catalog override on HTTP.
node tools/playtest/wardrobe-roster-live.mjs
WARDROBE_CPU_RECEIPT="$QA/full-cpu.json" WARDROBE_ATTRACT_RECEIPT="$QA/full-http.json" \
  node tools/playtest/wardrobe-roster-attract.mjs
# Smoke the running service while only Gendo is published:
WARDROBE_TEST_FIGHTER=gendo node tools/playtest/wardrobe-roster-attract.mjs
```

### What passes

- The independently supplied index must declare 15 unique fighters with four unique outfit IDs each, 60 total. Full mode rejects missing, extra, duplicated or foreign rows, incorrect package URLs, malformed hashes and inconsistent slot/count declarations. Scoped mode requires **all four** rows of the selected fighter. Both the index and exact catalog bytes are pinned. For the newly authored packages, each mesh's declared source PNG must exist under that canonical fighter/design and its SHA-256 must match. The original four Gendo packages instead cite upstream GLBs, not per-mesh canonical sprites; do not interpret them as independently PNG-provenanced.
- One fresh process per fighter, sequentially; first cold stock `loadWardrobe → loadFighters → Match` must issue zero requests under `art/True3d/wardrobe/` (including failed attempts). A stock native armor accessory such as Natsuko's shoulder is **not** a costume request. Then the real lazy catalog, `outfitsFor`, `selectOutfit`, checkout `GLTFLoader`, `loadFighters` and `Match` (which calls `createFighterVisual`) are used. The only optional substitute input is the *exact catalog response path*, for candidate mode; no asset or runtime redirects. Actual body bytes must match the native roster receipt, and the only preview GLB fetched in each dressed bout must match the selected catalog row/path/hash.
- Run each row once on P1 with stock P2 and once on P2 with stock P1, same fighter in both slots. Each actor has one skinned `Body_Base`, the 62 distinct native bones, and separate actor skeleton/bone objects. No wardrobe on stock; exactly one sibling wardrobe on the selected actor; no donor body; donor scene stays unmounted. All donor primitives mount exactly once; slot names/counts match; real skinned geometry is independently cloned/scaled, uses the actor's body skeleton, and retains the original visible, nonzero-opacity, color-writing material (and UV/texture object where mapped).
- Each side gets a real command-reader crouch, heavy and kick, through normal intro/idle and recovery. The same first intro performance is selected for stock and dressed. Six matched snapshots compare both actors' gameplay state, move/frame, HP, position, native bone world matrices and recognized equipment mounts/visibility/world matrices to stock. On each pose, up to three vertices per primitive must match an independent donor-weight → native-joint world-space computation within `2e-5`; crouch and strike must actually displace worn vertices. Missing both-facing cases, mixed module/input hashes or insufficient RAM fail rather than skip.
- A front-oblique 168×176 CPU depth buffer per dressed side in idle/crouch/heavy/kick must contain frontmost triangles for both the major upper and lower garment, with body and equipment participating in occlusion. Pixel counts are saved per pose. Optional `WARDROBE_TEST_SHEETS` writes a self-contained HTML contact sheet per design for both slots/four poses, using diagnostic surface colors, not the authored texture. This is depth-tested triangle coverage with material sidedness and mirrored winding, not a WebGL/texture-alpha/color, anti-clipping, aesthetic, movement-trajectory or promotion approval.
- The HTTP script reads only the existing loopback server (`WARDROBE_ATTRACT_ORIGIN`, default `http://127.0.0.1:8790`). It checks a single ready revision's catalog, every scoped GLB and native body, key game/selection code against checkout, plus **all served production pins** if a CPU receipt is provided. It reads actual `/api/next` tickets for showcase seed 0, validates both `p1/p2` and `p1Outfit/p2Outfit` query parameters and display names, and records a witness ticket for **every scoped row on both sides**. A pending start is retried for up to 45 seconds; revision rollover, bad bytes, a missing selection, or exceeding 420 tickets fails. Rerun on a settled checkout; no cross-revision stitching. This verifies generated bout selections and served bytes, not a displayed/played bout.

Receipts are written only after the whole requested scope passes; use a fresh output filename or check the run's exit code before using an existing receipt. No production path is written. Both tools reserve headroom above the 8 GiB floor. The runtime fixture stubs browser bitmap decode, shadow canvas, HUD/audio/FX only; no browser UI, GPU, Blender or hardware control is exercised.
