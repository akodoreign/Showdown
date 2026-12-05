# input-motion-clip.md — INPUT pipeline + MOTION-CLIP system: current behavior and Rust port options

Status: RESEARCH COMPLETE (2026-12-05). Covers MAP.md unit **U6 (input)** and the clip side of
**U3 (anim)**. Primary sources only; every crate/tool claim carries a URL. In-repo behavior is
cited `file:line`. No builds were run.

Decision in one line: **port `js/input.js` by hand onto winit `PhysicalKey`/`KeyCode` + `gilrs`,
inside the existing fixed-step accumulator; keep the `showdown.native-motion.v1` JSON clip format
and write a ~200-line Rust keyframe sampler on `glam` (slerp for quats, lerp for vecs), plus a
1:1 port of the legacy 59-byte direction bank. No animation-mixer crate, no Bevy, no glTF for
clips.** Retargeting stays offline (the per-fighter baked JSON *is* the retarget); runtime is
uniform scale + root-travel consumption + foot-contact grounding. A binary clip format is a
legitimate post-gate upgrade (ADR-009), not a parity prerequisite.

---

## 1. Current behavior (JS, mapped)

### 1.1 Input pipeline

**Device layer — `js/input.js` (`Input` class).**
- Keyboard: `keydown`/`keyup` listeners add/remove `e.code` strings in a `Set`
  (`js/input.js:49-54`); `e.repeat` is ignored (`:50`); arrows/space `preventDefault` (`:52`);
  window `blur` clears the whole set (`:55`).
