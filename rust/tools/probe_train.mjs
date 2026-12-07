// probe_train.mjs — P10e oracle probe: the training-dojo mechanics.
//
// Records JSONL vectors for the DIRECTLY-CALLABLE training units on the real
// js/game.js Match:
//   - trainInput(it)            game.js:161-169 — P1's input-history tokens
//   - trainFrames(att,def,m,    game.js:171-180 — the frame-data panel's
//       blocked,dmg,wasHurt)      advantage/combo bookkeeping
//   - the hit() wiring that calls trainFrames: :368 (block branch, `!proj`
//     guarded, dmg 0) and :431 (damage branch, `!proj` guarded, raw dmg).
//
// Scope notes (what is NOT here, by design):
//   - The inline step() training blocks — :81 (the trainInput call site +
//     dummy override), :110 (clock guard), :119 (regen + rage burn),
//     :150-157 (info tracking / lastMove identity) — are step()'s body and
//     land with P6e. This probe drives the methods directly, exactly like
//     probe_hit.mjs drives hit().
//   - dummyIntent (game.js:196+) is the training-dummy AI — b7. The dummy
//     record fields (dummy/dummyT/boxes, :37) are still snapshotted at their
//     constructor defaults on every vector to pin the record shape.
//   - train.lastMove (:37, read at :152) is an object-identity reference
//     used only by the info tracking — it lands with P6e and is not seeded
//     or snapshotted here.
//
// Vector schema (one JSON object per line):
//   { id, t: 'train', p1, p2, seed, training: 'off'|'basic'|'rage',
//     setup: { f0, f1, match, train }, ops: [...], rngBefore, rngAfter,
//     post: { train, f: [hitSnap, hitSnap], match: matchSnap, calls } }
//
// Run:  node rust/tools/probe_train.mjs > rust/crates/sim/tests/train-vectors.jsonl
// Gate: rust/crates/sim/tests/train_parity.rs (replays ops on the port).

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
const { settings } = await import(u('js/settings.js'));
settings.shake = true; // shakeT/shakeMag observable (hit :388/:407) — pinned like record-sim.mjs:112
settings.flash = true;

// --- ctx stubs (same surface as probe_hit.mjs) ---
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

// --- snapshots ---
const BUFF_KEYS = ['armor', 'atk', 'atkdown', 'blind', 'deduce', 'evade', 'focus', 'poison', 'regen', 'speed'];
const buffsSnap = (f) => BUFF_KEYS
  .filter((k) => f.buffs[k] && f.buffs[k].t > 0)
  .map((k) => [k, f.buffs[k].t, f.buffs[k].mag]);

const hitSnap = (f) => ({
  hp: f.hp, rage: f.rage, rageT: f.rageT,
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy,
  facing: f.facing, state: f.state, sf: f.sf, mf: f.mf,
  move: f.move ? f.move.name : null,
  stun: f.stun, hitCount: f.hitCount, lastHitF: f.lastHitF,
  hitDoneFrame: f.hitDoneFrame === undefined ? -1 : f.hitDoneFrame,
  flash: f.flash, combo: f.combo, afterimage: f.afterimage,
  countering: !!f.countering, disarmed: !!f.disarmed, hidden: !!f.hidden,
  hitShake: f.hitShake === undefined ? 0 : f.hitShake,
  weaponDrop: !!f.weaponDrop, crouchGuard: !!f.crouchGuard,
  buffs: buffsSnap(f),
});

const projSnap = (p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc, dead: !!p.dead });

const matchSnap = (m) => ({
  phase: m.phase, round: m.round, pf: m.pf,
  hitstop: m.hitstop, freeze: m.freeze, slow: m.slow,
  shakeT: m.shakeT, shakeMag: m.shakeMag,
  // punch: the Match constructor never initializes it (hit :387 reads it via
  // `?? 0`); undefined normalizes to 0 = the Rust Match::new default.
  punch: m.punch === undefined ? 0 : m.punch,
  combo: [m.combo[0], m.combo[1]], firstBlood: !!m.firstBlood,
  koWinner: m.koWinner ? m.koWinner.side : null,
  koLoser: m.koLoser ? m.koLoser.side : null,
  rngCalls: m.rng.calls,
  projectiles: m.projectiles.map(projSnap),
  drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
  grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
});

