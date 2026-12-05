# record-harness.md — how to record the JS game's simulation for rust-anything parity

Status: RESEARCH COMPLETE — design recommended and **empirically validated** (probe run 2026-12-05,
results in §2). Implementer: promote the validated probe (below) to `rust/tools/record-sim.mjs`.
Scope: U1+ parity gates. Prerequisite U0 (seeded PRNG) is DONE at `d264ea1` (§8).

Decision in one line: **record with a Node-stub harness** (`node rust/tools/record-sim.mjs` →
JSONL trace on stdout, wired into `rust-anything app record/replay`); the browser-CDP path
(playwright-core + headless Edge) is demoted to an optional one-off cross-check and visual QA.

Fact mapping for the six questions asked: (1) DOM census §3 · (2) Node-stub viability + exact stub
surface §2/§4 · (3) browser alternative + why not primary §10 · (4) capture surface + format §6 ·
(5) rust-anything wiring + cases.jsonl shape §7 · (6) determinism status + seeded sites §8.

---

## 1. Decision

**Node-stub harness is the recording substrate.** Reasons (evidence in §2, §10):

1. **Proven in-repo, on this host, today.** `tools/playtest/evade-gameplay.mjs` already runs the
   real `Match` in bare Node (9/9 tests pass, 10.1 s, Node v26.13.0 — run 2026-12-05), using
   `registerHooks` to resolve `three` → `vendor/three.module.js` (`evade-gameplay.mjs:10-13`) and
   stub ctx (`evade-gameplay.mjs:14,20-21,24-25`). This research extended that to a **full real
   `Match` constructor + real `step()` + real `render()`** running headless, deterministic,
   asset-free, server-free (§2).
2. **Hermetic determinism.** No GLB/voice asset loading, no rAF timing, no audio-decode state, no
   user `localStorage` — every one of those is a noise source in the browser path (§10).
3. **Speed + RAM.** 5400 sim frames in **2.6 s** measured (§2). The host is RAM-constrained
   (`rust/MAP.md` session log 2026-12-05 07:15: renderer-wgpu research failed, host RAM floor
   719 MiB < 1024 MiB); headless Edge+WebGL is strictly heavier than bare Node.
4. **No fidelity loss for the sim.** The sim modules (`js/game.js`, `js/fighter.js`, `js/ai.js`,
   `js/input.js`, `js/roster.js`, `js/evasion.js`) are the same code in both substrates; the
   browser adds only presentation (THREE visuals, audio, fx particles), none of which feeds back
   into sim state (§8, §9).

