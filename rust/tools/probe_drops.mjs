// probe_drops.mjs — U1-P9 drops parity vectors (disarm/onPickup).
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// a fighter, runs a list of match-level steps (disarm / on_pickup / the
// fighter.js:182 caller-side `disarmed = false` write) and records the
// post-step state of both fighters + Match.drops + the ordered hook call
// stream (calls cleared after placement so the stream belongs to the steps
// alone). This gates matchsim.rs Match::disarm + Match::on_pickup against the
// JS oracle. Regenerate after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_drops.mjs > rust/crates/sim/tests/drops-vectors.jsonl
//
// disarm(def) (game.js:473-481): def.disarmed = true; the drop lands at
//   x = clamp(def.x - def.facing * (2 + rng*1.5), -(STAGE_HALF-0.5), STAGE_HALF-0.5)
//   — ONE rng draw, the only rng-drawing Match method ported so far;
//   drops.push({mesh, x, z: def.z, f: def, t: 0, x0: def.x}); def.weaponDrop = d;
//   popup 'Disarmed!' 0xffe0a0. The mesh (view.dropped / fx.dropWeapon) and x0
//   (drop-arc start, read only by render :674) are render-only — the recorded
//   drops entries carry {x, z, t, f: d.f.side} (record-sim.mjs:169 schema).
//   t advances ONLY in render (:672) — the harness steps alone — so t is 0.
//   No guard inside disarm: the `!def.disarmed` check lives at the call site
//   (game.js:416, inside hit), so calling it twice pushes two records.
// onPickup(f) (game.js:482-485): removes f.weaponDrop's record (identity
//   filter), weaponDrop = null, popup 'Weapon recovered' (default 0xffffff),
//   sfx 'pickup'. scene.remove(d.mesh) is render-only. popup/sfx fire even
//   with no record (they sit outside the `if (d)`). onPickup does NOT touch
//   f.disarmed — the caller clears it (fighter.js:182) before calling. No rng.
// Neither method emits. startRound clears drops (game.js:55) — exercised by
//   the constructor, not by these steps.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'drops', p1, p2, seed,
//    setup:{fIdx, x, z, facing} | null, setup2: same | null,
//    steps:[{op:'disarm'|'on_pickup'|'clear_disarmed', f}, ...],
//    rngBefore, rngAfter,
//    post:{ a:{disarmed, weaponDrop}, b:{disarmed, weaponDrop},
//           drops:[{x, z, t, f}], calls:[[name, ...args], ...] }}
import { registerHooks } from 'node:module';

const ROOT = new URL('../../', import.meta.url);
const u = (p) => new URL(p, ROOT).href;
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n');

registerHooks({
  resolve(spec, ctx, next) {
    if (spec === 'three') return { url: u('vendor/three.module.js'), shortCircuit: true };
    if (spec.endsWith('live-fighter.js')) return { url: u('rust/tools/stubs/live-fighter.mjs'), shortCircuit: true };
    return next(spec, ctx);
  },
});
Object.defineProperty(globalThis, 'localStorage', { value: { getItem: () => null, setItem() {} }, configurable: true });
globalThis.addEventListener = () => {};

const { ROSTER } = await import(u('js/roster.js'));
const { Match } = await import(u('js/game.js'));
const { settings } = await import(u('js/settings.js'));
settings.shake = true;
settings.flash = true;

// --- ctx stubs: same surface as probe_counterstrike.mjs. disarm reaches
// fx.dropWeapon (the sprites[i].dropped fallback) and hud.popup; onPickup
// reaches scene.remove + hud.popup + audio.sfx.
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: {} });
const fx = {
  aura() {}, blood() {}, breath() {}, dressProjectile() {}, dust() {}, healNumbers() {},
  impact() {}, notes() {}, pillarMesh() {}, projTrail() {}, quake() {}, rageFlame() {},
  ring() {}, slash() {}, sparks() {}, warn() {}, norm: { emit() {} },
  projectileMesh: () => meshStub(), dropWeapon: () => meshStub(),
};
const scene = { remove() {}, add() {} };
const camera = { position: { set() {} }, lookAt() {}, setViewOffset() {}, clearViewOffset() {}, view: null, aspect: 16 / 9 };
const input = { poll() {}, rumble() {}, pressed: () => false, cur: { 1: {}, 2: {} } };

function makeCtx() {
  const calls = [];
  const audio = {
    sfx: (name) => calls.push(['sfx', name]),
    voice: (id, line, side = 0, chance = 1, index) => { calls.push(['voice', id, line, side, chance, index]); return undefined; },
    duck: (level, sec) => calls.push(['duck', level, sec]),
    playMusic() {},
  };
  const hud = {
    update() {}, announce: (t, k) => calls.push(['announce', t, k]), callout() {}, comboCount() {},
    comboEnd() {}, cutFighter: null, cutIn: (def, name) => calls.push(['cutIn', def.id, name]),
    flash: (a) => calls.push(['flash', a]),
    popup: (side, text, color) => calls.push(['popup', side, text, color]),
    stamp: (big, small) => calls.push(['stamp', big, small]),
    victory: (def, quote, perfect) => calls.push(['victory', def.id, quote, perfect]),
    victoryOff: () => calls.push(['victoryOff']),
    show() {}, wipe: () => calls.push(['wipe']),
  };
  const ctx = {
    scene, camera, fx, audio, hud, input,
    visuals: { views: [null, null], dispose() {} },
    events: (t, d) => calls.push(['emit', t, d]),
    arena: undefined,
  };
  return { ctx, calls };
}

