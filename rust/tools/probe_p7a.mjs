// probe_p7a.mjs — U1-P7a primitive parity vectors: faceEachOther / pushApart /
// damageOf (game.js:215-262, 450-452).
//
// Imports the REAL js/game.js Match + js/roster.js over the same ctx stub
// surface as probe_match.mjs (record-harness.md §4), builds a match, overrides
// the two fighters' sim fields directly, then calls the three pure Match
// methods and records the result. These functions touch NO hooks, so the gate
// compares sim state only (no call stream).
//
// Regenerate after any change to js/game.js, js/roster.js or js/fighter.js:
//   node rust/tools/probe_p7a.mjs > rust/crates/sim/tests/p7a-vectors.jsonl
//
// Vector shape (one JSON line per scenario):
//   {id, func:'face'|'push'|'damage', p1, p2,
//    f0:{state,x,y,z,facing,vx,vy,mf,sf,move?,rageT?,disarmed?},
//    f1:{...},
//    attSide?, move?:{dmg,hits},          // damage only
//    out:{...}}                            // facing0/facing1 | x0/x1 | dmg
//
// `move` is a minimal object on purpose: faceEachOther/pushApart/damageOf read
// only move.through/startup/active and move.dmg/hits, so a literal exercises
// exactly those reads. Real Move construction (dmg scaling, focus, weapon) is
// gated in P5; here we gate the composition formulas, not the move data.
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

// --- ctx stubs (probe_match.mjs surface; P7a funcs emit nothing) -------------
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
  const audio = { sfx() {}, voice: () => undefined, duck() {}, playMusic() {} };
  const hud = {
    update() {}, announce() {}, callout() {}, comboCount() {}, comboEnd() {}, cutFighter: null,
    cutIn() {}, flash() {}, popup() {}, stamp() {}, victory() {}, victoryOff() {}, show() {}, wipe() {},
  };
  const ctx = { scene, camera, fx, audio, hud, input, visuals: { views: [null, null], dispose() {} }, events: () => {}, arena: undefined };
  return ctx;
}

function build(p1, p2, seed = 12345) {
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  return new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, makeCtx());
}

// Apply a fighter descriptor. Only fields present are written, so a damage
// scenario can leave position/state at construction defaults on BOTH sides.
function setup(f, d) {
  if (d.state !== undefined) f.state = d.state;
  if (d.x !== undefined) f.x = d.x;
  if (d.y !== undefined) f.y = d.y;
  if (d.z !== undefined) f.z = d.z;
  if (d.facing !== undefined) f.facing = d.facing;
  if (d.vx !== undefined) f.vx = d.vx;
  if (d.vy !== undefined) f.vy = d.vy;
  if (d.vz !== undefined) f.vz = d.vz;
  if (d.mf !== undefined) f.mf = d.mf;
  if (d.sf !== undefined) f.sf = d.sf;
  if (d.move !== undefined) f.move = d.move;
  if (d.rageT !== undefined) f.rageT = d.rageT;
  if (d.disarmed !== undefined) f.disarmed = d.disarmed;
}

const THRU = { through: true, startup: 3, active: 4 };

// --- emitters ----------------------------------------------------------------
function face(id, p1, p2, f0, f1) {
  const m = build(p1, p2);
  setup(m.f[0], f0); setup(m.f[1], f1);
  m.faceEachOther();
  out({ id, func: 'face', p1, p2, f0, f1, out: { facing0: m.f[0].facing, facing1: m.f[1].facing } });
}
function push(id, p1, p2, f0, f1) {
  const m = build(p1, p2);
  setup(m.f[0], f0); setup(m.f[1], f1);
  m.pushApart();
  out({ id, func: 'push', p1, p2, f0, f1, out: { x0: m.f[0].x, x1: m.f[1].x } });
}
function damage(id, p1, p2, attSide, att, move) {
  const m = build(p1, p2);
  setup(m.f[0], attSide === 0 ? att : {});
  setup(m.f[1], attSide === 1 ? att : {});
  const atk = m.f[attSide];
  const def = m.f[1 - attSide];
  const dmg = m.damageOf(atk, def, move);
  out({ id, func: 'damage', p1, p2, attSide, f0: attSide === 0 ? att : {}, f1: attSide === 1 ? att : {}, move, out: { dmg } });
}

const NAT = 'natsuko', AKU = 'akuro', YOS = 'yosai';

// --- faceEachOther ------------------------------------------------------------
// grounded + (free OR intro) turns toward the other's x; else facing is kept.
face('fce.idle-left', NAT, AKU,
  { state: 'idle', x: -2.2, y: 0, vy: 0, facing: -1 }, { state: 'idle', x: 2.2, y: 0, vy: 0, facing: 1 });
face('fce.idle-right', NAT, AKU,
  { state: 'idle', x: 2.2, y: 0, vy: 0, facing: 1 }, { state: 'idle', x: -2.2, y: 0, vy: 0, facing: -1 });