// trainSnap — the P10e slice of the :37 record. comboEnded is UNINITIALIZED
// in the constructor (undefined ≡ falsy); `!!` normalizes it for JSON. The
// dummy trio pins the constructor shape (dummyIntent wiring is b7).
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

// --- seeding ---
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'facing', 'state', 'sf', 'mf', 'stun',
  'hitCount', 'lastHitF', 'hitDoneFrame', 'flash', 'combo', 'afterimage', 'hp', 'rage', 'rageT'];

const findSpecial = (fighterId, spId) => {
  const f = BY_ID[fighterId];
  const sp = (f.specials || []).find((s) => s.id === spId) || (f.super && f.super.id === spId ? f.super : null);
  if (!sp) throw new Error(`no special ${spId} on ${fighterId}`);
  return sp;
};

// resolveMove — a move literal; `defSpecial: '<fighter>.<id>'` resolves to
// the real roster Special object (the gate maps it back via data.rs).
function resolveMove(lit) {
  if (lit === null || lit === undefined) return lit;
  const { defSpecial, ...rest } = lit;
  const m = { ...rest };
  if (defSpecial) {
    const [fid, spId] = defSpecial.split('.');
    m.def = findSpecial(fid, spId);
  }
  return m;
}

function seedFighter(f, s) {
  for (const k of FIELDS) if (s[k] !== undefined) f[k] = s[k];
  if (s.move !== undefined) f.move = s.move === null ? null : resolveMove(s.move);
  if (s.buffs !== undefined) f.buffs = JSON.parse(JSON.stringify(s.buffs));
  if (s.intent !== undefined) f.intent = { x: s.intent.x ?? 0, up: !!s.intent.up, down: !!s.intent.down };
  if (s.generalInvuln !== undefined) f.generalInvuln = s.generalInvuln;
  if (s.countering !== undefined) f.countering = !!s.countering;
  if (s.disarmed !== undefined) f.disarmed = !!s.disarmed;
  if (s.hidden !== undefined) f.hidden = !!s.hidden;
}

function applyMatchSeed(m, s) {
  if (s.phase !== undefined) m.phase = s.phase;
  if (s.round !== undefined) m.round = s.round;
  if (s.grasp !== undefined) {
    m.grasp = s.grasp === null ? null : { att: m.f[s.grasp[0]], def: m.f[s.grasp[1]] };
  }
  if (s.hitstop !== undefined) m.hitstop = s.hitstop;
  if (s.punch !== undefined) m.punch = s.punch;
  if (s.combo !== undefined) { m.combo[0] = s.combo[0]; m.combo[1] = s.combo[1]; }
}

// seedTrain — the P10e slice of the train record. lastMove is NOT seedable
// here (object identity; P6e). info/hist deep-copy through JSON so a seeded
// object never aliases the vector.
function seedTrain(m, s) {
  if (!m.train) return; // training off — nothing to seed
  if (s.info !== undefined) m.train.info = s.info === null ? null : JSON.parse(JSON.stringify(s.info));
  if (s.combo !== undefined) m.train.combo = s.combo;
  if (s.comboDmg !== undefined) m.train.comboDmg = s.comboDmg;
  if (s.comboEnded !== undefined) m.train.comboEnded = !!s.comboEnded;
  if (s.t !== undefined) m.train.t = s.t;
  if (s.last !== undefined) m.train.last = s.last;
  if (s.hist !== undefined) m.train.hist = JSON.parse(JSON.stringify(s.hist));
}

