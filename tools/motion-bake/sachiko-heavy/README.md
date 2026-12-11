# Sachiko Heavy authoring replay

This bake-only tool reproduces the archived custom fit for exactly one row:
`js/anim/local-motions-pack/great-sword--great-sword-slash/sachiko.json`.
Start with **fresh compact `retarget-vector.py` output** from the exact pinned
extraction and one of the two pinned Sachiko bodies. Do not start with the
tracked or staged authored clip. This is not a runtime hook or an installer.

```sh
node --disallow-code-generation-from-strings tools/motion-bake/sachiko-heavy/author.mjs \
  /path/to/fresh-vector.json /path/to/new-scratch-authored.json
```

The operation is lower/middle back rekey → axial waist rekey (.8, zero lean) →
shoulder/neck compensation (full weight) → neck/head eyeline. It preserves the
writer’s label spelling (bare legacy, `mixamorig:` stock), clock, non-authored
tracks and all other record bytes. Only Spine, Spine1, Spine2, Neck, Head, and
both Shoulder rotation value arrays can change. The CLI checks the complete
result hash before writing, refuses writes in its checkout or over an existing
file, and reads the staged result back. There are no recipe environment knobs,
external author scripts, dynamic code generation, or dependencies beyond Node,
the vendored Three.js r160 module, and the included sample table.

## Provenance and hashes

- Frozen bank: `dda7eb5da08bdfa917d9194c61eed3e5f434c6ee`; tracked Sachiko Heavy
  Git blob `9aa9a27c3166f04512749be41785bfb1758af19b`. Legacy body revision
  `d4edea08888bc81f9860ade2a6d206be7573fa1d`. Both body objects are at
  `art/True3d/sachiko/sachiko_base.glb`. The old body yields 63 tracks and the
  stock body yields 66; the sampled clock has 77 keys.
- Input source: `great-sword-slash.fbx`, SHA-256
  `2c41f708d232488f77cd0c72cc43066c3d3974bebf621ce3380fca944f1450c9`,
  `Armature|mixamo.com|Layer0`, 30 fps, source frames 0–38. The cached
  extraction SHA-256 is `95b670bd05b4a59d726061de8da8b0cada55dd88ad8b60da724da146e231c934`;
  bank6 records evaluated motion SHA-256 `6b1bd68f24cb0d12b0e4764f25c7e0ef76b97b3050ee1225ab2e7cbebf413d43`.
  Neither original source nor extraction is bundled. Vector is the proven
  replay candidate, not a claim about the historical executable.
- Reconstruction sources (original raw SHA-256):

  | Artifact | SHA-256 |
  | --- | --- |
  | `tools/rekey_sachiko_heavy.mjs` (first pass, calculation only) | `50dda31515208fb30f7e7a3f20506f6d3d675823ca3f2355021fc51dc985f73a` |
  | `Showdown-sachiko-waist-frame191/aligned.mjs` | `76d6094873eefe8ca92f5933ae283d40324b3fc011564c0399bfc4abb40226d9` |
  | `Showdown-sachiko-waist-frame191/comp.json` | `98d57637b90b553f94e31589740986c8c475b8162d4bdd5c240e1f712ec28072` |
  | `Showdown-sachiko-heavy-eyeline/gaze.mjs` | `374d836a14e8c2bfa7278145039876168a254cb29a0b70a2cdb356408264887d` |
  | `Showdown-sachiko-heavy-eyeline/old.json` | `72c93066f0841a2980c9c92d224acfcac3b5a9bb08b3e533b5c64cf3ca50d469` |
  | Scratch bank6 `authored.mjs` (historical orchestration) | `55d39a8122fd04badd32b3fb3423bd6e65d2c9e8861c1631f5702a366e06e0e6` |

  `recipe.json` retains all 37 compensation rows in order. For eyeline it
  retains only `mf`, `forward`, `localUp`, `aim`, `targetPitch`, `pitch`,
  `neckParent`, and `headParent` from the 44 ordered Heavy rows (frames 5–48
  inclusive) of `old.json` case 0. No other capture data is included. SHA-256
  of `JSON.stringify(JSON.parse(recipe.json))` is
  `2fc8438f308daa91d184445bcc3061673c6f00027609ddf801c677798bdd75e6`.
- Exact outputs from the historical bank6 receipt:

  | Target | Body SHA-256 | Authored record SHA-256 |
  | --- | --- | --- |
  | Legacy | `7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4` | `93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d` |
  | Stock | `1ab1efbde89d54eeaf14cdf26633ff7f3ac4e638b6b3ad6197d33a7ae3288704` | `8480d113b77419b0dbcee8f442b5c6bf87ba618ae1ab0d1fba8bc6712e7715a9` |

## Lightweight tests

```sh
node --disallow-code-generation-from-strings --test tools/motion-bake/sachiko-heavy/author.test.mjs
```