face('fce.intro-both', NAT, AKU,
  { state: 'intro', x: -2.2, y: 0, vy: 0, facing: -1 }, { state: 'intro', x: 2.2, y: 0, vy: 0, facing: 1 });
face('fce.attack-keeps', NAT, AKU,
  { state: 'attack', x: -2.2, y: 0, vy: 0, facing: 1 }, { state: 'idle', x: 2.2, y: 0, vy: 0, facing: 1 });
face('fce.airborne-keeps', NAT, AKU,
  { state: 'idle', x: -2.2, y: 1, vy: 0.1, facing: 1 }, { state: 'idle', x: 2.2, y: 0, vy: 0, facing: 1 });
face('fce.same-x', NAT, AKU,
  { state: 'idle', x: 0, y: 0, vy: 0, facing: -1 }, { state: 'idle', x: 0, y: 0, vy: 0, facing: 1 });
face('fce.crouch-walk', NAT, AKU,
  { state: 'crouch', x: -1, y: 0, vy: 0, facing: -1 }, { state: 'walk', x: 1, y: 0, vy: 0, facing: -1 });

// --- pushApart ----------------------------------------------------------------
// through-active window OR down/ko blocks the push; else overlap separates and
// a >8.4 span re-centres; positions clamp to ±STAGE_HALF (6.2).
push('psh.overlap', NAT, AKU,
  { state: 'idle', x: -0.2, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 0.2, y: 0, z: 0, facing: -1 });
push('psh.no-overlap', NAT, AKU,
  { state: 'idle', x: -1, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 1, y: 0, z: 0, facing: -1 });
push('psh.z-separated', NAT, AKU,
  { state: 'idle', x: -0.2, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 0.2, y: 0, z: 0.6, facing: -1 });
push('psh.y-separated', NAT, AKU,
  { state: 'idle', x: -0.2, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 0.2, y: 1.5, z: 0, facing: -1 });
push('psh.down-blocks', NAT, AKU,
  { state: 'idle', x: -0.2, y: 0, z: 0, facing: 1 }, { state: 'down', x: 0.2, y: 0, z: 0, facing: -1 });
push('psh.ko-blocks', NAT, AKU,
  { state: 'ko', x: -0.2, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 0.2, y: 0, z: 0, facing: -1 });
push('psh.clamp-wall', NAT, AKU,
  { state: 'idle', x: -6.15, y: 0, z: 0, facing: 1 }, { state: 'idle', x: -5.9, y: 0, z: 0, facing: -1 });
push('psh.span-recentre', NAT, AKU,
  { state: 'idle', x: -5, y: 0, z: 0, facing: 1 }, { state: 'idle', x: 5, y: 0, z: 0, facing: -1 });
push('psh.through-active', NAT, AKU,
  { state: 'attack', x: -0.2, y: 0, z: 0, facing: 1, mf: 4, move: THRU }, { state: 'idle', x: 0.2, y: 0, z: 0, facing: -1 });
push('psh.through-prestartup', NAT, AKU,
  { state: 'attack', x: -0.2, y: 0, z: 0, facing: 1, mf: 2, move: THRU }, { state: 'idle', x: 0.2, y: 0, z: 0, facing: -1 });

// --- damageOf -----------------------------------------------------------------
// (m.dmg||0)/(m.hits||1) * att.dmgMul() / def.def.stats.defense. dmgMul =
// power × (raging?1.3) × (disarmed?0.6) × buffs. attSide picks the attacker.
const M45 = { dmg: 45, hits: 1 };
damage('dmg.normal', NAT, AKU, 0, { rageT: 0, disarmed: false }, M45);
damage('dmg.raging', NAT, AKU, 0, { rageT: 100, disarmed: false }, M45);
damage('dmg.disarmed', NAT, AKU, 0, { rageT: 0, disarmed: true }, M45);
damage('dmg.rage+disarmed', NAT, AKU, 0, { rageT: 100, disarmed: true }, M45);
damage('dmg.multihit', NAT, AKU, 0, { rageT: 0, disarmed: false }, { dmg: 120, hits: 10 });
damage('dmg.zero-dmg', NAT, AKU, 0, { rageT: 0, disarmed: false }, { dmg: 0, hits: 1 });
damage('dmg.zero-hits', NAT, AKU, 0, { rageT: 0, disarmed: false }, { dmg: 45, hits: 0 });
damage('dmg.swap-aku-att', NAT, AKU, 1, { rageT: 0, disarmed: false }, M45);
damage('dmg.yosai-att', NAT, YOS, 0, { rageT: 0, disarmed: false }, M45);
damage('dmg.yosai-def-raging', NAT, YOS, 0, { rageT: 100, disarmed: false }, { dmg: 200, hits: 4 });