// MD — the base move literal (probe_hit.mjs:232-238). trainFrames reads ONLY
// `total` (:173); the wired vectors add total/hs/etc. per scenario via mv().
const MD = {
  name: 'probeHit', dmg: 60, hits: 1, guard: 'mid',
  hs: 16, bs: 12, push: 0.8, stop: 8,
  heavy: false, special: false, super: false,
  knock: false, launch: false, kick: false,
  unblockable: false, guardBreak: false, armor: false,
};
const mv = (over) => ({ ...MD, ...over });

// TINFO — the standard seeded frame-data panel record (what :154 would have
// built for a move with startup 4 / active 3 / recovery 8; P6e owns :154,
// the vectors seed the post-:154 shape directly).
const TINFO = { name: 'probeInfo', startup: 5, active: 3, recovery: 8, onBlock: null, onHit: null, dmg: 0 };
const tinfo = (over) => ({ ...TINFO, ...over });

// BASE — position defaults (facing each other, grounded, idle).
const BASE = {
  f0: { x: -1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: 1, state: 'idle', sf: 0, mf: 0 },
  f1: { x: 1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: -1, state: 'idle', sf: 0, mf: 0 },
};

function scenario(id, p1, p2, training, setup, opsIn) {
  const { ctx, calls } = makeCtx();
  const trainingOpt = training === 'basic' ? true : training === 'rage' ? 'rage' : false;
  const m = new Match({ p1: BY_ID[p1], p2: BY_ID[p2], seed: 4242, cpu: [false, false], rounds: 2, timer: 60, training: trainingOpt }, ctx);
  const setupResolved = {
    f0: { ...BASE.f0, ...(setup.f0 ?? {}) },
    f1: { ...BASE.f1, ...(setup.f1 ?? {}) },
    match: setup.match ?? {},
    train: setup.train ?? null,
  };
  seedFighter(m.f[0], setupResolved.f0);
  seedFighter(m.f[1], setupResolved.f1);
  applyMatchSeed(m, setupResolved.match);
  if (setupResolved.train !== null) seedTrain(m, setupResolved.train);
  // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
  // the ops' stream; rngBefore IS (the constructor's one draw).
  calls.length = 0;
  const rngBefore = m.rng.calls;
  // Normalize ops: spawn gets explicit defaults; hit/train-frames record the
  // move literal as written (null when absent / projectile-carried).
  const ops = opsIn.map((op) => {
    if (op.op === 'spawn') {
      return { op: 'spawn', who: op.who, special: op.special, s: op.s, isSuper: !!op.isSuper, returnWeapon: op.returnWeapon !== false };
    }
    if (op.op === 'hit') {
      return { op: 'hit', att: op.att, def: op.def, move: op.move ?? null, proj: op.proj ?? null };
    }
    if (op.op === 'train-frames') {
      return { op: 'train-frames', att: op.att, def: op.def, move: op.move ?? null, blocked: !!op.blocked, dmg: op.dmg ?? 0, wasHurt: !!op.wasHurt };
    }
    if (op.op === 'train-input') {
      return { op: 'train-input', it: op.it ?? null };
    }
    return op; // seed / seed-match / seed-train carry their fields as written
  });
  for (const op of ops) {
    if (op.op === 'hit') {
      const hasProj = op.proj !== null && op.proj !== undefined;
      const move = hasProj ? m.projectiles[op.proj].move : resolveMove(op.move);
      m.hit(m.f[op.att], m.f[op.def], move, hasProj ? m.projectiles[op.proj] : null);
    } else if (op.op === 'spawn') {
      const owner = m.f[op.who];
      const sp = findSpecial(owner.def.id, op.special);
      m.spawnProjectile(owner, sp.proj, op.s, op.isSuper, op.returnWeapon);
    } else if (op.op === 'seed') {
      seedFighter(m.f[op.who], op.fields);
    } else if (op.op === 'seed-match') {
      applyMatchSeed(m, op.fields);
    } else if (op.op === 'seed-train') {
      seedTrain(m, op.fields);
    } else if (op.op === 'train-frames') {
      m.trainFrames(m.f[op.att], m.f[op.def], op.move === null ? null : resolveMove(op.move), op.blocked, op.dmg, op.wasHurt);
    } else if (op.op === 'train-input') {
      m.trainInput(op.it);
    }
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'train', p1, p2, seed: 4242, training,
    setup: setupResolved,
    ops, rngBefore, rngAfter,
    post: { train: trainSnap(m), f: [hitSnap(m.f[0]), hitSnap(m.f[1])], match: matchSnap(m), calls },
  });
}