The base suite uses the tracked legacy clip as a read-only witness, or accepts
its frozen Git bytes through `SACHIKO_HEAVY_LEGACY_WITNESS`. Optional audit
inputs (paths, not runtime dependencies) are `SACHIKO_HEAVY_STOCK_WITNESS` for
the staged stock clip, and `SACHIKO_HEAVY_COMP_WITNESS` /
`SACHIKO_HEAVY_GAZE_WITNESS` for the original sample captures. The exact probe
hashes were obtained by running the pinned original calculation offline on the
already-authored witnesses. Reapplying to those witnesses is just a differential
test; the production command rejects already-authored input. Fresh replay
tests require raw writer output via `SACHIKO_HEAVY_LEGACY_RAW` and
`SACHIKO_HEAVY_STOCK_RAW` (below). A passing lightweight suite does not prove
new bake, game playback, or visual fit.

## Deferred two-target bake (lead only, when admitted)

From Bash/Git Bash, set `repo` to the checkout or isolated worktree **with this
patch**, `source` to the pinned private *extraction JSON*, and `stage` to a
nonexistent directory with an existing parent **outside the checkout**. Use
absolute paths (native forward-slash paths on Windows) and the authorized
Python environment (historical: Python 3.12.10, NumPy 2.5.4, SciPy 1.18.1;
Node 26.13.0 was used for parity). Use the existing shared queue before running
any writer and hold it for both invocations. This only stages one record on
each target; it does not install, extract, or refresh the bank.

```bash
set -euo pipefail
bank=dda7eb5da08bdfa917d9194c61eed3e5f434c6ee
legacy=d4edea08888bc81f9860ade2a6d206be7573fa1d
body=art/True3d/sachiko/sachiko_base.glb
record=js/anim/local-motions-pack/great-sword--great-sword-slash/sachiko.json
tool="$repo/tools/motion-bake/sachiko-heavy"
git_at() { git --no-optional-locks -C "$repo" "$@"; }
check() { printf '%s  %s\n' "$1" "$2" | sha256sum -c -; }

python -c 'from pathlib import Path; import sys; repo, out = map(lambda p: Path(p).resolve(), sys.argv[1:]); sys.exit("stage must be outside the checkout") if out.is_relative_to(repo) else None' "$repo" "$stage"
check 95b670bd05b4a59d726061de8da8b0cada55dd88ad8b60da724da146e231c934 "$source"
git_at diff --quiet --no-ext-diff --no-textconv "$bank" -- vendor/three.module.js
mkdir -- "$stage"
for file in retarget-vector.py mixamo_names.py; do
  git_at show "$bank:tools/motion-bake/$file" > "$stage/$file"
done
# Pin the Git/LF writer bytes. bank6's writer SHA a926956a… is its CRLF checkout form.
check bcc9c083f806553820e9ec5a9ab0768b56383b1cb8050c10721502084f2289fc "$stage/retarget-vector.py"
check 0e7b59ea0d86bd5887b5d59112f228585eecd69b19f16290170aa6e36eef30d4 "$stage/mixamo_names.py"
cp -- "$source" "$stage/extraction.json"
check 95b670bd05b4a59d726061de8da8b0cada55dd88ad8b60da724da146e231c934 "$stage/extraction.json"
git_at show "$legacy:$body" > "$stage/legacy.glb"
git_at show "$bank:$body" > "$stage/stock.glb"
git_at show "$bank:$record" > "$stage/legacy-witness.json"
check 7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4 "$stage/legacy.glb"
check 1ab1efbde89d54eeaf14cdf26633ff7f3ac4e638b6b3ad6197d33a7ae3288704 "$stage/stock.glb"
check 93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d "$stage/legacy-witness.json"

export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1 NUMEXPR_NUM_THREADS=1 BLIS_NUM_THREADS=1
export TMPDIR="$stage" TMP="$stage" TEMP="$stage"
for target in legacy stock; do
  python -E -s -B -X utf8 "$stage/retarget-vector.py" "$stage/extraction.json" \
    "$stage/$target.glb" "$stage/$target.raw.json" --name 'Great Sword Slash'
  node --disallow-code-generation-from-strings "$tool/author.mjs" \
    "$stage/$target.raw.json" "$stage/$target.authored.json"
done
cmp "$stage/legacy.authored.json" "$stage/legacy-witness.json"
check 8480d113b77419b0dbcee8f442b5c6bf87ba618ae1ab0d1fba8bc6712e7715a9 "$stage/stock.authored.json"
SACHIKO_HEAVY_LEGACY_WITNESS="$stage/legacy-witness.json" \
SACHIKO_HEAVY_LEGACY_RAW="$stage/legacy.raw.json" SACHIKO_HEAVY_STOCK_RAW="$stage/stock.raw.json" \
  node --disallow-code-generation-from-strings --test "$tool/author.test.mjs"
```

Use `stock.authored.json` only as a staged candidate. In a future bank runner,
route the exact Sachiko Slash row (vector only) through `author.mjs` on each
fresh writer result, then consume its separate output for the existing
whole-record legacy equality and stock validation gates. No other row needs
this postpass. A digest mismatch stops the run: do not repin or promote it as
an equivalent fit.