The harness presents the sim as a **CLI** (argv in → JSONL trace out), which is exactly the shape
`rust-anything app record/app replay/app front-door` expects for an app (§7). The eventual native
winit app (ADR-001) embeds the same sim crate; its CI parity gate reuses the same CLI trace
comparison (the kit's `app_cases.rs`/trycmd pattern, `whole-app.md` §6.3).

## 2. Empirical validation (this document is not theoretical)

Probe artifacts (validated, ready to promote): `C:\Users\akodo\AppData\Local\hermes\cache\scratch\rh-probe\probe.mjs`
+ `stub-live-fighter.mjs`. Ran on this host, Node v26.13.0, from the repo, 2026-12-05.

| Run | Result |
|---|---|
| seed 42, 300 frames, real ctor + real `step()` + real `render()` | completed; `rng.calls`=122; trace 392,458 B |
| seed 42 ×2 (same process + separate processes) | **byte-identical** (sha256 `12b8b55c…`) |
| seed 43, 300 frames | diverges as expected (`rng.calls`=161 vs 122) |
| seed 42, 5400 frames (90 s game time) | completed in **2.636 s** wall; `rng.calls`=2583; trace 7,590,145 B (~1.4 KB/frame) |

Long-run coverage confirmed from the trace: phases `intro→fight→ko`; round transition at frame 3784
(1→2); events captured: `roundStart`×2, `block`×26, `hit`×29, `super`×3, `throwBreak`×2, `ko`×1;
projectiles, grasp and weapon-drop paths all exercised.

**Trap found empirically:** the first long run crashed at `js/game.js:545`
(`this.hud.cutIn is not a function`) on the first super activation — a 300-frame run never reaches
a super. The stub surface must be exhaustive (§4); short smoke runs are not sufficient validation.

## 3. Module DOM-coupling census (question 1)

| Module | DOM/GL coupling | Verdict for headless sim |
|---|---|---|
| `js/game.js` | only `import * as THREE from 'three'` (`js/game.js:2`); **zero `THREE.` runtime uses** (grep-verified). Imports 4 anim modules (`js/game.js:5-8`) that construct THREE math objects **at module scope** (`js/anim/opponent-gaze.js:4-6`, `js/anim/standing-back.js:5-6`, `js/anim/sachiko-equipped-stance.js:15-18`, `js/anim/yasurugi-chest-cap.js:18`) | Runnable in Node **iff** `three` resolves to a working module (hook → `vendor/three.module.js`, §4 T9) |
| `js/fighter.js` | none | pure |
| `js/ai.js` | none | pure (shares `match.rng`, `js/ai.js:11`) |
| `js/roster.js`, `js/evasion.js` | none | pure data/logic |
| `js/settings.js` | `localStorage` **at import time** (`js/settings.js:5-7`, try/catch-wrapped; `DEFAULTS {shake:true, flash:true}` at `js/settings.js:4`) | stub `localStorage` before import; pin values (§4) |
| `js/input.js` | `localStorage` + `addEventListener` (Input ctor) + `navigator.getGamepads?.()` (pads()); `CommandReader` (`js/input.js:187`) is pure | real Input works in Node with two global stubs (proven: `evade-gameplay.mjs:20-21`) |
| `js/main.js` | app shell: rAF loop, URL params, THREE renderer, audio, ui | **never import from the harness** (T14) |
| `js/live-fighter.js` | GLTFLoader + THREE + scene heavy | **stub it** (§4) |

## 4. Exact stub surface (question 2) — every entry cited

Load order matters: `registerHooks` + global stubs **before** `await import('js/game.js')`
(pattern: `evade-gameplay.mjs:10-13,20-21`).

**Module hooks**
- `three` → `vendor/three.module.js` (real module; anim modules construct `Vector3`/`Quaternion`/
  `Matrix4` at import — `js/anim/opponent-gaze.js:4-6` etc.). Pattern proven at
  `evade-gameplay.mjs:10-13`. A tiny fake `three` is NOT safe (T9).
- `./live-fighter.js` → local stub exporting `createFighterVisual` (the only name `js/game.js:4`
  imports from it), returning a dummy sprite: `{update(){}, finishPortraitHair(){}, wearDamage(){},
  dispose(){}, dropped():meshStub, projectile():meshStub}`.

**Global stubs (before import)**
- `localStorage` → `{getItem: () => null}` (settings.js:6 runs at import; input.js `loadJSON`).
- `addEventListener` → noop (Input ctor). `navigator` needs no stub: Node ≥21 defines it, and
  `getGamepads` is optional-chained (`js/input.js` pads()) → `[]`.

**ctx passed to `new Match(opts, ctx)`** (real ctor contract: `js/game.js:20-37`; same shape the app
builds at `js/main.js:262-264`):
- `fx` — explicit object, 18 no-op methods + `norm: {emit(){}}` + mesh-returning `projectileMesh`/
  `dropWeapon`. Call sites: `js/game.js:148,385,477,547,561,571,596,606,631` and `js/fighter.js:217,
  253,295,320,368` — note `fighter.js` additionally needs `breath`, `healNumbers`, `notes`, `quake`
  (T1). `norm.emit` is nested — a flat quiet-Proxy breaks on it (T4).
- `audio` — `{sfx(){}, voice: () => undefined, duck(){}}`. `voice()` must return `undefined` so
  `js/game.js:48` (`?? 0`) pins intro timing (normalization N2).
- `hud` — explicit object: `update, announce, callout, comboCount, comboEnd, cutIn, flash, popup,
  stamp, victory, victoryOff, show, wipe` + **`cutFighter: null`** (T6). Call sites: `js/game.js:
  104,132,330-331,407,434-437,458,494-495,503,545,698`.
- `scene` — `{remove(){}, add(){}}` (projectile filter `js/game.js:594`, drops).
- `camera` — `{position:{set(){}}, lookAt(){}, setViewOffset(){}, clearViewOffset(){}, view:null,
  aspect:16/9}` (render reads `view`/`aspect`, `js/game.js:700-720`).
- `input` — CPU-vs-CPU: `{poll(){}, rumble(){}, pressed:()=>false, cur:{1:{},2:{}}}` — `rumble` is
  called **by the sim** (`js/game.js:447` rage path, T10). Scripted-human cases: use the real
  `Input` class with the global stubs (proven: `evade-gameplay.mjs:20-21` + `input.keys.add(...)`).
- `visuals` — `{views:[null,null], dispose(){}}` (ctor reads `visuals.views[i]`, `js/game.js:29`;
  `createFighterVisual` is stubbed so views are unused).
- `arena` — omit/undefined (render guards `if (this.arena)`, `js/game.js:719`).
- `events` — collector `(t,d)=>…` (emit via `js/game.js:41`; event sites `js/game.js:72,291,333,369,
  419,438,470,497,536,548,635`).

**Settings pin (before match construction)**: `settings.shake = true; settings.flash = true`
(`js/settings.js:4` defaults). `shake` is **stream-affecting**: `js/game.js:652` gates `shakeT`, and
`js/game.js:706` consumes shared-stream draws while `shakeT > 0` (N4, T7).

**Mesh stub shape** (returned by `projectileMesh`/`dropWeapon`/sprite `projectile`/`dropped`):
`{position:{set(){}}, rotation:{z:0}, scale:{x:1,y:1,z:1}, userData:{}}` — consumers: `js/game.js:
571-575` (`position.set`, `rotation.z +=`, `scale.x = -1`), `js/game.js:594` (`userData.halo?`,
`userData.streak?`), render drops loop (`d.mesh.userData.liveWeapon`, `position.set`, `rotation.z`).

## 5. Harness structure (`rust/tools/record-sim.mjs`)

- **CLI contract** (fixed schema, recorded as the app's commands): `--p1 --p2 --seed --cpu --difficulty
  --rounds --timer --frames --arena --training --script`. Unknown fighter id / bad args → exit ≠ 0 +
  one error-JSON line on stdout (recorded as explicit error cases; the kit's semantic traps are
  disabled, §7).
- **Construction**: the **real** `new Match(opts, ctx)` with §4 stubs — not the `Object.create`
  bypass (T2). The ctor sets up `rng` (`js/game.js:26`), fighters, readers, both `AI`s (which read
  `match.rng` at `js/ai.js:18`), then runs the real `startRound()` (intro → `speakIntro` →
  `roundStart` event).
- **Loop**: synchronous, no rAF — `for (k=0; k<maxFrames && !m.over; k++) { input.poll(); m.step(); }`
  (the `soak.js:21-22` pattern, proven browser-side; Node does it natively).
- **`step()` calls the real `render()` at its end** (`js/game.js:159`) — keep it running (T3). Real
  `render()` is safe headless: anim modules early-return without `sprite.model`
  (`js/anim/standing-back.js:92-93`, `js/anim/sachiko-equipped-stance.js:64`,
  `js/anim/yasurugi-chest-cap.js:13`, `opponent-gaze` rig() → null → skip), sprite `update`/
  `finishPortraitHair` are stubbed/optional-chained.
- **Output**: JSONL — one `header` line, one `frame` line per step, one `final` line (§6).
  Deterministic key order (fixed insertion order), `\n` endings, floats via `JSON.stringify`
  (shortest round-trip; diffs use `--float-tolerance 1e-9` per ADR-002).

## 6. Per-frame capture surface + format (question 4)

Validated field list (exactly what the probe captured, §2):

- **Match level**: `pf, phase, round, clock, hitstop, freeze, slow, shakeT, shakeMag, rngCalls`
  (the `Rng.calls` canary — `js/rng.js` counts every draw; this is the first-divergence localizer),
  `over`.
- **Per fighter** (`a`, `b`): `hp, maxHp, rage, rageT, x, y, z, vx, vy, vz, facing, state,
  prevState, sf, mf, move(name|null), moveSpecial, moveSuper, stun, invuln, buffs{k:{t,mag}}, focus,
  disarmed, weaponDrop, wins, combo, hitCount, lastHitF, flash, afterimage, riseTicks, riseDown,
  airAttackUsed, countering, buffer(btn|null), frozenEvade, hidden, intent{x,up,down}`.
- **Entities**: `projectiles[]` (`x,y,z,vx,vy,life,hitCount,cd,owner(kind=side),kind,dmg,size,super,
  ground,low,arc`), `pillars[]` (`x,z,t,owner`), `drops[]` (`x,z,t,f`), `grasp` (`att/def` sides|null).
- **Events**: per-frame `events[]` — `{t, d}` from the emit sites listed in §4.

Excluded deliberately: camera state (`camX/camZ/camY/punch/lens` — render-only, U4's domain) and
sprite internals. `shakeT/shakeMag` ARE included: the sim sets them (`js/game.js:652`) and render
mutates + draws on them (`js/game.js:706`), so they gate stream consumption and belong to the
sim contract.

**Format rationale**: line-oriented JSONL = trycmd-diff friendly; one line per frame = ADR-002's
"identical simulation state after N frames"; the `rngCalls` canary pinpoints the exact frame where
Rust and JS streams diverge. **Size**: ~1.4 KB/frame measured → gate cases should run to `over` or
cap at ≤1800 frames (~2.5 MB); 5400-frame soaks (~7.6 MB) may be stored as sha256 + final-state
summaries outside `rust/app-cases/` if trycmd bloats (T13).

## 7. rust-anything wiring (question 5)

**App level (primary).** The harness IS "the original CLI" for recording purposes. From CLI help
(verified 2026-12-05, rust-anything 2.0.0):

```
rust-anything app record . --inputs rust/app-cases/inputs.jsonl \
  --float-tolerance 1e-9 --no-traps --timeout 120 \
  -- node rust/tools/record-sim.mjs
```

- `--inputs` JSONL shape (CLI help, verbatim): `{"name", "args": [...], "stdin", "env": {...},
  "files": {path: text}}` → one case per argv invocation, e.g.
  `{"name":"sachiko-vs-mitsue-seed42-cpu","args":["--p1","sachiko","--p2","mitsue","--seed","42","--cpu","1,2","--difficulty","4","--frames","5400"]}`.
- `--no-traps`: the sim CLI has a fixed schema; semantic trap inputs don't apply. Error paths are
  supplied as explicit cases instead (kit: record "its error paths").
- `--float-tolerance 1e-9`: ADR-002's parity bar; absorbs cross-language ulp noise (T11).
- **Double-run policy**: `app record` runs every case twice (kit method, `whole-app.md`: disagreements
  are noise to normalize, "never silently accept noise"). For a seeded sim, runs must be
  **byte-identical** — validated in §2. Any noise = a U0 determinism regression → fix before
  recording anything.
- `rust-anything app replay` must reach 100% against the Node harness. Then `app front-door`
  scaffolds `rust/app` (clap parser from recorded commands), `app wire` hands commands to the sim
  crate per unit, kill switch `RUST_ANYTHING_UNIT_SIM=original` until each unit is ported. The
  Rust binary takes the same argv and prints the same trace; the native winit app embeds the same
  sim crate and reuses this CLI gate in CI (`whole-app.md` §6.3 `app_cases.rs`/trycmd pattern).

**Unit level (pure-function units).** `rust-anything record [CRATE_DIR] --inputs … --float-tolerance
1e-9`, inputs shape `{"fn": name, "args": [...]}` (CLI help). Precedent — U0's rng: bit-exact vectors
recorded by `rust/tools/gen_rng_vectors.mjs` → `rust/crates/sim/tests/rng-vectors.json` → gate
`rust/crates/sim/tests/rng_parity.rs` (integer-only, `to_bits()` equality). For U1/U2 the app-level
trace is the evidence (kit library-shape rule: no process to replay → recorded cases are the gate,
`whole-app.md`).

## 8. Determinism prerequisite + seeded sites (question 6)

**Status: U0 DONE** — commit `d264ea1` "U0: seeded-PRNG determinism (ADR-007)". `js/rng.js`
mulberry32 `Rng` (with `calls` counter) shared by `Match` + both AI (`js/game.js:26`,
`js/ai.js:11`); `?seed=` session cursor (`js/main.js:398`), per-match cursor `nextSeed`
(`js/main.js:257-260`, rematch strips `seed` from `lastOpts` at `js/main.js:260`). Evidence in the
commit + `rust/MAP.md`: same-seed 1500/1500 ticks identical, diff-seed diverges t98, smoke 15/15,
tour 8/8. Rust side exists (untracked): `rust/crates/sim/src/rng.rs` + parity gate.

**Seeded sites (census verified at `d264ea1`, re-verified at this HEAD 2026-12-05):**

- `js/game.js` — 6 lines / 8 occurrences:
  - `:26` ctor `new Rng(opts.seed)`
  - `:46` intro quote index (`speakIntro`)
  - `:350` evade-buff roll
  - `:475` disarm pushback distance
  - `:521` win-quote index
  - `:596` `puff()` — 2 draws × 20 particles (poison-projectile ground hits, via `:571`)
  - `:706` `render()` camera shake — 2 draws/frame while `shakeT > 0` (gated by `settings.shake`,
    `:652`) — **the site that forces the harness to run real `render()` (T3)**
- `js/ai.js` — 16 lines / 17 occurrences (U0 census): `:18` style, `:54` `roll(p)` helper (~21
  indirect call sites: `:74,80,94,102,117,135,139,141,147,152,155,156,159,163,164,180,190,191,206,
  208,219,…`), `:192` flankZ, `:220` superCd, `:261,264,269,270,274,277,279,280,281,286,293,296`
  spacing / special strength / projectile cooldown. All consume the single shared stream; the
  `rngCalls` canary detects any count/order change.

**Remaining unseeded `Math.random`** (ADR-007 allows; classified flow/cosmetic — `rust/MAP.md`
session log 2026-12-05 05:30): `js/fx.js` (particles), `js/audio.js` (voice gating/take + sfx
pitch), `js/ui.js`, `js/arena.js`, `js/main.js` (attract roster), `js/showcase-outfits.js`,
`js/rng.js` `randomSeed` (intentional session entropy). None feeds sim state — except
`audio.voice()`'s **return value**, handled by normalization N2.

**Harness-side determinism requirements**: pin `settings.shake/flash` (§4); pin `audio.voice →
undefined` (N2); synchronous stepping (no frame-time dependence); sim modules contain no
`Date.now`/`performance.now`/rAF (grep-verified zero hits in game/fighter/ai/roster/evasion).

## 9. Known normalizations (the harness contract)

The harness defines a **deterministic sim-only oracle**; the Rust port must reproduce the harness,
and the harness (not the browser game) is the diff target. Every deliberate divergence:

- **N1 — no assets.** GLB models/voices never load (`live-fighter` stubbed). Visual state is not
  part of the sim contract.
- **N2 — intro timing pinned.** `audio.voice → undefined` → `js/game.js:48` `?? 0` → `seconds=0` →
  `replyFrame = max(16, 9) = 16` (`js/game.js:69`), `fightFrame = 100` (`js/game.js:65,70`). The
  real browser game varies intro length with voice-asset duration and a real-time "let the current
  line finish" gate (`js/audio.js` `voice()`: `Math.random` gate + `prev.end` timing) — inherently
  non-deterministic across runs. `pf` resets to 100 when the fight starts (`js/game.js:106`), so
  fight-phase state is intro-length-independent; cross-checks align on fight-relative frames.
- **N3 — fx/audio/ui randomness absent.** Those `Math.random` sites never touch the shared `Rng`
  stream; real-game particle noise is irrelevant to sim state.
- **N4 — settings pinned to defaults** (`shake:true, flash:true`, `js/settings.js:4`). A real user
  with `shake:false` in localStorage gets a different stream (no `:706` draws, `:652` gate); the
  recording contract = defaults.

## 10. Browser-CDP alternative — why not primary (question 3)

The pattern exists and works: `tools/playtest/soak.js` (playwright-core; **synchronous stepping**
in `page.evaluate` — `soak.js:21-22`: `app.input.poll(); app.match.step();` up to 9000 frames;
needs a server on `127.0.0.1:8765`) and the scratch `probe_chip.js` pattern (headless Edge,
`window.RokuganShowdown.app`, `?p1=&p2=&cpu=&seed=` URL params, `js/main.js:398,405`).

Rejected as primary because:
1. **RAM-constrained host** — `rust/MAP.md` session log 07:15: renderer-wgpu research failed at
   719 MiB < 1024 MiB floor. Headless Edge+WebGL (`soak.js` needs `--use-angle=d3d11`; probes need
   `--enable-unsafe-swiftshader`) is strictly heavier than bare Node.
2. **Noise sources**: GLB asset loading/parsing (`startMatch` awaits `loadFighters` +
   `audio.loadVoices`, `js/main.js:201-268`), asset-duration-dependent `fightFrame` (N2), user
   `localStorage` settings, rAF timing (soak.js works around with sync stepping, but assets remain).
3. **Speed**: Node does 5400 frames in 2.6 s (measured); browser probes wait 15–90 s for load/phase
   (`probe_chip.js` wait patterns).
4. **No sim-fidelity gain**: identical sim modules; browser adds presentation only (§8).
5. **Capture cost**: CDP round-trips vs in-process object capture → JSONL.

**Retained browser uses**: (a) per-wave visual parity screenshots (ADR-002 review); (b) an optional
one-off **cross-check** that the Node stubs don't diverge from the real game: run soak.js-style
CPU-vs-CPU in the browser with the same seed, force `settings.shake = true`, dump the same
per-fighter snapshots + event sequence, and diff against the Node trace **from `phase === 'fight'`**
(pf-aligned at 100, `js/game.js:106`). A mismatch means a stub leaked into sim behavior → fix the
harness, never the trace.

## 11. Initial case set (coverage-targeted)

- **Core**: roster-adjacent pairs (soak.js pattern: `ROSTER[i]` vs `ROSTER[i+1]`, `js/roster.js`),
  seeds {42, 43, 1234}, `difficulty 4`, `cpu {1:true,2:true}`, `rounds 2`, `timer 60`, frames cap
  5400 or run-to-`over`.
- **rng-site coverage** (each case must push `rngCalls` past the site's first draw):
  - puff `js/game.js:596` — a poison-projectile fighter: poison effects at `js/roster.js:135`
    (melee), `:173` (arc `pouch` proj), `:315` (`blood` proj);
  - disarm pushback `:475` — weapon-bearing fighters (`js/roster.js:21,44,64,84,105,125,145,165`);
  - super flash `:545` (`cutIn`) + freeze — rage-gated; the measured 5400-frame run at difficulty 4
    produced `super`×3, so CPU-vs-CPU at d4 reaches it naturally;
  - evade-buff roll `:350`; shake draws `:706` — any heavy hit with `settings.shake=true`.
- **Modes**: `training` (timer skip, `js/game.js:110`), `rounds 1`, `timer 0` (no clock decrement).
- **Scripted-human cases for U1**: `--script` JSONL of per-frame key states driving the real
  `Input`/`CommandReader` (`evade-gameplay.mjs` pattern: `input.keys.add(key)` + `poll`).
- **Error paths**: unknown fighter id, missing `--seed` → defined exit code + error JSON.
- **Validation hooks**: `rngCalls` strictly non-decreasing and identical across runs; per-frame
  `rngCalls` diff = first-divergence localizer.

## 12. Implementation plan

1. Promote the validated probe: `rust/tools/stubs/live-fighter.mjs` + `rust/tools/record-sim.mjs`
   (from `scratch/rh-probe/`, §2) with the §5 CLI contract + §11 cases.
2. Write `rust/app-cases/inputs.jsonl` (§11).
3. `rust-anything app record . --inputs rust/app-cases/inputs.jsonl --float-tolerance 1e-9
   --no-traps --timeout 120 -- node rust/tools/record-sim.mjs` → trycmd files in `rust/app-cases/`.
4. `rust-anything app replay` → must be 100%; then `app front-door` / per-unit `app wire`.
5. Node floor: ≥22 (`registerHooks`; host has v26.13.0). Windows: pass native paths to node
   (MSYS `/c/...` paths break — hit during validation, T14).
6. Add the stub-surface CI check (T1 mitigation): grep `this\.(hud|fx|audio|input|scene|camera)\.[a-zA-Z]+`
   over the sim modules and diff against the harness's stub key sets.

## 13. Traps (numbered; each cited)

- **T1 — The stub surface is exhaustive, and bigger than `game.js` alone.** First long run crashed
  at `js/game.js:545` (`hud.cutIn`) on the first super; `js/fighter.js` adds `fx.breath`,
  `fx.healNumbers`, `fx.notes`, `fx.quake` (`js/fighter.js:295` etc.) + `game.audio.sfx/voice`
  (`js/fighter.js:129,253,347,356,375,378`). Use the §4 table or a Proxy with explicit exceptions;
  add the §12.6 CI check. Short smoke runs won't catch missing methods (no super in 300 frames).
- **T2 — Do NOT bypass the `Match` constructor.** The `Object.create(Match.prototype)` pattern
  (`evade-gameplay.mjs:24-25`) predates U0 and leaves `m.rng` undefined; it survives only because
  those tests never reach an rng site (`js/game.js:350` short-circuits on `def.buff('evade')`).
  Full-match recording must build `rng` — real ctor, or manually `m.rng = new Rng(seed)` **before**
  constructing `AI`s (AI reads `match.rng` in its ctor, `js/ai.js:18`).
- **T3 — Do NOT stub `render()` to a no-op.** `js/game.js:706` consumes 2 shared-stream draws per
  frame while `shakeT > 0`; a no-op render silently shifts every subsequent draw (AI decisions,
  evade rolls, quotes). Real `render()` is safe headless (guards cited in §5). If a future unit ever
  needs render-free stepping, the shake draws must be mirrored explicitly — not skipped.
- **T4 — A flat quiet-Proxy breaks on nested access.** `this.fx.norm.emit(...)` (`js/game.js:596`):
  `new Proxy({}, {get: () => () => {}})` returns a function for `.norm`, then `.emit` on that
  function is `undefined` → TypeError. Use explicit stub objects (§4) or a nested callable Proxy.
- **T5 — Mesh-returning stubs need shape.** `projectileMesh`/`dropWeapon`/sprite `projectile`/
  `dropped` must return `{position:{set}, rotation:{z}, scale:{x}, userData:{}}` — consumers cited
  in §4. Returning `undefined` (what a no-op Proxy call yields) crashes `js/game.js:571-575,594`.
- **T6 — `hud.cutFighter` must be `null`.** A truthy stub triggers the freeze close-up branch
  (`js/game.js:698-703`); harmless for sim state but pollutes camera semantics and hides bugs.
- **T7 — `settings.shake` is stream-affecting.** `js/game.js:652` gates `shakeT`; `:706` draws
  follow. Pin explicitly even though `localStorage`-null yields the same default (`js/settings.js:4`).
- **T8 — `audio.voice()`'s return value feeds frame timing.** `js/game.js:48` `?? 0`; the real value
  is asset-duration + real-time dependent (`js/audio.js` `voice()`). Pin to `undefined`; N2.
- **T9 — The `three` hook must resolve to a working module, before any `js/game.js` import.** The
  anim modules construct `Vector3`/`Quaternion`/`Matrix4` at module scope (`js/anim/opponent-gaze.js:4-6`,
  `standing-back.js:5-6`, `sachiko-equipped-stance.js:15-18`, `yasurugi-chest-cap.js:18`). Use
  `vendor/three.module.js` (`evade-gameplay.mjs:10-13` pattern). `js/game.js` itself never calls
  `THREE.` (0 uses) — the dependency is the anim modules'.
- **T10 — `input.rumble` is called by the sim.** `js/game.js:447` (rage) and hit paths; even a
  CPU-vs-CPU stub input needs `rumble()`.
- **T11 — `Math.hypot` is not bit-exact cross-language.** `js/game.js:612` (shout range). ADR-002's
  1e-9 tolerance absorbs it; bit-exactness is reserved for the integer-only rng layer
  (`rust/crates/sim/src/rng.rs`).
- **T12 — `app record` runs each case twice.** Seeded determinism must be byte-stable (validated
  §2); any noise = U0 regression → fix before recording. Never silently accept noise (kit rule).
- **T13 — Trace size.** ~1.4 KB/frame measured; 5400 frames ≈ 7.6 MB/case. Gate cases: run-to-over
  or ≤1800 frames; long soaks as sha256 + final-state summaries outside `rust/app-cases/`. `\n`
  line endings for diff stability.
- **T14 — Environment.** Node ≥22 (`registerHooks`); on Windows pass native paths to node (MSYS
  `/c/...` breaks — hit during validation); never import `js/main.js` from the harness (pulls the
  full renderer/ui/audio DOM graph); run from the repo root (relative specifiers in hooks).