// ============================================================================
// trainInput — the P1 input-history tokens (game.js:161-169).
// ARROW: 1↙ 2↓ 3↘ 4← 5● 6→ 7↖ 8↑ 9↗; `it.dir ?? 5`; the taunt branch beats
// the btn branch; evade appends ' Evade' + near/far by depth SIGN (depth 0 is
// falsy → no suffix); a changed token OR any btn pushes a new history entry
// (cap 16, newest first), otherwise the head entry's frame counter ticks.
// ============================================================================

// 1. first neutral: last '' ≠ '●' → push, t 1.
scenario('ti.first-neutral', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 5 } },
]);

// 2. hold the same token: tok === last, no btn → head f++ (t 3, f 2).
scenario('ti.hold-fcc', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 5 } },
  { op: 'train-input', it: { dir: 5 } },
  { op: 'train-input', it: { dir: 5 } },
]);

// 3. btn forces a push even when the token is UNCHANGED (`|| it.btn`, :166):
//    two identical '→ A' entries, both f 0.
scenario('ti.btn-forces-push', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 6, btn: 'A' } },
  { op: 'train-input', it: { dir: 6, btn: 'A' } },
]);

// 4. token cycle: every change pushes (newest first) — ● → → → ●.
scenario('ti.token-cycle', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 5 } },
  { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } },
]);

// 5. taunt: ' A+B' suffix; the taunt branch WINS over btn (:165 ternary).
scenario('ti.taunt-token', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 4, taunt: true } },
  { op: 'train-input', it: { dir: 5, taunt: true, btn: 'A' } },
]);

// 6. evade + depth sign: depth 0 is FALSY → bare ' Evade' (no suffix);
//    +1 → ' near'; -1 → ' far'.
scenario('ti.evade-depth', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 5, evade: true } },
  { op: 'train-input', it: { dir: 2, evade: true, depth: 1 } },
  { op: 'train-input', it: { dir: 8, evade: true, depth: -1 } },
  { op: 'train-input', it: { dir: 3, evade: true, depth: 0 } },
]);

// 7. dir missing (an AI-shaped intent): `it.dir ?? 5` → neutral arrow.
scenario('ti.dir-missing', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { btn: 'C' } },
]);

// 8. null intent: T.t++ happens BEFORE the `if (!it) return` (:162-163) —
//    two nulls tick t to 2 and push nothing.
scenario('ti.null-intent', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: null },
  { op: 'train-input', it: null },
]);

// 9. the 16-entry cap: 18 alternating pushes (each token differs from the
//    last) → hist stays 16, oldest two popped; head is call 18 ('→').
scenario('ti.cap-16', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
  { op: 'train-input', it: { dir: 5 } }, { op: 'train-input', it: { dir: 6 } },
]);

// 10. explicit btn:null takes the else branch: same token, no btn → head
//     f++ (not a push) — pins `it.btn` null-vs-absent equivalence.
scenario('ti.hold-explicit-null-btn', 'natsuko', 'rensei', 'basic', {}, [
  { op: 'train-input', it: { dir: 7 } },
  { op: 'train-input', it: { dir: 7, btn: null } },
  { op: 'train-input', it: { dir: 7, btn: null } },
]);

// ============================================================================
// trainFrames — direct calls (game.js:171-180). Guards: train null / att.side
// !== 1 / info null / move null all return WITHOUT touching anything.
// left = max(0, total - att.mf); adv = def knockdown ? 'KD' : def.stun - left;
// blocked → onBlock, else onHit + combo bookkeeping (reset when !wasHurt ||
// comboEnded; comboDmg accumulates RAW dmg; info.dmg = Math.round(dmg)).
// ============================================================================