function scenario(id, {
  p1 = 'natsuko', p2 = 'rensei', seed = 4242,
  setup = null,   // {fIdx, x, z, facing}
  setup2 = null,  // second placement (two-fighter scenarios)
  steps = [],     // [{op, f}] in order
} = {}) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  const place = (s) => {
    const f = match.f[s.fIdx];
    f.x = s.x; f.z = s.z; f.facing = s.facing;
  };
  if (setup) place(setup);
  if (setup2) place(setup2);
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to the steps alone
  for (const st of steps) {
    const f = match.f[st.f];
    if (st.op === 'disarm') match.disarm(f);
    else if (st.op === 'on_pickup') match.onPickup(f);
    // Mirrors the fighter.js:182 caller-side write that precedes onPickup in
    // the real game (fighter.update clears disarmed, THEN calls onPickup).
    else if (st.op === 'clear_disarmed') f.disarmed = false;
    else throw new Error(`unknown op: ${st.op}`);
  }
  const rngAfter = match.rng.calls;
  out({
    id, t: 'drops', p1, p2, seed, setup, setup2, steps,
    rngBefore, rngAfter,
    post: {
      a: { disarmed: match.f[0].disarmed, weaponDrop: !!match.f[0].weaponDrop },
      b: { disarmed: match.f[1].disarmed, weaponDrop: !!match.f[1].weaponDrop },
      drops: match.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
      calls,
    },
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 4242;
// disarm.normal: f0 at x=1.0 facing +1 -> drop at 1.0 - (2 + r*1.5) in [-2.5,
// -1.0] (behind the fighter), no clamp. z passes through (0.3).
scenario('drops.disarm.normal', { seed: S, setup: { fIdx: 0, x: 1.0, z: 0.3, facing: 1 }, steps: [{ op: 'disarm', f: 0 }] });
// disarm.facing-left: f0 at x=-1.0 facing -1 -> drop at -1.0 + (2 + r*1.5) in
// [1.0, 2.5] — the facing sign flips the landing side.
scenario('drops.disarm.facing-left', { seed: S, setup: { fIdx: 0, x: -1.0, z: 0, facing: -1 }, steps: [{ op: 'disarm', f: 0 }] });
// disarm.wall: f0 at the wall x=6.2 facing -1 -> raw 6.2 + (2 + r*1.5) in
// [8.2, 9.7] > STAGE_HALF-0.5 -> clamped to 5.7 exactly (rng-independent).
scenario('drops.disarm.wall', { seed: S, setup: { fIdx: 0, x: 6.2, z: 0, facing: -1 }, steps: [{ op: 'disarm', f: 0 }] });
// disarm.side2: f1 (rensei, side 2) at x=-2.0 facing +1 -> drop at
// -2.0 - (2 + r*1.5) in [-5.5, -4.0], z=-0.2 passthrough, f: 2 (owner mapping).
scenario('drops.disarm.side2', { seed: S, setup: { fIdx: 1, x: -2.0, z: -0.2, facing: 1 }, steps: [{ op: 'disarm', f: 1 }] });
// disarm.double: disarm twice — no guard inside disarm (the `!def.disarmed`
// check lives at the call site, game.js:416): two records (different x, fresh
// rng draw each), weaponDrop points at the second, rng draws twice.
scenario('drops.disarm.double', { seed: S, setup: { fIdx: 0, x: 0.5, z: 0, facing: 1 }, steps: [{ op: 'disarm', f: 0 }, { op: 'disarm', f: 0 }] });
// pickup.with-record: the real sequence — disarm, the fighter.js:182
// caller-side `disarmed = false`, onPickup: record removed, weaponDrop null,
// popup+sfx fire, no rng beyond the disarm draw.
scenario('drops.pickup.with-record', { seed: S, setup: { fIdx: 0, x: 1.0, z: 0, facing: 1 }, steps: [{ op: 'disarm', f: 0 }, { op: 'clear_disarmed', f: 0 }, { op: 'on_pickup', f: 0 }] });
// pickup.no-record: onPickup with no drop — popup+sfx STILL fire (JS: outside
// the `if (d)`), drops stay empty, rng untouched (rngAfter == rngBefore).
scenario('drops.pickup.no-record', { seed: S, setup: { fIdx: 0, x: 1.0, z: 0, facing: 1 }, steps: [{ op: 'on_pickup', f: 0 }] });
// pickup.other-record: both fighters disarm (2 records), then f0 picks up —
// only f0's record is removed (identity filter); f1's record + handle survive.
scenario('drops.pickup.other-record', { seed: S, setup: { fIdx: 0, x: 1.0, z: 0, facing: 1 }, setup2: { fIdx: 1, x: -1.0, z: 0.4, facing: -1 }, steps: [{ op: 'disarm', f: 0 }, { op: 'disarm', f: 1 }, { op: 'on_pickup', f: 0 }] });
// pickup.stays-disarmed: onPickup does NOT touch disarmed (the caller clears
// it, fighter.js:182) — post disarmed stays true even though the record is gone.
scenario('drops.pickup.stays-disarmed', { seed: S, setup: { fIdx: 0, x: 1.0, z: 0, facing: 1 }, steps: [{ op: 'disarm', f: 0 }, { op: 'on_pickup', f: 0 }] });