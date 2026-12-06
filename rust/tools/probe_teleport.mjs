// probe_teleport.mjs — U1-P9 teleportBehind() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// the opponent's position/facing, calls teleportBehind(f) once, and records the
// post-call f.x/f.z/f.facing + the ordered hook call stream (calls cleared after
// construction so the stream belongs to teleportBehind alone). This gates
// matchsim.rs Match::teleport_behind against the JS oracle.
// Regenerate after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_teleport.mjs > rust/crates/sim/tests/teleport-vectors.jsonl
//
// teleportBehind(f) (game.js:614-621):
//   const o = this.f[f.side === 1 ? 1 : 0];
//   this.fx.aura(f, <teleport sp color> ?? 0x6a1020, 30);   // render — DROPPED
//   let nx = o.x + o.facing * -0.9;
//   if (Math.abs(nx) > STAGE_HALF) nx = o.x + o.facing * 0.9;
//   f.x = nx; f.z = o.z; f.facing = o.x > f.x ? 1 : -1;
//   this.fx.aura(f, 0x6a1020, 30); this.audio.sfx('vanish'); // aura render — DROPPED
//
// teleportBehind draws NO rng and emits NOTHING — the only sink is sfx('vanish').
// f's own pre-call x/z/facing are all overwritten, so the probe plants sentinel
// values (100/100/1) to prove the overwrite. STAGE_HALF = 6.2.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'teleport', p1, p2, seed, fIdx, ox, oz, ofacing,
//    rngBefore, rngAfter, post:{x, z, facing}, calls:[[name, ...args], ...]}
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

// --- ctx stubs: record every sink teleportBehind can reach (sfx only).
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
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

function scenario(id, { p1 = 'natsuko', p2 = 'rensei', seed = 888, fIdx = 0, ox = 2.0, oz = 0.5, ofacing = 1 }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  const f = match.f[fIdx];
  const o = match.f[fIdx === 0 ? 1 : 0];
  // --- plant the opponent's position/facing (teleportBehind reads these only).
  o.x = ox;
  o.z = oz;
  o.facing = ofacing;
  // --- sentinel values on f: all three are overwritten by teleportBehind.
  f.x = 100;
  f.z = 100;
  f.facing = 1;
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to teleportBehind alone
  match.teleportBehind(f);
  out({
    id, t: 'teleport', p1, p2, seed, fIdx, ox, oz, ofacing,
    rngBefore, rngAfter: match.rng.calls,
    post: { x: f.x, z: f.z, facing: f.facing },
    calls,
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 888;
// Normal: f[0] (side 1) behind o=f[1]; o.facing=1 -> nx = 2.0 - 0.9 = 1.1 (inside
// the wall), facing = (2.0 > 1.1) ? 1 : -1 = 1.
scenario('teleport.behind', { seed: S, fIdx: 0, ox: 2.0, oz: 0.5, ofacing: 1 });
// Wall clamp: o.x=6.0, o.facing=-1 -> nx = 6.0 + 0.9 = 6.9 (> 6.2) -> flip to
// 6.0 - 0.9 = 5.1; facing = (6.0 > 5.1) ? 1 = 1.
scenario('teleport.clamp', { seed: S, fIdx: 0, ox: 6.0, oz: 0.0, ofacing: -1 });
// Facing left: o.x=0.0, o.facing=-1 -> nx = 0.0 + 0.9 = 0.9; (0.0 > 0.9) false -> facing -1.
scenario('teleport.facing-left', { seed: S, fIdx: 0, ox: 0.0, oz: 0.0, ofacing: -1 });
// Side 2: f[1] (side 2) behind o=f[0]; o.x=-1.5, o.facing=1 -> nx = -2.4;
// (-1.5 > -2.4) true -> facing 1.
scenario('teleport.side2', { seed: S, fIdx: 1, ox: -1.5, oz: 0.3, ofacing: 1 });