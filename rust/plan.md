# Rust migration plan: Showdown (TypeScript/JavaScript)

2 packages, 183 source files (58539 lines), 2 test files, 0 UI files, grouped into 104 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 47 | 4 | 53 | 0 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `js/fit/` | 124 | 88 | 91 | 0 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2); Number semantics (3) |
| 2 | `tools/playtest/grasp-native-sheet.mjs` | 49 | 77 | 92 | 0 | napi-rs | Exceptions (2) |
| 3 | `tools/playtest/wardrobe-roster-surface.mjs` | 37 | 74 | 89 | 0 | napi-rs | Regex features the `regex` crate lacks (2) |
| 4 | `tools/playtest/title-arm-replay.mjs` | 48 | 74 | 85 | 0 | napi-rs | Async and promises (6); Exceptions (1); Number semantics (1) |
| 5 | `tools/playtest/wardrobe-flank-surface.mjs` | 61 | 72 | 80 | 0 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 6 | `tools/playtest/wardrobe-roster-spec.mjs` | 31 | 69 | 81 | 0 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (6); JSON round-trips (2) |
| 7 | `vendor/jsm/utils/` | 876 | 52 | 55 | 0 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (14); Dynamic typing (3) |

### `js/fit/`

124 lines in 1 files, wave 0, priority 88, readiness 91, bridge **napi-rs**.

- Leaf: imports no other unit.
- String offsets and slicing x1: `js/fit/mesh-graph.js:35`
- Insertion-ordered maps and object keys x2: `js/fit/mesh-graph.js:6`, `js/fit/mesh-graph.js:75`
- Number semantics x3: `js/fit/mesh-graph.js:9`, `js/fit/mesh-graph.js:9`, `js/fit/mesh-graph.js:9`

### `tools/playtest/grasp-native-sheet.mjs`

49 lines in 1 files, wave 0, priority 77, readiness 92, bridge **napi-rs**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Exceptions x2: `tools/playtest/grasp-native-sheet.mjs:40`, `tools/playtest/grasp-native-sheet.mjs:43`

### `tools/playtest/wardrobe-roster-surface.mjs`

37 lines in 1 files, wave 0, priority 74, readiness 89, bridge **napi-rs**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Regex features the `regex` crate lacks x2: `tools/playtest/wardrobe-roster-surface.mjs:4`, `tools/playtest/wardrobe-roster-surface.mjs:5`

### `tools/playtest/title-arm-replay.mjs`

48 lines in 1 files, wave 3, priority 74, readiness 85, bridge **napi-rs**.

- 1 npm dependencies not in the crate table: check them by hand.
- No tests found: write characterization tests against the original code first.
- Async and promises x6: `tools/playtest/title-arm-replay.mjs:8`, `tools/playtest/title-arm-replay.mjs:18`, `tools/playtest/title-arm-replay.mjs:19`
- Exceptions x1: `tools/playtest/title-arm-replay.mjs:12`
- Number semantics x1: `tools/playtest/title-arm-replay.mjs:10`
- JSON round-trips x1: `tools/playtest/title-arm-replay.mjs:10`

### `tools/playtest/wardrobe-flank-surface.mjs`

