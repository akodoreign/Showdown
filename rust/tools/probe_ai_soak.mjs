// probe_ai_soak.mjs — U2 soak oracle: whole CPU-vs-CPU matches, hashed.
//
// Full-frame vectors (probe_ai.mjs) are too large to scale, so this probe runs
// many complete matches (constructor -> intro -> rounds -> match end) with both
// sides CPU and folds every frame's sim + AI state into a rolling FNV-1a 32-bit
// hash over the f64 BIT PATTERNS (±0 folded to +0). A checkpoint
// [frame, rngCalls, hash] is kept every 50 frames and on the last frame, so a
// divergence is localized to a 50-frame window; replay a failing seed in
// probe_ai.mjs-style full snapshots to see the field.
//
// Hash order per frame (mirrored by step_parity.rs `soak_frame_hash`):
//   rngCalls, pf, phase, round, clock, hitstop, over;
//   per fighter: x y z vx vy vz facing hp rage rageT sf mf stun wins state move;
//   projectile count, then x z per projectile;
//   per AI side (null tag for a human side): holdT guardT opBlocks superCd
//     graspWalk lateralRead flankZ, then last intent x up down btn motion
//     strength dash superReq evade depth;
//   call count, then each call's kind (+ the sfx name).
//
// Run:  node rust/tools/probe_ai_soak.mjs > rust/crates/sim/tests/ai-soak-vectors.jsonl
// Gate: rust/crates/sim/tests/step_parity.rs (ai_soak_matches_oracle).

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

const { ROSTER, BY_ID } = await import(u('js/roster.js'));
const { Match } = await import(u('js/game.js'));
const { AI } = await import(u('js/ai.js'));
// Keep each decision on the AI so the gate can compare the full intent
// (btn/motion/strength/dash/evade/depth), not just fSnap's x/up/down.
const thinkOrig = AI.prototype.think;
AI.prototype.think = function () { const r = thinkOrig.call(this); this._last = r; return r; };
const { settings } = await import(u('js/settings.js'));
settings.shake = true; // shakeT/shakeMag + the render() rng draws observable — pinned like record-sim.mjs:112
settings.flash = true;

// --- ctx stubs (same surface as probe_train.mjs, scriptable input) ---------
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: { liveWeapon: false } });
const fx = {
  aura() {}, blood() {}, breath() {}, dressProjectile() {}, dust() {}, healNumbers() {},
  impact() {}, notes() {}, pillarMesh() {}, projTrail() {}, quake() {}, rageFlame() {},
  ring() {}, slash() {}, sparks() {}, warn() {}, norm: { emit() {} },
  projectileMesh: () => meshStub(), dropWeapon: () => meshStub(),
};
const scene = { remove() {}, add() {} };
const camera = { position: { set() {} }, lookAt() {}, setViewOffset() {}, clearViewOffset() {}, view: null, aspect: 16 / 9 };