const TF_BASIC = { name: 'tfMove', total: 20 };

// 11. info null (:172 `!T.info`) — a TOTAL no-op even with a full arg set.
scenario('tf.no-info', 'natsuko', 'rensei', 'basic',
  { train: { info: null } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: false, dmg: 10, wasHurt: false }]);

// 12. att.side !== 1 (:172) — P2 attacking never feeds the P1 panel.
scenario('tf.side2-noop', 'natsuko', 'rensei', 'basic',
  { train: { info: tinfo() } },
  [{ op: 'train-frames', att: 1, def: 0, move: TF_BASIC, blocked: false, dmg: 10, wasHurt: false }]);

// 13. blocked basic: def idle stun 0, att mf 5, total 20 → left 15 →
//     onBlock = 0 - 15 = -15; onHit stays null; combo bookkeeping SKIPPED.
scenario('tf.blocked-basic', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 5 }, f1: { stun: 0 }, train: { info: tinfo() } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: true, dmg: 0, wasHurt: false }]);

// 14. def knockdown → adv is the STRING 'KD' (blocked path still records it).
scenario('tf.blocked-kd', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 5 }, f1: { state: 'knockdown' }, train: { info: tinfo() } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: true, dmg: 0, wasHurt: false }]);

// 15. on-hit reset: stale combo 7 / comboDmg 99 with wasHurt FALSE → the
//     reset branch zeroes both, then combo 1 / comboDmg += RAW 12.4 /
//     info.dmg = round(12.4) = 12 — raw-vs-rounded discriminator.
scenario('tf.onhit-reset', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 2 }, f1: { stun: 0 }, train: { info: tinfo(), combo: 7, comboDmg: 99, comboEnded: false } },
  [{ op: 'train-frames', att: 0, def: 1, move: { name: 'tfMove', total: 10 }, blocked: false, dmg: 12.4, wasHurt: false }]);

// 16. on-hit continue: comboEnded FALSE + wasHurt TRUE → no reset:
//     combo 2→3, comboDmg 30+2.5=32.5, info.dmg = Math.round(2.5) = 3
//     (JS rounds halves UP — pins jsmath::js_round against a naive cast).
scenario('tf.onhit-continue', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 4 }, f1: { state: 'hitstun', stun: 9 }, train: { info: tinfo(), combo: 2, comboDmg: 30, comboEnded: false } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: false, dmg: 2.5, wasHurt: true }]);

// 17. on-hit after combo end: comboEnded TRUE + wasHurt TRUE → reset first
//     (the `!wasHurt || comboEnded` disjunction) → combo 1, comboDmg 7.
scenario('tf.onhit-ended-reset', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 0 }, f1: { state: 'hitstun', stun: 20 }, train: { info: tinfo(), combo: 5, comboDmg: 40, comboEnded: true } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: false, dmg: 7, wasHurt: true }]);

// 18. left clamp: att mf 15 > total 10 → max(0, -5) = 0 → adv = stun 12 - 0.
scenario('tf.left-clamp', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 15 }, f1: { stun: 12 }, train: { info: tinfo() } },
  [{ op: 'train-frames', att: 0, def: 1, move: { name: 'tfMove', total: 10 }, blocked: true, dmg: 0, wasHurt: false }]);

// 19. move null (:172 `!m`) — direct-call no-op (the hit() call sites can
//     never pass null: :337 guards; this pins the guard itself).
scenario('tf.no-move', 'natsuko', 'rensei', 'basic',
  { train: { info: tinfo() } },
  [{ op: 'train-frames', att: 0, def: 1, move: null, blocked: false, dmg: 5, wasHurt: false }]);