61 lines in 1 files, wave 0, priority 72, readiness 80, bridge **napi-rs**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Regex features the `regex` crate lacks x4: `tools/playtest/wardrobe-flank-surface.mjs:5`, `tools/playtest/wardrobe-flank-surface.mjs:6`, `tools/playtest/wardrobe-flank-surface.mjs:42`
- String offsets and slicing x1: `tools/playtest/wardrobe-flank-surface.mjs:53`
- Insertion-ordered maps and object keys x1: `tools/playtest/wardrobe-flank-surface.mjs:25`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. Showdown (`.`, node, 2 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `art/True3d/decal-v2/weapons/` | ready | 2 | 100 | napi-rs | - |
| 0 | `js/fit/` | ready | 124 | 91 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 0 | `vendor/jsm/utils/` | ready | 876 | 55 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (14) |
| 0 | `vendor/` | caution | 31316 | 0 | napi-rs | String offsets and slicing (72); Regex features the `regex` crate lacks (4) |
| 1 | `tools/` | ready | 46 | 89 | napi-rs | String offsets and slicing (6); JSON round-trips (5) |
| 1 | `vendor/jsm/loaders/` | caution | 2809 | 0 | napi-rs | String offsets and slicing (21); Regex features the `regex` crate lacks (1) |
| 2 | `js/` | caution | 7933 | 0 | napi-rs | String offsets and slicing (50); Regex features the `regex` crate lacks (2) |
| 2 | `js/anim/` | caution | 5905 | 0 | napi-rs | String offsets and slicing (27); Regex features the `regex` crate lacks (1) |

### 2. rokugan-showdown-playtest (`tools/playtest`, node, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/playtest/decal-v2-character.mjs` | ready | 35 | 94 | napi-rs | Insertion-ordered maps and object keys (3); JSON round-trips (2) |
| 0 | `tools/playtest/grasp-native-sheet.mjs` | ready | 49 | 92 | napi-rs | Exceptions (2) |
| 0 | `tools/playtest/wardrobe-roster-surface.mjs` | ready | 37 | 89 | napi-rs | Regex features the `regex` crate lacks (2) |
| 0 | `tools/playtest/atlas-tour.js` | ready | 42 | 85 | napi-rs | Async and promises (15); Exceptions (1) |
| 0 | `tools/playtest/desktop.js` | ready | 89 | 85 | napi-rs | String offsets and slicing (1); Async and promises (32) |
| 0 | `tools/playtest/atlas-grounding.js` | ready | 91 | 83 | napi-rs | Async and promises (7); Exceptions (7) |
| 0 | `tools/playtest/shot.js` | ready | 22 | 83 | napi-rs | String offsets and slicing (1); Async and promises (11) |
| 0 | `tools/playtest/fighter-noon.cjs` | ready | 46 | 82 | napi-rs | Async and promises (13); Exceptions (1) |
| 0 | `tools/playtest/soak.js` | ready | 36 | 80 | napi-rs | String offsets and slicing (1); Async and promises (9) |
| 0 | `tools/playtest/wardrobe-flank-surface.mjs` | ready | 61 | 80 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (1) |
| 0 | `tools/playtest/decal-v2-accessories.mjs` | blocked | 74 | 76 | napi-rs | Dynamic code (eval, new Function, computed import) (4); Async and promises (7) |
| 0 | `tools/playtest/atlas-fighters.js` | ready | 153 | 70 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `tools/playtest/combat-bodies.js` | ready | 134 | 62 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 0 | `tools/playtest/wardrobe.js` | blocked | 282 | 60 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 1 | `tools/playtest/wardrobe-flank-test.mjs` | ready | 20 | 93 | napi-rs | Async and promises (5); Exceptions (2) |
| 1 | `tools/playtest/wardrobe-roster-spec.mjs` | ready | 31 | 81 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (6) |
| 2 | `tools/playtest/wardrobe-roster-attract.mjs` | ready | 54 | 83 | napi-rs | Async and promises (13); Insertion-ordered maps and object keys (6) |
| 3 | `tools/playtest/archery.mjs` | ready | 28 | 99 | napi-rs | JSON round-trips (1) |
| 3 | `tools/playtest/attract-voice.mjs` | ready | 14 | 99 | napi-rs | JSON round-trips (1) |
| 3 | `tools/playtest/evade-ai.mjs` | ready | 32 | 99 | napi-rs | - |
| 3 | `tools/playtest/kick-ai.mjs` | ready | 21 | 99 | napi-rs | - |
| 3 | `tools/playtest/knockdown-motion.mjs` | ready | 55 | 99 | napi-rs | - |
| 3 | `tools/playtest/rush-motion.mjs` | ready | 35 | 99 | napi-rs | - |
| 3 | `tools/playtest/counter-motion.mjs` | ready | 48 | 98 | napi-rs | JSON round-trips (1) |
| 3 | `tools/playtest/pad-presets.mjs` | ready | 26 | 97 | napi-rs | Insertion-ordered maps and object keys (1); JSON round-trips (1) |
| 3 | `tools/playtest/showcase-outfits.mjs` | ready | 20 | 95 | napi-rs | Insertion-ordered maps and object keys (3); JSON round-trips (1) |
| 3 | `tools/playtest/grasp-ai.mjs` | ready | 88 | 94 | napi-rs | Insertion-ordered maps and object keys (2); Number semantics (1) |
| 3 | `tools/playtest/local-motion-eligibility.mjs` | ready | 21 | 94 | napi-rs | Async and promises (4); Exceptions (2) |
| 3 | `tools/playtest/roster-motion.mjs` | ready | 69 | 94 | napi-rs | Insertion-ordered maps and object keys (2); JSON round-trips (1) |
| 3 | `tools/playtest/locomotion.mjs` | ready | 42 | 93 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 3 | `tools/playtest/opponent-gaze-unit.mjs` | ready | 134 | 91 | napi-rs | Insertion-ordered maps and object keys (1); Async and promises (1) |
| 3 | `tools/playtest/weapon-motion.mjs` | ready | 39 | 90 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (1) |
| 3 | `tools/playtest/cpu-dodge-throw-bouts.mjs` | ready | 39 | 89 | napi-rs | Reflection and prototypes (3); Insertion-ordered maps and object keys (1) |
| 3 | `tools/playtest/grapple-gameplay.mjs` | ready | 178 | 89 | napi-rs | Reflection and prototypes (2); Async and promises (1) |
| 3 | `tools/playtest/taunt-gameplay.mjs` | ready | 131 | 89 | napi-rs | Reflection and prototypes (2); Insertion-ordered maps and object keys (1) |
| 3 | `tools/playtest/evade-gameplay.mjs` | ready | 181 | 88 | napi-rs | Async and promises (3); Reflection and prototypes (2) |
| 3 | `tools/playtest/cpu-arena-space.mjs` | ready | 21 | 87 | napi-rs | Insertion-ordered maps and object keys (4); Reflection and prototypes (3) |
| 3 | `tools/playtest/title-arm-replay.mjs` | ready | 48 | 85 | napi-rs | Async and promises (6); Exceptions (1) |
| 3 | `tools/playtest/universal-directions-ai.mjs` | ready | 119 | 85 | napi-rs | Reflection and prototypes (3); Insertion-ordered maps and object keys (2) |
| 3 | `tools/playtest/backwalk-entry.mjs` | blocked | 41 | 84 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (10) |
| 3 | `tools/playtest/wardrobe-select.mjs` | ready | 82 | 84 | napi-rs | Async and promises (23); Insertion-ordered maps and object keys (2) |
| 3 | `tools/playtest/opponent-head-impacts.mjs` | blocked | 28 | 82 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (11) |
| 3 | `tools/playtest/pad-moves.mjs` | ready | 125 | 82 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 3 | `tools/playtest/decal-v2-weapons.mjs` | ready | 99 | 81 | napi-rs | Async and promises (13); Insertion-ordered maps and object keys (2) |
| 3 | `tools/playtest/taunt-cues.mjs` | ready | 141 | 81 | napi-rs | String offsets and slicing (1); Async and promises (6) |
| 3 | `tools/playtest/wardrobe-flows.mjs` | blocked | 59 | 81 | napi-rs | Dynamic code (eval, new Function, computed import) (3); Async and promises (17) |
| 3 | `tools/playtest/decal-v2-outfits.mjs` | blocked | 55 | 80 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (18) |
| 3 | `tools/playtest/native-hair-fit.mjs` | blocked | 12 | 80 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/sheathed-crouch-target.mjs` | blocked | 65 | 79 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (10) |
| 3 | `tools/playtest/decal-v2-hair.mjs` | blocked | 83 | 78 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (15) |
| 3 | `tools/playtest/native-weapon-drop.mjs` | blocked | 83 | 78 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (9) |
| 3 | `tools/playtest/side-walk-native.mjs` | blocked | 108 | 77 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/natsuko-standing-arm.mjs` | blocked | 74 | 76 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (10) |
| 3 | `tools/playtest/sheathed-crouch-silhouette.mjs` | blocked | 172 | 76 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (11) |
| 3 | `tools/playtest/yosai-hand-fit.mjs` | blocked | 146 | 76 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (13) |
| 3 | `tools/playtest/grasp-native-visual.mjs` | blocked | 103 | 75 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/hiruma-strike-footwork.mjs` | blocked | 83 | 75 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (11) |
| 3 | `tools/playtest/universal-directions-gameplay.mjs` | ready | 166 | 75 | napi-rs | Regex features the `regex` crate lacks (4); Reflection and prototypes (4) |
| 3 | `tools/playtest/chihaya-timeout-loss.mjs` | blocked | 53 | 73 | napi-rs | Dynamic code (eval, new Function, computed import) (2); Async and promises (12) |
| 3 | `tools/playtest/tamotsu-sword-clips.mjs` | blocked | 70 | 73 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (23) |
| 3 | `tools/playtest/mitsue-hair-flow.mjs` | blocked | 12 | 72 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/kick-gameplay.mjs` | ready | 191 | 71 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 3 | `tools/playtest/evasion-pose-unit.mjs` | blocked | 91 | 70 | napi-rs | String offsets and slicing (2); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/native-headwear-fit.mjs` | blocked | 21 | 70 | napi-rs | String offsets and slicing (2); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/taunt-motion.mjs` | blocked | 148 | 70 | napi-rs | Dynamic code (eval, new Function, computed import) (1); Async and promises (19) |
| 3 | `tools/playtest/wardrobe-preview.mjs` | blocked | 110 | 68 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/decal-v2-install.mjs` | blocked | 69 | 66 | napi-rs | String offsets and slicing (1); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/gendo-heavy-recovery.mjs` | blocked | 135 | 66 | napi-rs | String offsets and slicing (2); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/hiruma-throw-arc.mjs` | blocked | 93 | 66 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/sachiko-rib-skin.mjs` | blocked | 108 | 65 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/standing-back.mjs` | blocked | 60 | 65 | napi-rs | String offsets and slicing (4); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/yasurugi-chest-cap.mjs` | blocked | 119 | 65 | napi-rs | String offsets and slicing (2); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/opponent-gaze-roster.mjs` | blocked | 105 | 64 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/yasurugi-neck-arc.mjs` | blocked | 133 | 63 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/kick-pose-unit.mjs` | blocked | 165 | 62 | napi-rs | String offsets and slicing (6); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/runtime-stretch-matrix.mjs` | blocked | 73 | 62 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/shogen-fall-neck.mjs` | blocked | 84 | 62 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 3 | `tools/playtest/yasurugi-rib-skin.mjs` | blocked | 143 | 62 | napi-rs | String offsets and slicing (5); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/roster-stretch-detail.mjs` | blocked | 60 | 61 | napi-rs | String offsets and slicing (4); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/sachiko-attack-separation.mjs` | blocked | 39 | 61 | napi-rs | String offsets and slicing (6); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/universal-native-visual.mjs` | blocked | 135 | 61 | napi-rs | String offsets and slicing (4); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/evade-roster-fit.mjs` | blocked | 141 | 60 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/haruki-bo-grip.mjs` | blocked | 200 | 60 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/ko-body-skin.mjs` | blocked | 169 | 60 | napi-rs | String offsets and slicing (4); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/back-walk-native.mjs` | blocked | 207 | 59 | napi-rs | String offsets and slicing (3); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/wardrobe-flank.mjs` | blocked | 35 | 59 | napi-rs | String offsets and slicing (9); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/rensei-blade-grip.mjs` | blocked | 164 | 55 | napi-rs | String offsets and slicing (6); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/wardrobe-roster-live.mjs` | blocked | 153 | 54 | napi-rs | String offsets and slicing (10); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/rensei-katana-right-grip.mjs` | blocked | 157 | 53 | napi-rs | String offsets and slicing (10); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/kick-roster-fit.mjs` | blocked | 175 | 51 | napi-rs | String offsets and slicing (9); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/natsuko-yari-motion.mjs` | blocked | 339 | 50 | napi-rs | String offsets and slicing (5); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/tamotsu-scimitar.mjs` | blocked | 160 | 50 | napi-rs | String offsets and slicing (9); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/gendo-bo-grip.mjs` | blocked | 231 | 49 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 3 | `tools/playtest/hiruma-reference-poses.mjs` | blocked | 305 | 45 | napi-rs | String offsets and slicing (12); Dynamic code (eval, new Function, computed import) (1) |
| 3 | `tools/playtest/natsuko-flourish.mjs` | blocked | 297 | 44 | napi-rs | String offsets and slicing (12); Dynamic code (eval, new Function, computed import) (2) |
| 4 | `tools/playtest/stowed-arm-clearance.mjs` | blocked | 208 | 61 | napi-rs | String offsets and slicing (2); Dynamic code (eval, new Function, computed import) (1) |

## npm dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `playwright-core` | 9 | ? | unknown |  |
| `three` | 8 | ? | unknown |  |

## Blocked

- `tools/playtest/back-walk-native.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/backwalk-entry.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/chihaya-timeout-loss.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/decal-v2-accessories.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/decal-v2-hair.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/decal-v2-install.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/decal-v2-outfits.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/evade-roster-fit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/evasion-pose-unit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/gendo-bo-grip.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/gendo-heavy-recovery.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/grasp-native-visual.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/haruki-bo-grip.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/hiruma-reference-poses.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/hiruma-strike-footwork.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/hiruma-throw-arc.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/kick-pose-unit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/kick-roster-fit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/ko-body-skin.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/mitsue-hair-flow.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/native-hair-fit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/native-headwear-fit.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/native-weapon-drop.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/natsuko-flourish.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/natsuko-standing-arm.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/natsuko-yari-motion.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/opponent-gaze-roster.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/opponent-head-impacts.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/rensei-blade-grip.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/rensei-katana-right-grip.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/roster-stretch-detail.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/runtime-stretch-matrix.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/sachiko-attack-separation.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/sachiko-rib-skin.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/sheathed-crouch-silhouette.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/sheathed-crouch-target.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/shogen-fall-neck.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/side-walk-native.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/standing-back.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/stowed-arm-clearance.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/tamotsu-scimitar.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/tamotsu-sword-clips.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/taunt-motion.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/universal-native-visual.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/wardrobe-flank.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/wardrobe-flows.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/wardrobe-preview.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/wardrobe-roster-live.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/wardrobe.js`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/yasurugi-chest-cap.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/yasurugi-neck-arc.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/yasurugi-rib-skin.mjs`: Uses dynamic code (eval, new Function or computed imports).
- `tools/playtest/yosai-hand-fit.mjs`: Uses dynamic code (eval, new Function or computed imports).

## Risk guide

- **String offsets and slicing** (High): JS indexes strings in UTF-16 code units, Rust in UTF-8 bytes. Offsets that cross the boundary must be converted, or non-ASCII text gets wrong ranges silently.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config in JS syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic code (eval, new Function, computed import)** (High): eval, new Function and computed imports have no Rust equivalent. Keep this part in JS or replace it with an explicit registry.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Insertion-ordered maps and object keys** (Medium): JS Map, Set and object keys keep insertion order. `HashMap` does not: use `indexmap` wherever order reaches output. With serde_json's `preserve_order`, `Map::remove` swaps the last key into the hole: use `shift_remove` for JS `delete`. Sort with `js::sort` when a comparator can return NaN: the order then depends on V8's algorithm.
- **Exceptions** (Low): Thrown errors become `Result`. Errors crossing the bridge must map back to the same JS error shape.
- **Async and promises** (Medium): Promises become futures. Bridge with napi-rs `async fn` or `wasm-bindgen-futures`, or keep the async shell in JS and port the sync core.
- **Generators** (Medium): Lazy generators become iterators, or return a collected Vec across the bridge.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Number semantics** (Low): JS numbers are f64; bitwise ops truncate to i32; parseInt is lenient. Pick Rust integer types deliberately. Printing differs: `${n}` gives `1e+21`, `1e-7` and `0` for -0 where Rust's `{}` does not, so use `js::number_to_string`. `Math.round` rounds halves up (-2.5 gives -2), Rust's `round` away from zero: use `js::math_round`. `toFixed` rounds exact halves up ((2.5).toFixed(0) is "3"), Rust's `{:.0}` to even.
- **JSON round-trips** (Low): JSON.stringify key order and number formatting must match `serde_json` output if the result is user-visible.

## Whole app

Shape: **library**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| Showdown: `.` | library | no main and no server: the package's public API |
| rokugan-showdown-playtest: `tools/playtest` | library | no main and no server: the package's public API |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `playwright-core` | no | 9 | ? | unknown |  |
| `three` | no | 8 | ? | unknown |  |

### Pieces, in port order

- wave 0: `art/True3d/decal-v2/weapons/` (2 lines)
- wave 0: `js/fit/` (124 lines)
- wave 0: `tools/playtest/atlas-fighters.js` (153 lines)
- wave 0: `tools/playtest/atlas-grounding.js` (91 lines)
- wave 0: `tools/playtest/atlas-tour.js` (42 lines)
- wave 0: `tools/playtest/combat-bodies.js` (134 lines)
- wave 0: `tools/playtest/decal-v2-accessories.mjs` (74 lines)
- wave 0: `tools/playtest/decal-v2-character.mjs` (35 lines)
- wave 0: `tools/playtest/desktop.js` (89 lines)
- wave 0: `tools/playtest/fighter-noon.cjs` (46 lines)
- wave 0: `tools/playtest/grasp-native-sheet.mjs` (49 lines)
- wave 0: `tools/playtest/shot.js` (22 lines)
- wave 0: `tools/playtest/soak.js` (36 lines)
- wave 0: `tools/playtest/wardrobe-flank-surface.mjs` (61 lines)
- wave 0: `tools/playtest/wardrobe-roster-surface.mjs` (37 lines)
- wave 0: `tools/playtest/wardrobe.js` (282 lines)
- wave 0: `vendor/` (31316 lines)
- wave 0: `vendor/jsm/utils/` (876 lines)
- wave 1: `tools/` (46 lines)
- wave 1: `tools/playtest/wardrobe-flank-test.mjs` (20 lines)
- wave 1: `tools/playtest/wardrobe-roster-spec.mjs` (31 lines)
- wave 1: `vendor/jsm/loaders/` (2809 lines)
- wave 2: `js/`, `js/anim/`, tangled: one piece (13838 lines)
- wave 2: `tools/playtest/wardrobe-roster-attract.mjs` (54 lines)
- wave 3: `tools/playtest/archery.mjs` (28 lines)
- wave 3: `tools/playtest/attract-voice.mjs` (14 lines)
- wave 3: `tools/playtest/back-walk-native.mjs` (207 lines)
- wave 3: `tools/playtest/backwalk-entry.mjs` (41 lines)
- wave 3: `tools/playtest/chihaya-timeout-loss.mjs` (53 lines)
- wave 3: `tools/playtest/counter-motion.mjs` (48 lines)
- wave 3: `tools/playtest/cpu-arena-space.mjs` (21 lines)
- wave 3: `tools/playtest/cpu-dodge-throw-bouts.mjs` (39 lines)
- wave 3: `tools/playtest/decal-v2-hair.mjs` (83 lines)
- wave 3: `tools/playtest/decal-v2-install.mjs` (69 lines)
- wave 3: `tools/playtest/decal-v2-outfits.mjs` (55 lines)
- wave 3: `tools/playtest/decal-v2-weapons.mjs` (99 lines)
- wave 3: `tools/playtest/evade-ai.mjs` (32 lines)
- wave 3: `tools/playtest/evade-gameplay.mjs` (181 lines)
- wave 3: `tools/playtest/evade-roster-fit.mjs` (141 lines)
- wave 3: `tools/playtest/evasion-pose-unit.mjs` (91 lines)
- wave 3: `tools/playtest/gendo-bo-grip.mjs` (231 lines)
- wave 3: `tools/playtest/gendo-heavy-recovery.mjs` (135 lines)
- wave 3: `tools/playtest/grapple-gameplay.mjs` (178 lines)
- wave 3: `tools/playtest/grasp-ai.mjs` (88 lines)
- wave 3: `tools/playtest/grasp-native-visual.mjs` (103 lines)
- wave 3: `tools/playtest/haruki-bo-grip.mjs` (200 lines)
- wave 3: `tools/playtest/hiruma-reference-poses.mjs` (305 lines)
- wave 3: `tools/playtest/hiruma-strike-footwork.mjs` (83 lines)
- wave 3: `tools/playtest/hiruma-throw-arc.mjs` (93 lines)
- wave 3: `tools/playtest/kick-ai.mjs` (21 lines)
- wave 3: `tools/playtest/kick-gameplay.mjs` (191 lines)
- wave 3: `tools/playtest/kick-pose-unit.mjs` (165 lines)
- wave 3: `tools/playtest/kick-roster-fit.mjs` (175 lines)
- wave 3: `tools/playtest/knockdown-motion.mjs` (55 lines)
- wave 3: `tools/playtest/ko-body-skin.mjs` (169 lines)
- wave 3: `tools/playtest/local-motion-eligibility.mjs` (21 lines)
- wave 3: `tools/playtest/locomotion.mjs` (42 lines)
- wave 3: `tools/playtest/mitsue-hair-flow.mjs` (12 lines)
- wave 3: `tools/playtest/native-hair-fit.mjs` (12 lines)
- wave 3: `tools/playtest/native-headwear-fit.mjs` (21 lines)
- wave 3: `tools/playtest/native-weapon-drop.mjs` (83 lines)
- wave 3: `tools/playtest/natsuko-flourish.mjs` (297 lines)
- wave 3: `tools/playtest/natsuko-standing-arm.mjs` (74 lines)
- wave 3: `tools/playtest/natsuko-yari-motion.mjs` (339 lines)
- wave 3: `tools/playtest/opponent-gaze-roster.mjs` (105 lines)
- wave 3: `tools/playtest/opponent-gaze-unit.mjs` (134 lines)
- wave 3: `tools/playtest/opponent-head-impacts.mjs` (28 lines)
- wave 3: `tools/playtest/pad-moves.mjs` (125 lines)
- wave 3: `tools/playtest/pad-presets.mjs` (26 lines)
- wave 3: `tools/playtest/rensei-blade-grip.mjs` (164 lines)
- wave 3: `tools/playtest/rensei-katana-right-grip.mjs` (157 lines)
- wave 3: `tools/playtest/roster-motion.mjs` (69 lines)
- wave 3: `tools/playtest/roster-stretch-detail.mjs` (60 lines)
- wave 3: `tools/playtest/runtime-stretch-matrix.mjs` (73 lines)
- wave 3: `tools/playtest/rush-motion.mjs` (35 lines)
- wave 3: `tools/playtest/sachiko-attack-separation.mjs` (39 lines)
- wave 3: `tools/playtest/sachiko-rib-skin.mjs` (108 lines)
- wave 3: `tools/playtest/sheathed-crouch-silhouette.mjs` (172 lines)
- wave 3: `tools/playtest/sheathed-crouch-target.mjs` (65 lines)
- wave 3: `tools/playtest/shogen-fall-neck.mjs` (84 lines)
- wave 3: `tools/playtest/showcase-outfits.mjs` (20 lines)
- wave 3: `tools/playtest/side-walk-native.mjs` (108 lines)
- wave 3: `tools/playtest/standing-back.mjs` (60 lines)
- wave 3: `tools/playtest/tamotsu-scimitar.mjs` (160 lines)
- wave 3: `tools/playtest/tamotsu-sword-clips.mjs` (70 lines)
- wave 3: `tools/playtest/taunt-cues.mjs` (141 lines)
- wave 3: `tools/playtest/taunt-gameplay.mjs` (131 lines)
- wave 3: `tools/playtest/taunt-motion.mjs` (148 lines)
- wave 3: `tools/playtest/title-arm-replay.mjs` (48 lines)
- wave 3: `tools/playtest/universal-directions-ai.mjs` (119 lines)
- wave 3: `tools/playtest/universal-directions-gameplay.mjs` (166 lines)
- wave 3: `tools/playtest/universal-native-visual.mjs` (135 lines)
- wave 3: `tools/playtest/wardrobe-flank.mjs` (35 lines)
- wave 3: `tools/playtest/wardrobe-flows.mjs` (59 lines)
- wave 3: `tools/playtest/wardrobe-preview.mjs` (110 lines)
- wave 3: `tools/playtest/wardrobe-roster-live.mjs` (153 lines)
- wave 3: `tools/playtest/wardrobe-select.mjs` (82 lines)
- wave 3: `tools/playtest/weapon-motion.mjs` (39 lines)
- wave 3: `tools/playtest/yasurugi-chest-cap.mjs` (119 lines)
- wave 3: `tools/playtest/yasurugi-neck-arc.mjs` (133 lines)
- wave 3: `tools/playtest/yasurugi-rib-skin.mjs` (143 lines)
- wave 3: `tools/playtest/yosai-hand-fit.mjs` (146 lines)
- wave 4: `tools/playtest/stowed-arm-clearance.mjs` (208 lines)

### Decisions for the user

**D1** (shape): The app is a library, entered through Showdown (.), rokugan-showdown-playtest (tools/playtest). Port every entry point, in that shape?

> Yes: the Rust crate's public API becomes the library's front door

**D2** (blocked tools/playtest/back-walk-native.mjs): tools/playtest/back-walk-native.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D3** (blocked tools/playtest/backwalk-entry.mjs): tools/playtest/backwalk-entry.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D4** (blocked tools/playtest/chihaya-timeout-loss.mjs): tools/playtest/chihaya-timeout-loss.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D5** (blocked tools/playtest/decal-v2-accessories.mjs): tools/playtest/decal-v2-accessories.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D6** (blocked tools/playtest/decal-v2-hair.mjs): tools/playtest/decal-v2-hair.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D7** (blocked tools/playtest/decal-v2-install.mjs): tools/playtest/decal-v2-install.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D8** (blocked tools/playtest/decal-v2-outfits.mjs): tools/playtest/decal-v2-outfits.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D9** (blocked tools/playtest/evade-roster-fit.mjs): tools/playtest/evade-roster-fit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D10** (blocked tools/playtest/evasion-pose-unit.mjs): tools/playtest/evasion-pose-unit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D11** (blocked tools/playtest/gendo-bo-grip.mjs): tools/playtest/gendo-bo-grip.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D12** (blocked tools/playtest/gendo-heavy-recovery.mjs): tools/playtest/gendo-heavy-recovery.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D13** (blocked tools/playtest/grasp-native-visual.mjs): tools/playtest/grasp-native-visual.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D14** (blocked tools/playtest/haruki-bo-grip.mjs): tools/playtest/haruki-bo-grip.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D15** (blocked tools/playtest/hiruma-reference-poses.mjs): tools/playtest/hiruma-reference-poses.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D16** (blocked tools/playtest/hiruma-strike-footwork.mjs): tools/playtest/hiruma-strike-footwork.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D17** (blocked tools/playtest/hiruma-throw-arc.mjs): tools/playtest/hiruma-throw-arc.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D18** (blocked tools/playtest/kick-pose-unit.mjs): tools/playtest/kick-pose-unit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D19** (blocked tools/playtest/kick-roster-fit.mjs): tools/playtest/kick-roster-fit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D20** (blocked tools/playtest/ko-body-skin.mjs): tools/playtest/ko-body-skin.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D21** (blocked tools/playtest/mitsue-hair-flow.mjs): tools/playtest/mitsue-hair-flow.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D22** (blocked tools/playtest/native-hair-fit.mjs): tools/playtest/native-hair-fit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D23** (blocked tools/playtest/native-headwear-fit.mjs): tools/playtest/native-headwear-fit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D24** (blocked tools/playtest/native-weapon-drop.mjs): tools/playtest/native-weapon-drop.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D25** (blocked tools/playtest/natsuko-flourish.mjs): tools/playtest/natsuko-flourish.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D26** (blocked tools/playtest/natsuko-standing-arm.mjs): tools/playtest/natsuko-standing-arm.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D27** (blocked tools/playtest/natsuko-yari-motion.mjs): tools/playtest/natsuko-yari-motion.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D28** (blocked tools/playtest/opponent-gaze-roster.mjs): tools/playtest/opponent-gaze-roster.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D29** (blocked tools/playtest/opponent-head-impacts.mjs): tools/playtest/opponent-head-impacts.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D30** (blocked tools/playtest/rensei-blade-grip.mjs): tools/playtest/rensei-blade-grip.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D31** (blocked tools/playtest/rensei-katana-right-grip.mjs): tools/playtest/rensei-katana-right-grip.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D32** (blocked tools/playtest/roster-stretch-detail.mjs): tools/playtest/roster-stretch-detail.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D33** (blocked tools/playtest/runtime-stretch-matrix.mjs): tools/playtest/runtime-stretch-matrix.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D34** (blocked tools/playtest/sachiko-attack-separation.mjs): tools/playtest/sachiko-attack-separation.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D35** (blocked tools/playtest/sachiko-rib-skin.mjs): tools/playtest/sachiko-rib-skin.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D36** (blocked tools/playtest/sheathed-crouch-silhouette.mjs): tools/playtest/sheathed-crouch-silhouette.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D37** (blocked tools/playtest/sheathed-crouch-target.mjs): tools/playtest/sheathed-crouch-target.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D38** (blocked tools/playtest/shogen-fall-neck.mjs): tools/playtest/shogen-fall-neck.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D39** (blocked tools/playtest/side-walk-native.mjs): tools/playtest/side-walk-native.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D40** (blocked tools/playtest/standing-back.mjs): tools/playtest/standing-back.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D41** (blocked tools/playtest/stowed-arm-clearance.mjs): tools/playtest/stowed-arm-clearance.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D42** (blocked tools/playtest/tamotsu-scimitar.mjs): tools/playtest/tamotsu-scimitar.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D43** (blocked tools/playtest/tamotsu-sword-clips.mjs): tools/playtest/tamotsu-sword-clips.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D44** (blocked tools/playtest/taunt-motion.mjs): tools/playtest/taunt-motion.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D45** (blocked tools/playtest/universal-native-visual.mjs): tools/playtest/universal-native-visual.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D46** (blocked tools/playtest/wardrobe-flank.mjs): tools/playtest/wardrobe-flank.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D47** (blocked tools/playtest/wardrobe-flows.mjs): tools/playtest/wardrobe-flows.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D48** (blocked tools/playtest/wardrobe-preview.mjs): tools/playtest/wardrobe-preview.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D49** (blocked tools/playtest/wardrobe-roster-live.mjs): tools/playtest/wardrobe-roster-live.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D50** (blocked tools/playtest/wardrobe.js): tools/playtest/wardrobe.js is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D51** (blocked tools/playtest/yasurugi-chest-cap.mjs): tools/playtest/yasurugi-chest-cap.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D52** (blocked tools/playtest/yasurugi-neck-arc.mjs): tools/playtest/yasurugi-neck-arc.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D53** (blocked tools/playtest/yasurugi-rib-skin.mjs): tools/playtest/yasurugi-rib-skin.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D54** (blocked tools/playtest/yosai-hand-fit.mjs): tools/playtest/yosai-hand-fit.mjs is blocked: Uses dynamic code (eval, new Function or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D55** (dependency playwright-core): Which crate replaces playwright-core (used by 9 units)?

> Research it against primary sources into rust/research/playwright-core.md before porting what uses it

**D56** (dependency three): Which crate replaces three (used by 8 units)?

> Research it against primary sources into rust/research/three.md before porting what uses it

**D57** (tangled units): js/, js/anim/ import each other (13838 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