function makeCtx(input) {
  const calls = [];
  const audio = {
    sfx: (name) => calls.push(['sfx', name]),
    voice: (id, line, side = 0, chance = 1, index) => { calls.push(['voice', id, line, side, chance, index]); return undefined; },
    duck: (level, sec) => calls.push(['duck', level, sec]),
    playMusic() {},
  };
  const hud = {
    update() {}, announce: (t, k) => calls.push(['announce', t, k]), callout() {}, comboCount() {},
    comboEnd: (side) => calls.push(['comboEnd', side]), cutFighter: null,
    cutIn: (def, name) => calls.push(['cutIn', def.id, name]),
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

// --- snapshots --------------------------------------------------------------
const BUFF_KEYS = ['armor', 'atk', 'atkdown', 'blind', 'deduce', 'evade', 'focus', 'poison', 'regen', 'speed'];
const buffsSnap = (f) => BUFF_KEYS
  .filter((k) => f.buffs[k] && f.buffs[k].t > 0)
  .map((k) => [k, f.buffs[k].t, f.buffs[k].mag]);

// fSnap — record-sim's snap(f) plus hitShake (render() jit, :657) and the
// held()-latched fields (buffer/frozenEvade) and prevState (:124 knockdown).
const fSnap = (f) => ({
  hp: f.hp, maxHp: f.maxHp, rage: f.rage, rageT: f.rageT,
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy, vz: f.vz, facing: f.facing,
  state: f.state, prevState: f.prevState === undefined ? null : f.prevState,
  sf: f.sf, mf: f.mf,
  move: f.move ? f.move.name ?? null : null, moveSpecial: !!f.move?.special, moveSuper: !!f.move?.super,
  stun: f.stun, invuln: f.invuln, buffs: buffsSnap(f),
  focus: f.focus, disarmed: f.disarmed, weaponDrop: !!f.weaponDrop, wins: f.wins, combo: f.combo,
  hitCount: f.hitCount, lastHitF: f.lastHitF, flash: f.flash, afterimage: f.afterimage,
  riseTicks: f.riseTicks, riseDown: f.riseDown, airAttackUsed: f.airAttackUsed, countering: f.countering,
  buffer: f.buffer ? f.buffer.btn ?? null : null, frozenEvade: !!f.frozenEvade, hidden: !!f.hidden,
  hitShake: f.hitShake === undefined ? 0 : f.hitShake,
  intent: { x: f.intent?.x ?? 0, up: !!f.intent?.up, down: !!f.intent?.down },
});

const projSnap = (p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc, dead: !!p.dead });

// trainSnap — the :37 record (probe_train.mjs:134-145). comboEnded is
// UNINITIALIZED in the ctor (undefined ≡ falsy); `!!` normalizes for JSON.
const trainSnap = (m) => m.train === null ? null : {
  t: m.train.t, last: m.train.last,
  combo: m.train.combo, comboDmg: m.train.comboDmg,
  comboEnded: !!m.train.comboEnded,
  hist: m.train.hist.map((h) => ({ tok: h.tok, f: h.f })),
  info: m.train.info === null ? null : {
    name: m.train.info.name, startup: m.train.info.startup, active: m.train.info.active,
    recovery: m.train.info.recovery, onBlock: m.train.info.onBlock, onHit: m.train.info.onHit,
    dmg: m.train.info.dmg,
  },
  dummy: m.train.dummy, dummyT: m.train.dummyT, boxes: m.train.boxes,
};

// frameSnap — the rich per-frame record (frozen frame schema + the P6e
// observables: time/clock, punch, camX/camZ/camDepth, combo, koWinner/koLoser,
// train, and the per-frame calls stream).
const frameSnap = (m, frameCalls) => ({
  pf: m.pf, phase: m.phase, round: m.round, clock: m.clock, time: m.time,
  hitstop: m.hitstop, freeze: m.freeze, slow: m.slow,
  shakeT: m.shakeT, shakeMag: m.shakeMag, punch: m.punch === undefined ? 0 : m.punch,
  camX: m.camX, camZ: m.camZ, camDepth: m.camDepth,
  combo: [m.combo[0], m.combo[1]], firstBlood: !!m.firstBlood,
  koWinner: m.koWinner ? m.koWinner.side : null, koLoser: m.koLoser ? m.koLoser.side : null,
  rngCalls: m.rng.calls, over: m.over,
  a: fSnap(m.f[0]), b: fSnap(m.f[1]),
  projectiles: m.projectiles.map(projSnap),
  pillars: m.pillars.map((p) => ({ x: p.x, z: p.z, t: p.t, owner: p.owner.side })),
  drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
  grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
  train: trainSnap(m),
  calls: frameCalls,
});

// --- seeding ----------------------------------------------------------------
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'facing', 'state', 'sf', 'mf', 'stun',
  'hitCount', 'lastHitF', 'hitDoneFrame', 'flash', 'combo', 'afterimage', 'hp', 'rage', 'rageT',
  'hitShake', 'focus', 'wins'];

const BASE = {
  f0: { x: -1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: 1, state: 'idle', sf: 0, mf: 0 },
  f1: { x: 1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: -1, state: 'idle', sf: 0, mf: 0 },
};