- Gamepad: W3C **standard mapping** indices (`js/input.js:13-16` — Xbox/PS face buttons 0-3,
  shoulders/triggers 4-7, View/Menu 8-9, stick clicks 10-11, D-pad 12-15; the spec itself:
  https://www.w3.org/TR/gamepad/ ). `navigator.getGamepads()` polled per tick (`:65`).
  `gamepadconnected` auto-assigns a pad to player 1 or 2 (`:56-62`); ownership persisted in
  `localStorage rs_padowner` (`:45`). Pad family (ps vs xbox) is detected from the id string and
  used **for labels only**, never for gameplay (`:23-27`).
- Keymap: per-player `DEFAULT_KEYS` of `e.code` → action (`js/input.js:6-11`), user-customizable
  via `rs_keys` (`:36-40`). Pad presets modern/classic/custom (`:15-16`, `:70-79`) persisted in
  `rs_pad`/`rs_pad_preset`. Heavy-kick rebinding has explicit collision rules (`:89-117`).
  Per ADR-006 these localStorage keys become fresh JSON saves under the appdata dir in Rust.
- `poll()` (`js/input.js:119-149`) builds a per-player raw snapshot: `depth` from KeyR/KeyF **or**
  right-stick Y (`axes[3]`, 0.22 deadzone + rescale, `:133`); up/down/left/right from keys **or**
  left stick (±0.5) **or** D-pad buttons 12-15 (`:135-136`); face buttons A/B/C/D via the pad map
  (`:137`); `CD` chord (RT, button 7) sets C+D together (`:138`); HK, evade, start, back,
  costume (KeyQ / BracketRight / R3=11, `:129`,`:143`); `hkPressed` edge flag carried in the raw
  snapshot for legacy readers (`:146`). Edge detection is `pressed = cur && !prev` over two
  snapshots (`:150-151`). Rumble via `vibrationActuator` dual-rumble (`:171-174`).
- Menu nav merges both players (`menu()`/`menuFor()`, `:153-170`).

**Sampling cadence — `js/main.js:77-84`.** The rAF loop is a fixed-step accumulator:
`while (acc >= 1/60) { acc -= 1/60; input.poll(); tick(); }`. So **input is sampled exactly once
per 60 Hz sim tick**, from the same device snapshot; if the accumulator runs several ticks in one
frame, `poll()` re-reads an unchanged key Set and `prev==cur`, i.e. **button edges fire only on
the first tick of a frame**. The Rust port must reproduce this per-tick snapshot/edge semantics
(exactly — it is sim-affecting under ADR-002).

**Facing-relative intent — `CommandReader` (`js/input.js:187-231`).** Pure logic (confirmed pure
and headless-runnable in `rust/research/record-harness.md` §3). Per tick, `read(raw, pressed,
facing)` (`:190-222`):
- `x = (right-left) * facing`, `y = up?1:down?-1:0`, numpad `dir = 5 + x + y*3` **relative to
  facing** (`:192-195`) — this is the facing-relative computation game.js/ai.js consume.
- Direction history: 32 entries of `[dir, frame]` pushed on change (`:196`).
- Lenient motion matching over a **24-frame window** (`:216`, `match()` `:223-231`) against
  `MOTIONS` (`:181-186`): `623` accepts 6-2-3 *and* 6-1-3 slips; `236` accepts 1236/2369; `214`;
  `22` charge (double-tap down). A match consumes the history.
- Dash: double-tap forward/back within **14 frames** (`:199-203`).
- Taunt: fresh A+B edges on a neutral stick (`:206-210`). Super request: C+D chord (`:213`).
  Button priority C>B>A>D with strength map (`:214-215`); HK is a separate normal that does not
  consume stored motions (`:217-220`).

**Consumers — `js/game.js`.** `readHumans()` (`:183-193`) calls `readers[i].read(inp.cur[p],
pressed, f.facing)` each tick; intents feed `f.update(intent, opp)` or `ai.think()` (`:113-121`).
During hitstop/freeze, buttons are **still sampled** and buffered (`:78-93`, comment at `:78-79`:
"a motion or a press made during the freeze is kept in the fighter's buffer and comes out on the
first frame they can act"). Readers are reset per round (`:315`). The training dummy synthesizes a
raw pad state and runs it through the **same** side-2 reader so it gets facing-relative intent
(`dummyIntent()`, `:195-213`).

**Buffering — `js/fighter.js`.** `sampleButtons` (`:90-100`) stores `{...intent, t}` with
**t = 8 ticks (10 while frozen)** (`:99`) and tags a "rising B" edge for jump-cancel timing
(`riseTicks`, 6-frame window, `:94-98`). The buffer decrements each tick (`:115`) and is consumed
as `want = it.btn ? it : this.buffer` for normals/specials/supers (`:210-225`, `:361-368`). This is
a **plain input buffer, not rollback** — there is no netplay/replay-sync layer; determinism comes
from the seeded PRNG (ADR-007) + fixed-step sampling.

**Glossary naming** (`rust/GLOSSARY.md:27`): input intent → Rust `Intent`, `CommandReader`.

### 1.2 Motion-clip system

There are **two clip banks**, both consumed by `js/anim/humanoid-playback.js`:

**Bank A — native motion pack (`js/anim/local-motions-pack/`, the primary system).**
- 68 clip folders, **1005 per-fighter JSON records** (git-tracked; 632 MB on disk), +
  `manifest.json` (68 entries: `id/name/group/duration/folder/role/aliases/casting/previewActors`
  and optional `support`, `gameplay`). Licensing record: `CREDITS.md:35-44` (66 Mixamo sets
  © Adobe, 2 Human Basic Motions FREE clips); bundled in commit `442fd7f`.
- Per-record schema `showdown.native-motion.v1` (`js/anim/native-motion.js:8`), e.g.
  `2hand-idle/natsuko.json`: `format`, `source{filename,sha256,action,nativeFPS,sourceFrames}`,
  `targetSha256` (the fighter GLB's sha256 — clips are **invalidated** if the model changes,
  checked against `art/True3d/roster-receipt.json`, `js/anim/local-motions.js:54-64`),
  `bindLegLength`, `clip` = **Three.js `AnimationClip` JSON** (`{name, duration, tracks[]}` with
  `tracks[] = {name:"Bone.quaternion"|"Bone.position", type, times[], values[]}` — 63 tracks for
  the sample: 62 quaternion + `Hips.position`; bone names are the Mixamo humanoid set incl.
  fingers), plus side-car arrays `times[]`, `rootTravel[]` (per-frame pelvis offset), and
  `feet{Left,Right}{contact[], elevatedSupport[], ankle[], toe[], clearance[]}` (per-frame foot
  contact data for grounding).
- Loading: `localMotions()` fetches the manifest (`js/anim/local-motions.js:9-14`);
  `nativeRecord(entry, fighter)` fetches `<folder>/<fighter>.json`, verifies `targetSha256`, and
  keeps an **LRU of 32** records so browsing hundreds of clips doesn't retain the library
  (`:50-72`). `motionAvailable()` gates a clip per fighter via `previewActors` + `casting`
  (generic/male/female, `:16-38`).
- Sampling — `bindNativeMotion` (`js/anim/native-motion.js:7-45`): parses the clip with
  `THREE.AnimationClip.parse` (`:12`), computes a **uniform retarget scale**
  `scale = (‖LeftLeg.position‖ + ‖LeftFoot.position‖) / record.bindLegLength` (`:9-11`), consumes
  `rootTravel` from `Hips.position` (unless `travel`) and multiplies by `scale` (`:15-21`),
  optionally filters to upper-body tracks (`:22`), then builds one **interpolant per track**
  (`track.createInterpolant()`, `:25-31`). `sample(seconds)` clamps to `[0, duration]` and writes
  `interpolant.evaluate(t)` straight into each bone's `position`/`quaternion`/`scale`
  (`:35-39`); `dispose()` restores the original transforms (`:41-44`).
- **The game never uses `AnimationMixer`/`clipAction`** (grep-verified: zero hits in `js/`). It
  uses raw `AnimationClip.parse` + interpolants + manual blending. Quaternion tracks interpolate
  with `QuaternionLinearInterpolant` → `Quaternion.slerpFlat` (`vendor/three.module.js:42639-42663`,
  `:3228`; three r160, `:6`); vector tracks with component-wise `LinearInterpolant` lerp
  (`vendor/three.module.js:42103-42133`). `AnimationClip.parse` scales times by `1/(fps||1)`
  (`vendor/three.module.js:42726-42743`) — our records carry no `fps`, so times are already
  seconds. **Additive blending is not used** for clips (`AdditiveAnimationBlendMode` exists in
  three but has zero hits in `js/`; the `AdditiveBlending` hits are particle materials in
  `js/arena.js:145-147`, `js/fx.js:48`). Blending is manual: save base node transforms, sample the
  clip, then `node.quaternion.slerp(saved, 1-weight)` with smoothstep envelopes
  (`js/anim/humanoid-playback.js:766-770`, `:806-812`).
- Grounding — `nativePose` (`js/anim/local-motions.js:75-123`): probes foot vertices via
  `skinWeight`/`skinIndex` (`:84-93`), and at sample time lifts/lowers the root so the lowest
  contact point meets the floor, using `record.feet.contact`/`elevatedSupport` to decide planted
  vs raised (`:107-118`). The live model is yawed **1.02 rad** toward the camera (`:104`; also
  `js/anim/animator.js:18-19`).
- Playback orchestration — `combatPlayback` (`js/anim/humanoid-playback.js:606+`): round poses
  (KO/victory/intro/reactions) by `role` (`:683-730`), gameplay move poses retimed from the move
  clock onto clip seconds via `gameplay{start,event,end[,secondEvent,leadIn,startupOnly]}`
  (`:946-967`), upper-body-only clips for standing states, plus per-fighter fit corrections
  (yasurugi rib/neck `js/anim/native-motion.js:13-14`, sachiko rib/strike
  `js/anim/humanoid-playback.js:632-660`, chihaya defeated `js/anim/local-motions.js:78`,
  ground-KO `js/anim/ko-body-fit.js`).

**Bank B — legacy direction bank (`js/anim/humanoid-motions.json` + `.bin`).**
- 670 entries (`{id,name,group,priority,offset,count,duration}`) indexing into a 1.3 MB binary of
  **59-byte frames**: `uint32 time(ms)`, `int16 x`, `int16 y` (÷4096), then **17×3 `int8` segment
  direction vectors** (pelvis basis, chest, head, face + per-side limb directions)
  (`js/anim/humanoid-playback.js:13-30` validation, `:502-556` decode).
- `HumanoidPlayback.select()` reconstructs **absolute bone quaternions** from those directions via
  `setFromUnitVectors` against bind directions (with a moving shoulder-girdle solve, `:519-540`),
  converts to parent-relative local angles (`:542-548`); `sample()` walks a cursor, **slerps**
  between adjacent keys (`:568`), applies travel offset and ground stabilization (`:570-590`). The
  legacy bank yaw is **0.72 rad** (`:566`) — different from the native pack's 1.02.
- Used for grounded/air kicks (ids 422/468/103/213/215), backstep, evasion, and impact recovery
  (`js/anim/humanoid-playback.js:44-48`, `:786-830`; `js/anim/evasion-pose.js`,
  `js/anim/four-kicks.js`, `js/anim/impact-recovery.js`).

**Retargeting today.** Retarget is **offline, per fighter**: each clip is baked into a
per-fighter JSON validated by `targetSha256` against that fighter's GLB. Runtime does *not* run a
skeletal-retarget algorithm — it applies (1) uniform scale from the bind-leg-length ratio,
(2) root-travel consumption/scaling, (3) foot-contact grounding, (4) per-fighter fit corrections.
The bake pipeline itself is **not in this repo** (no script under `tools/` writes
`showdown.native-motion.v1`; the pack was committed wholesale with its licensing record) — see
Open questions.

**Procedural layer (context for U3).** `js/anim/animator.js` turns engine state into a pose
vector (`raw()` state switch `:389-447`; crossfade `:499-512`; head-lag spring `:518-525`),
blended field-wise by `js/anim/pose-math.js` (`lerp/add/set/sane`), then
`js/fighter-pose.js:147 retarget()` maps it onto each live body. Motion clips **layer over** this
procedural base (save → sample → weight-blend), they do not replace it.

---

## 2. Options with pros/cons

### 2.1 Keyboard input (U6)

**winit 0.30.13** (latest stable, updated 2026-10-24 — https://crates.io/crates/winit) is the
ADR-001 windowing choice and already in the plan.
- `WindowEvent::KeyboardInput { event: KeyEvent }`; `KeyEvent` carries
  `physical_key: PhysicalKey`, `state: ElementState`, and `repeat: bool`
  (https://docs.rs/winit/0.30.13/winit/event/struct.KeyEvent.html). `repeat` maps 1:1 to the JS
  `e.repeat` guard (`js/input.js:50`).
- `PhysicalKey::Code(KeyCode) | Unidentified(NativeKeyCode)`
  (https://docs.rs/winit/0.30.13/winit/keyboard/enum.PhysicalKey.html). **`KeyCode` "mostly
  conforms to the UI Events Specification's KeyboardEvent.code"**
  (https://docs.rs/winit/latest/winit/keyboard/enum.KeyCode.html) — the *same* namespace as the
  JS `e.code` strings in `DEFAULT_KEYS`. Every action key in `js/input.js:6-11` (KeyW/R/F/S/A/D,
  KeyI/H/J/K/L/U, Semicolon, Comma, Period, Slash, ShiftRight, BracketRight, Numpad0-9,
  NumpadEnter, Escape, Enter, Backspace, arrows) has a direct `KeyCode` variant. **The keymap
  ports 1:1 with no translation table.**
- `WindowEvent::Focused(bool)` (https://docs.rs/winit/0.30.13/winit/event/enum.WindowEvent.html)
  replaces the JS `blur` → clear-keys handler (`js/input.js:55`).
- ⚠ Parity trap: winit documents that **on Windows, Shift overrides NumLock and the OS sends fake
  numpad key events not marked synthetic**
  (https://docs.rs/crate/winit/0.30.13/source/src/event.rs). Player 2's default map is numpad-heavy
  (`js/input.js:9-10`), so numpad bindings need a deliberate policy (see Open questions).

**Alternatives considered:** `winit-input-map` 0.6.2 (action-map over winit+gilrs, 592 SLoC,
16K downloads — https://crates.io/crates/winit-input-map) and `leafwing-input-manager` 0.22
(Bevy-only — https://crates.io/crates/leafwing-input-manager). Both add an action-abstraction layer
the game does not have: `js/input.js` is a tiny, pure, parity-critical module whose exact
snapshot/edge/buffer semantics *are* the spec. A generic map crate buys nothing and risks semantic
drift. **Reject for U6**; keep the hand port.

### 2.2 Gamepad input (U6)

**`gilrs` 0.11.2** (published 2026-05-30, ~10.9M downloads — https://crates.io/crates/gilrs) is
the mature cross-platform choice:
- Platforms/features (https://docs.rs/gilrs/0.11.2/gilrs/): Linux/BSD evdev ✓ input/hotplug/FF;
  Windows ✓✓✓ (defaults to Windows.Gaming.Input, `xinput` feature optional); **macOS ✓✓ but no
  force feedback (✕)**; wasm ✓✓. Satisfies ADR-005's three targets.
- **SDL-compatible controller mappings** incl. `SDL_GAMECONTROLLERCONFIG` (what Steam uses) →
  unified named layout (https://docs.rs/gilrs/0.11.2/gilrs/). Named `Button` variants
  (South/East/West/North/C/Z/triggers/Select/Start/Mode/LeftThumb/RightThumb/DPad*,
  https://docs.rs/gilrs/0.11.2/gilrs/ev/enum.Button.html) and `Axis` (LeftStickX/Y, RightStickX/Y,
  LeftZ/RightZ, DPadX/Y, https://docs.rs/gilrs/0.11.2/gilrs/ev/enum.Axis.html) map cleanly onto the
  game's A/B/C/D + stick/d-pad actions; the W3C-index `CLASSIC_PAD`/`DEFAULT_PAD` tables
  (`js/input.js:15-16`) become a named-button table (standard mapping: 0-3 = S/E/W/N, 4-7 =
  LB/RB/LT/RT, 8-9 = View/Menu, 10-11 = stick clicks, 12-15 = D-pad — https://www.w3.org/TR/gamepad/).
- **Cached-state polling** (`gamepad.is_pressed(btn)` / `gamepad.value(axis)`,
  https://docs.rs/gilrs/0.11.2/gilrs/struct.Gamepad.html) mirrors the JS
  `navigator.getGamepads()`-per-tick poll exactly; events via `next_event()` for hotplug/ownership.
- **Force feedback**: `gilrs::ff` module (`EffectBuilder`, `BaseEffect`, `Ticks::from_ms`,
  `Gamepad::is_ff_supported` — https://docs.rs/gilrs/0.11.2/gilrs/ff/index.html) covers the JS
  `vibrationActuator` dual-rumble (`js/input.js:171-174`), minus macOS (JS rumble is already
  best-effort/try-catch there).
- Caveats: Windows.WGI "requires an in-focus window to receive events" (fine for a game; `xinput`
  feature is the fallback) — https://docs.rs/gilrs/0.11.2/gilrs/.

**`enum-input-map`: does not exist on crates.io.** Verified 2026-12-05 via the crates.io API
(https://crates.io/api/v1/crates/enum-input-map → `crate 'enum-input-map' does not exist`; also
checked `enum_input_map`, `input-map`, `gamepad-input`, `egltf` — all absent). The task brief
listed it as an option; it is not a real crate and cannot be evaluated. Other small options:
`gamepads` 0.1.7 (18.9K downloads, last updated 2025-02 — https://crates.io/crates/gamepads),
`control-scheme`, `x-controller` — all tiny/young vs gilrs' 10.9M downloads and 10-year history.
**Recommendation: `gilrs`.** It is the only option that is mature, cross-platform (Win/Linux/
macOS), mapping-normalized, and force-feedback capable — i.e. it covers everything `js/input.js`
does today on all three ADR-005 targets.

### 2.3 Input buffering / deterministic sampling (U6)

No crate is appropriate: the required semantics are small, exact, and already specified by the JS.
- **Fixed-step sampling**: reproduce `js/main.js:77-84` — a `1/60` accumulator that calls
  `input.poll()` once per tick *inside* the loop, from the same device snapshot. winit delivers
  events between ticks (like browser DOM events between rAFs), so per-tick snapshot semantics
  match; edges come from `prev/cur` tick snapshots (`js/input.js:150-151`), **not** from event
  arrival.
- **Buffering**: port `CommandReader` (history 32, motion window 24, dash window 14, lenient
  MOTIONS) and `fighter.sampleButtons` (t=8/10, rising-B tag) as pure structs. They are already
  pure and headless-proven (`rust/research/record-harness.md` §3), so they port to
  `rokugan-sim` directly with no winit dependency.
- **Rollback-free determinism**: there is no netplay; determinism = seeded PRNG (ADR-007, U0 done)
  + fixed-step input sampling. For record/replay parity, capture the **per-tick raw input snapshot
  (or the derived `Intent`)** in the trace, not the event stream — event arrival timing is not
  deterministic across substrates, tick-indexed intent is.

### 2.4 Motion clips in Rust (U3)

**(a) Keep the JSON clip format + hand-written Rust sampler — RECOMMENDED.**
- The format is simple and already git-tracked: `AnimationClip`-style `tracks[{name,type,times,
  values}]` + side-car `times/rootTravel/feet/bindLegLength/targetSha256`. Parse with `serde_json`
  (already used in the workspace; note U0's finding that `serde_json`'s float parse is not
  correctly rounded — 1-ulp, `rust/MAP.md` session log 07:15 — irrelevant for animation values,
  which are visual-only under ADR-002, but worth a comment).
- Sampler: binary/linear search over `times[]`, component-wise **lerp** for `vector` tracks,
  **slerp** for `quaternion` tracks — exactly `LinearInterpolant` / `QuaternionLinearInterpolant`
  (`vendor/three.module.js:42103-42133`, `:42639-42663`). ~200 lines.
- Math: **`glam` 0.34.3** (211M downloads, updated 2026-11-08 — https://crates.io/crates/glam).
  `Quat::slerp` performs shortest-path slerp with the `dot<0` negate-end correction
  (source `glam-0.34.3/src/f32/coresimd/quat.rs:695-707`, fetched from the crates.io download),
  matching three's `Quaternion.slerpFlat` semantics. `Vec3::lerp` covers vector tracks.
- Pros: zero asset-pipeline change; JS stays the oracle on identical data; parity gate compares
  like-for-like. Cons: 632 MB pack on disk (lazy-loaded, LRU-32, so runtime cost is bounded);
  JSON parse cost per record (one-time per clip+fighter).

**(b) Convert clips to a binary format — post-gate upgrade (ADR-009), not a prerequisite.**
- Precedent already in-repo: the legacy bank is a compact 59-byte-frame binary
  (`js/anim/humanoid-motions.bin`). A converter (Node or Rust) emitting f32 tracks + a sha256
  manifest could shrink the pack and speed load.
- Cons: new tooling, asset regeneration, and **drift risk** — if Rust loads converted assets while
  JS (the oracle) loads JSON, any conversion bug surfaces only as a visual diff. ADR-009 explicitly
  lands upgrades *after* a unit's parity gate passes. Defer.

**(c) Existing Rust clip/animation crates — none fit; concepts only.**
- `gltf` 1.4.1 (last updated 2024-05-10, 13M downloads — https://crates.io/crates/gltf;
  `Animation`/channels/samplers — https://docs.rs/gltf/1.4.1/gltf/struct.Animation.html) loads
  **glTF** animations. Our clips are not glTF and the fighter GLBs are a U4/renderer concern
  (`rust/research/renderer-wgpu.md`), not a clip concern. Wrong tool.
- `bevy_animation` 0.20.1 (6.6M downloads, updated 2026-10-28 — https://crates.io/crates/bevy_animation)
  pulls ~20 `bevy_*` crates (bevy_app/ecs/asset/reflect/... — verified via the crates.io
  dependencies API). Unusable in a custom winit+wgpu stack (ADR-001). Its **concepts** are worth
  copying: the `Animatable` trait (`Quat::interpolate` = slerp, `Vec3` = lerp —
  https://docs.rs/bevy_animation/latest/bevy_animation/animatable/trait.Animatable.html) and
  `gltf_curves` (normalized quaternion sampling, cubic curves) validate the sampler design.
- `keyframe` 1.1.1 (stale since 2022-07 — https://crates.io/crates/keyframe): simple, unmaintained.
- `egltf`: **does not exist on crates.io** (verified 2026-12-05).
- **Three.js `AnimationMixer` semantics**: the game does not use the mixer at all (grep-verified
  zero `AnimationMixer`/`clipAction` hits in `js/`; mixer docs for reference:
  https://threejs.org/docs/pages/AnimationMixer.html,
  https://threejs.org/docs/pages/AnimationAction.html,
  https://threejs.org/docs/pages/AnimationClip.html). What it *does* use is raw interpolant
  sampling + manual weight blending, so **no mixer/additive-blend semantics need porting** — only
  keyframe sampling (lerp/slerp) and the save→sample→`slerp(saved, 1-weight)` blend
  (`js/anim/humanoid-playback.js:766-770`). This substantially shrinks U3's animation surface.

### 2.5 Retargeting (U3)

- **Keep the offline per-fighter bake.** The 1005 per-fighter JSONs *are* the retarget product;
  `targetSha256` binds each record to its fighter GLB (`js/anim/local-motions.js:54-64`). A
  runtime skeletal-retarget algorithm would change behavior and break parity — rejected.
- **Port the runtime math 1:1** (pure, ~50 lines): uniform scale from the bind-leg-length ratio
  (`js/anim/native-motion.js:9-11`), root-travel consumption × scale (`:15-21`), upper-body track
  filter (`:22`), foot-contact grounding from `record.feet` + skin-weight probes
  (`js/anim/local-motions.js:84-118`), and the per-fighter fit corrections as they are claimed
  (yasurugi rib/neck, sachiko, chihaya, ground-KO).
- **Legacy direction bank**: port the 59-byte decoder + `setFromUnitVectors`-based quaternion
  reconstruction + slerp sampling (`js/anim/humanoid-playback.js:502-590`) as-is; it is still
  load-bearing for kicks/evasion/impact.
- **ADR-009 upgrade opportunity (post-gate)**: the two banks overlap in purpose; unifying the
  legacy direction bank into the native format (or vice-versa) would remove a parallel sampling
  path. That is an asset-pipeline change → after U3's parity gate, with user sign-off if it
  touches player-facing behavior.

---

## 3. Recommendation

1. **U6 input**: hand-port `js/input.js` onto **winit 0.30.13** (`PhysicalKey::Code(KeyCode)` for
   the keymap — 1:1 with `e.code`; `WindowEvent::Focused` for blur-clear) + **`gilrs` 0.11.2**
   (named buttons/axes, cached-state per-tick poll, `ff` rumble). Keep `CommandReader` and the
   `fighter` input buffer as pure sim structs. Sample input **once per fixed 1/60 tick inside the
   accumulator** (`js/main.js:77-84` semantics), edges from prev/cur snapshots. Reject
   action-map crates (semantic drift) and note `enum-input-map` does not exist.
2. **U3 anim**: keep the **`showdown.native-motion.v1` JSON** format; write a **hand-rolled
   keyframe sampler on `glam`** (lerp vectors, `Quat::slerp` quats) reproducing three's
   `LinearInterpolant`/`QuaternionLinearInterpolant`; port the runtime retarget math (scale +
   root-travel + grounding + per-fighter fits) and the **legacy 59-byte direction bank** decoder.
   Do **not** adopt a mixer/Bevy/glTF crate — the game bypasses `AnimationMixer` entirely.
3. **Upgrades (ADR-009, after the parity gate)**: binary clip conversion to shrink the 632 MB
   pack; unify the two clip banks. Both are asset-pipeline changes requiring the gate to pass first.

## 4. Open questions

- **Where is the motion-pack bake pipeline?** No script in `tools/` writes
  `showdown.native-motion.v1`; the pack was committed wholesale (`442fd7f`) with source FBX names
  but no source files. If fighter GLBs change, `targetSha256` invalidates every clip — who/what
  re-bakes, and does that tool need a Rust home?
- **NumLock/Shift numpad parity on Windows**: winit documents fake numpad key events when Shift
  overrides NumLock (https://docs.rs/crate/winit/0.30.13/source/src/event.rs). Player 2's default
  map is numpad-heavy (`js/input.js:9-10`). Policy decision: accept winit's behavior, or map P2 to
  non-numpad alternatives? (Browser `e.code` behavior under NumLock-off was not verified here.)
- **serde_json 1-ulp float parsing** (U0 finding, `rust/MAP.md` 07:15): acceptable for clip values
  (visual-only, ADR-002), but if a U3 gate ever diffs sampled bone transforms at 1e-9, a custom
  parser or `str::parse` path is needed. Confirm the gate's tolerance before choosing.
- **macOS force feedback**: gilrs has no FF on macOS (✕ — https://docs.rs/gilrs/0.11.2/gilrs/).
  JS rumble is already best-effort; confirm rumble is treated as cosmetic (not parity-gated).
- **Legacy-bank yaw (0.72 rad) vs native-pack yaw (1.02 rad)** (`js/anim/humanoid-playback.js:566`
  vs `js/anim/local-motions.js:104`): two different model yaws coexist. Confirm both are intended
  and port each faithfully (do not unify before the gate).
- **gilrs button naming vs W3C indices**: gilrs uses SDL button codes (South=1, East=2, …), not
  W3C indices (0-3 = S/E/W/N). The `CLASSIC_PAD`/`DEFAULT_PAD`/`CD` chord tables need an explicit
  W3C-index → gilrs-button translation layer; verify the `CD` (RT) chord and R3-costume (11) map
  correctly under SDL mappings.

## 5. Sources

**In-repo (primary):** `js/input.js`, `js/main.js`, `js/game.js`, `js/fighter.js`, `js/ai.js`,
`js/anim/native-motion.js`, `js/anim/local-motions.js`, `js/anim/humanoid-playback.js`,
`js/anim/animator.js`, `js/anim/pose-math.js`, `js/fighter-pose.js`,
`js/anim/local-motions-pack/manifest.json` + sample records, `js/anim/humanoid-motions.{json,bin}`,
`vendor/three.module.js` (r160), `CREDITS.md`, `rust/MAP.md`, `rust/DECISIONS.md`,
`rust/GLOSSARY.md`, `rust/research/record-harness.md`.

**External (primary — official docs / crate registries / specs):**
- winit 0.30.13 — https://crates.io/crates/winit ;
  https://docs.rs/winit/0.30.13/winit/event/struct.KeyEvent.html ;
  https://docs.rs/winit/0.30.13/winit/keyboard/enum.PhysicalKey.html ;
  https://docs.rs/winit/latest/winit/keyboard/enum.KeyCode.html ;
  https://docs.rs/winit/0.30.13/winit/event/enum.WindowEvent.html ;
  https://docs.rs/crate/winit/0.30.13/source/src/event.rs (Windows NumLock note)
- gilrs 0.11.2 — https://crates.io/crates/gilrs ;
  https://docs.rs/gilrs/0.11.2/gilrs/ ;
  https://docs.rs/gilrs/0.11.2/gilrs/ev/enum.Button.html ;
  https://docs.rs/gilrs/0.11.2/gilrs/ev/enum.Axis.html ;
  https://docs.rs/gilrs/0.11.2/gilrs/struct.Gamepad.html ;
  https://docs.rs/gilrs/0.11.2/gilrs/ff/index.html
- glam 0.34.3 — https://crates.io/crates/glam ; source `src/f32/coresimd/quat.rs` (`Quat::slerp`,
  shortest-path + dot<0 correction) via crates.io download
- bevy_animation 0.20.1 — https://crates.io/crates/bevy_animation ;
  https://docs.rs/bevy_animation/latest/bevy_animation/animatable/trait.Animatable.html ;
  dependencies via https://crates.io/api/v1/crates/bevy_animation/0.20.1/dependencies
- gltf 1.4.1 — https://crates.io/crates/gltf ;
  https://docs.rs/gltf/1.4.1/gltf/struct.Animation.html
- keyframe 1.1.1 — https://crates.io/crates/keyframe
- winit-input-map 0.6.2 — https://crates.io/crates/winit-input-map
- leafwing-input-manager 0.22.0 — https://crates.io/crates/leafwing-input-manager
- gamepads 0.1.7 — https://crates.io/crates/gamepads
- Non-existent (verified 2026-12-05 via crates.io API): `enum-input-map`, `egltf`
- W3C Gamepad API (standard mapping) — https://www.w3.org/TR/gamepad/
- Three.js animation docs (reference; game does not use the mixer) —
  https://threejs.org/docs/pages/AnimationMixer.html ;
  https://threejs.org/docs/pages/AnimationAction.html ;
  https://threejs.org/docs/pages/AnimationClip.html