// 20. stun arithmetic on the on-hit path: def stun 12, left 16 → adv -4;
//     dmg 0 → info.dmg 0, combo 1, comboDmg 0.
scenario('tf.stun-path', 'natsuko', 'rensei', 'basic',
  { f0: { mf: 4 }, f1: { stun: 12 }, train: { info: tinfo() } },
  [{ op: 'train-frames', att: 0, def: 1, move: TF_BASIC, blocked: false, dmg: 0, wasHurt: false }]);

// ============================================================================
// The hit() wiring — trainFrames called from INSIDE hit (:368 block branch /
// :431 damage branch, both `!proj` guarded). The ordering matters: :368 runs
// AFTER def.state/stun are set to blockstun+bs (:360) and :431 AFTER the
// reaction state machine set hitstun+hs / knockdown (:423-427) — so adv
// reads the POST-reaction stun. The ko (:418) and armored (:419) early
// returns happen BEFORE :431 → no frame data on those hits.
// ============================================================================

// 21. wired BLOCK: def holds back (intent x -1) → blockstun, stun = bs 12;
//     att mf 5, total 20 → left 15 → onBlock = 12 - 15 = -3. combo untouched
//     (blocked). The hit itself behaves exactly like hit.basic.blocked.
scenario('tf.wired-block', 'natsuko', 'rensei', 'basic',
  { f0: { state: 'attack', mf: 5 }, f1: { intent: { x: -1, up: false, down: false } }, train: { info: tinfo() } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ total: 20 }) }]);

// 22. wired HIT: def idle → hitstun, stun = hs 16; left 15 → onHit = 1;
//     wasHurt false → combo reset → 1; comboDmg += RAW damageOf; info.dmg =
//     round(dmg). firstBlood/combo[0] land like hit.basic.melee.
scenario('tf.wired-hit', 'natsuko', 'rensei', 'basic',
  { f0: { state: 'attack', mf: 5 }, train: { info: tinfo() } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ total: 20 }) }]);

// 23. wired KNOCKDOWN: m.knock → def knockdown → adv 'KD' (string) on the
//     on-hit path; combo 1 (wasHurt false).
scenario('tf.wired-kd', 'natsuko', 'rensei', 'basic',
  { f0: { state: 'attack', mf: 2 }, train: { info: tinfo() } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ total: 20, knock: true }) }]);

// 24. wired PROJECTILE: the `!proj` guard (:368/:431) — a powder-spear hit
//     lands but the panel stays untouched (onBlock/onHit null, combo 0).
scenario('tf.wired-proj-noop', 'mitsue', 'rensei', 'basic',
  { train: { info: tinfo() } },
  [
    { op: 'spawn', who: 0, special: 'metsubishi', s: 1 },
    { op: 'hit', att: 0, def: 1, proj: 0 },
  ]);

// 25. wired KO: lethal hit → ko() returns at :418 BEFORE :431 → panel and
//     combo untouched; the KO flow itself runs (phase ko, koWinner 0...).
scenario('tf.wired-ko-noop', 'natsuko', 'rensei', 'basic',
  { f1: { hp: 10 }, train: { info: tinfo() } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ total: 20 }) }]);

// 26. wired SIDE-2 attacker: the hit lands on f0 (side 1 as DEFENDER) but
//     att.side !== 1 (:172) → panel untouched.
scenario('tf.wired-side2', 'natsuko', 'rensei', 'basic',
  { train: { info: tinfo() } },
  [{ op: 'hit', att: 1, def: 0, move: mv({ total: 20 }) }]);

// 27. training OFF: the :37 record is null → trainSnap null; a normal hit
//     still resolves (the constructor wiring discriminator).
scenario('tf.off-null-train', 'natsuko', 'rensei', 'off',
  {},
  [{ op: 'hit', att: 0, def: 1, move: mv({ total: 20 }) }]);

// 28. training 'rage': the record exists with the same P10e shape (the rage
//     BURN — :119 regen/rage — is step()'s body, P6e); a token still pushes.
scenario('tf.rage-record', 'natsuko', 'rensei', 'rage',
  {},
  [{ op: 'train-input', it: { dir: 6, btn: 'A' } }]);