function seedFighter(f, s) {
  for (const k of FIELDS) if (s[k] !== undefined) f[k] = s[k];
  if (s.buffs !== undefined) f.buffs = JSON.parse(JSON.stringify(s.buffs));
  if (s.intent !== undefined) f.intent = { x: s.intent.x ?? 0, up: !!s.intent.up, down: !!s.intent.down };
  if (s.disarmed !== undefined) f.disarmed = !!s.disarmed;
  if (s.hidden !== undefined) f.hidden = !!s.hidden;
  if (s.countering !== undefined) f.countering = !!s.countering;
}

// applyMatchSeed — the P6e slice of the Match state. phase/pf/clock let a
// scenario jump straight to a fight/ko frame; freeze/hitstop/slow/shake/punch
// drive the early-return + render_sync paths; camX/camZ/camDepth pin the lerp
// start; combo drives :132; koWinner/koLoser drive the :693 lean-in; drops are
// seeded as {x,z,t,f:side} records with a mesh stub (render() :673 reads it).
function applyMatchSeed(m, s) {
  if (s.phase !== undefined) m.phase = s.phase;
  if (s.round !== undefined) m.round = s.round;
  if (s.pf !== undefined) m.pf = s.pf;
  if (s.clock !== undefined) m.clock = s.clock;
  if (s.time !== undefined) m.time = s.time;
  if (s.hitstop !== undefined) m.hitstop = s.hitstop;
  if (s.freeze !== undefined) m.freeze = s.freeze;
  if (s.slow !== undefined) m.slow = s.slow;
  if (s.shakeT !== undefined) m.shakeT = s.shakeT;
  if (s.shakeMag !== undefined) m.shakeMag = s.shakeMag;
  if (s.punch !== undefined) m.punch = s.punch;
  if (s.camX !== undefined) m.camX = s.camX;
  if (s.camZ !== undefined) m.camZ = s.camZ;
  if (s.camDepth !== undefined) m.camDepth = s.camDepth;
  if (s.combo !== undefined) { m.combo[0] = s.combo[0]; m.combo[1] = s.combo[1]; }
  if (s.firstBlood !== undefined) m.firstBlood = !!s.firstBlood;
  if (s.koWinner !== undefined) m.koWinner = s.koWinner === null ? null : m.f[s.koWinner - 1];
  if (s.koLoser !== undefined) m.koLoser = s.koLoser === null ? null : m.f[s.koLoser - 1];
  if (s.grasp !== undefined) {
    m.grasp = s.grasp === null ? null : { att: m.f[s.grasp[0]], def: m.f[s.grasp[1]] };
  }
}

function seedDrops(m, drops) {
  m.drops = (drops || []).map((d) => ({ x: d.x, z: d.z, t: d.t, f: m.f[d.f - 1], mesh: meshStub() }));
}

function seedTrain(m, s) {
  if (!m.train || s === null || s === undefined) return;
  if (s.info !== undefined) m.train.info = s.info === null ? null : JSON.parse(JSON.stringify(s.info));
  if (s.combo !== undefined) m.train.combo = s.combo;
  if (s.comboDmg !== undefined) m.train.comboDmg = s.comboDmg;
  if (s.comboEnded !== undefined) m.train.comboEnded = !!s.comboEnded;
  if (s.t !== undefined) m.train.t = s.t;
  if (s.last !== undefined) m.train.last = s.last;
  if (s.hist !== undefined) m.train.hist = JSON.parse(JSON.stringify(s.hist));
  // b7 dummy: the behaviour, its frame counter, and the box toggle.
  if (s.dummy !== undefined) m.train.dummy = s.dummy;
  if (s.dummyT !== undefined) m.train.dummyT = s.dummyT;
  if (s.boxes !== undefined) m.train.boxes = !!s.boxes;
}

// --- pad helpers ------------------------------------------------------------
const NEUTRAL = { raw: {}, pressed: {} };
const pad = (raw, pressed) => ({ raw: raw || {}, pressed: pressed || {} });
const P = (raw, pressed) => ({ p1: raw || pressed ? pad(raw, pressed) : NEUTRAL, p2: NEUTRAL });
const frame = (p1, p2) => ({ p1: p1 || NEUTRAL, p2: p2 || NEUTRAL });
const neutralFrames = (n) => Array.from({ length: n }, () => frame(NEUTRAL, NEUTRAL));


// --- hash ----------------------------------------------------------------------
const dv = new DataView(new ArrayBuffer(8));
let h = 0x811c9dc5;
const byte = (b) => { h = Math.imul((h ^ (b & 0xff)) >>> 0, 16777619) >>> 0; };
const num = (v) => { byte(1); if (v === 0) v = 0; dv.setFloat64(0, v, true); for (let i = 0; i < 8; i++) byte(dv.getUint8(i)); };
const nul = () => byte(0xff);
const str = (t) => { byte(2); for (let i = 0; i < t.length; i++) byte(t.charCodeAt(i)); byte(0); };
const bool = (v) => byte(v ? 3 : 4);
const opt = (v, f) => (v === null || v === undefined ? nul() : f(v));

function frameHash(m, calls) {
  num(m.rng.calls); num(m.pf); str(m.phase); num(m.round); num(m.clock); num(m.hitstop); bool(!!m.over);
  for (const f of m.f) {
    num(f.x); num(f.y); num(f.z); num(f.vx); num(f.vy); num(f.vz); num(f.facing);
    num(f.hp); num(f.rage); num(f.rageT); num(f.sf); num(f.mf); num(f.stun); num(f.wins);
    str(f.state); opt(f.move ? f.move.name : null, str);
  }
  num(m.projectiles.length);
  for (const p of m.projectiles) { num(p.x); num(p.z); }
  for (const a of m.ai) {
    if (!a) { nul(); continue; }
    num(a.holdT); num(a.guardT); num(a.opBlocks); num(a.superCd);
    num(a.graspWalk); num(a.lateralRead); opt(a.flankZ, num);
    const r = a._last;
    if (!r) { nul(); continue; }
    num(r.x ?? 0); bool(!!r.up); bool(!!r.down); opt(r.btn, str); opt(r.motion, str);
    num(r.strength); num(r.dash ?? 0); bool(!!r.superReq); bool(!!r.evade); opt(r.depth, num);
  }
  num(calls.length);
  for (const c of calls) { str(c[0]); if (c[0] === 'sfx') str(c[1]); }
}

function soak(id, p1, p2, seed, difficulty, maxFrames) {
  const input = { poll() {}, rumble() {}, pressed: () => false, cur: { 1: {}, 2: {} } };
  const { ctx, calls } = makeCtx(input);
  const m = new Match({ p1: BY_ID[p1], p2: BY_ID[p2], seed, cpu: { 1: true, 2: true }, difficulty, rounds: 2, timer: 60, training: false }, ctx);
  calls.length = 0;
  const rngBefore = m.rng.calls;
  h = 0x811c9dc5;
  const checkpoints = [];
  let k = 0;
  for (; k < maxFrames && !m.over; k++) {
    m.step();
    frameHash(m, calls.splice(0));
    if ((k + 1) % 50 === 0) checkpoints.push([k, m.rng.calls, h]);
  }
  if (checkpoints.length === 0 || checkpoints[checkpoints.length - 1][0] !== k - 1) checkpoints.push([k - 1, m.rng.calls, h]);
  out({ id, t: 'soak', p1, p2, seed, difficulty, maxFrames, rngBefore, frames: k, over: m.over,
    wins: [m.f[0].wins, m.f[1].wins], checkpoints });
}

// 30 full matches: every fighter appears as both p1 and p2, all 4 difficulties.
const ids = ROSTER.map((f) => f.id);
for (let i = 0; i < 30; i++) {
  const p1 = ids[i % ids.length];
  const p2 = ids[(i * 7 + 3) % ids.length];
  soak(`ai.soak.${String(i).padStart(2, '0')}`, p1, p2, 1000 + i * 7919, 1 + (i % 4), 9000);
}
