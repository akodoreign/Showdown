// probe_timeup.mjs — U1-P10c timeUp parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js over the record-sim ctx
// stub surface, constructs a match, seeds both fighters (+ an optional direct
// grasp record), runs the op list and records the post state. This gates
// matchsim.rs Match::time_up against the JS oracle. Regenerate after any
// change to js/game.js or js/roster.js:
//   node rust/tools/probe_timeup.mjs > rust/crates/sim/tests/timeup-vectors.jsonl
//
// timeUp() (game.js:499-508):
//   :500 this.breakGrasp()            — game.js:311-322, ported (P8b2). Pure
//          state: early return without a grasp; WITH one, clears buffer +
//          frozenEvade on BOTH members unconditionally, toNeutral() (idle-or-
//          jump by y>0.01, sf 0, move null, countering false, vx 0 when idle)
//          ONLY for members still in graspHold/grasped, grasp = null. No
//          calls, no rng draws, no hooks. (f.frame = f.pickFrame() :318 is
//          render-only — dropped, per the break_grasp port.)
//   :501 this.finishRoundClothes()    — game.js:509-511: round===2 -> sprites
//          wearDamage?.(3). Sprite clothing wear is RENDER-ONLY — dropped
//          (same call, same treatment, as ko()'s :488). tu.round2-no-extra-
//          calls pins the drop: round 2 records exactly one call.
//   :503 this.hud.announce('Time!', 'ko') — the ONLY recorded call.
//   :504 const ra = a.hp / a.maxHp, rb = b.hp / b.maxHp — RATIOS, not raw hp.
//   :505 this.phase = 'ko'; this.pf = 0 — no slow/hitstop/shake (unlike ko()).
//   :506 if (Math.abs(ra - rb) < 0.001) { koWinner = koLoser = null } — STRICT <;
//        the exact-0.001 pair (natsuko hp 1 vs rensei hp 0, both /1000.../950)
//        lands on the winner branch, pinning < against <=.
//   :507 else { koWinner = ra > rb ? a : b; koLoser = ra > rb ? b : a }
//
// Vector shape (one JSON line per scenario):
//   {id, t:'tu', p1, p2, seed,
//    setup:{f0:{...}, f1:{...}, match:{phase?,round?,grasp?,hitstop?,punch?,combo?}},
//    ops:[{op:'time-up'} | {op:'seed',who,fields} | {op:'seed-match',fields}],
//    rngBefore, rngAfter,
//    post:{f:[hitSnap(31 keys),hitSnap(31 keys)], match:matchSnap(18 keys), calls}}
//
// hitSnap gains TWO keys over probe_projupdate's (buffer/frozen booleans,
// after buffs) so breakGrasp's unconditional clearing is observable; the
// setup seeds them as flags (grasp_parity's seedF shapes: buffer
// {x:1,btn:'A',t:5}, frozenEvade {x:1,evade:true}).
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
settings.shake = true; // shakeT/shakeMag observable — timeUp must NOT touch them
settings.flash = true;

// --- ctx stubs: same surface as probe_projupdate.mjs. timeUp reaches only
// hud.announce (+ breakGrasp, which calls nothing); the recorder exists to
// PROVE the stream is exactly that one call and nothing else.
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

// --- snapshots (probe_projupdate.mjs's, hitSnap gains buffer/frozen) ---
const BUFF_KEYS = ['armor', 'atk', 'atkdown', 'blind', 'deduce', 'evade', 'focus', 'poison', 'regen', 'speed'];
const buffsSnap = (f) => BUFF_KEYS
  .filter((k) => f.buffs[k] && f.buffs[k].t > 0)
  .map((k) => [k, f.buffs[k].t, f.buffs[k].mag]);

const hitSnap = (f) => ({
  hp: f.hp, rage: f.rage, rageT: f.rageT,
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy,
  facing: f.facing, state: f.state, sf: f.sf, mf: f.mf,
  move: f.move ? f.move.name : null,
  moveGraspRelease: f.move && f.move.graspRelease !== undefined && f.move.graspRelease !== null ? f.move.graspRelease : null,
  moveLaunch: !!(f.move && f.move.launch),
  stun: f.stun, hitCount: f.hitCount, lastHitF: f.lastHitF,
  hitDoneFrame: f.hitDoneFrame === undefined ? -1 : f.hitDoneFrame,
  flash: f.flash, combo: f.combo, afterimage: f.afterimage,
  countering: !!f.countering, disarmed: !!f.disarmed, hidden: !!f.hidden,
  hitShake: f.hitShake === undefined ? 0 : f.hitShake,
  weaponDrop: !!f.weaponDrop, crouchGuard: !!f.crouchGuard,
  buffs: buffsSnap(f),
  buffer: !!f.buffer, frozen: !!f.frozenEvade,
});

const matchSnap = (m) => ({
  phase: m.phase, round: m.round, pf: m.pf,
  hitstop: m.hitstop, freeze: m.freeze, slow: m.slow,
  shakeT: m.shakeT, shakeMag: m.shakeMag,
  punch: m.punch === undefined ? 0 : m.punch,
  combo: [m.combo[0], m.combo[1]], firstBlood: !!m.firstBlood,
  koWinner: m.koWinner ? m.koWinner.side : null,
  koLoser: m.koLoser ? m.koLoser.side : null,
  rngCalls: m.rng.calls,
  projectiles: m.projectiles.map((p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc, dead: !!p.dead })),
  pillars: m.pillars.map((p) => ({ owner: p.owner.side, x: p.x, z: p.z, t: p.t, id: p.sp.id })),
  drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
  grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
});

// --- seeding (probe_projupdate.mjs's, + buffer/frozen flags + grasp) ---
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'facing', 'state', 'sf', 'mf', 'stun',
  'hitCount', 'lastHitF', 'hitDoneFrame', 'flash', 'combo', 'afterimage', 'hp', 'rage', 'rageT'];

function resolveMove(lit) {
  if (lit === null || lit === undefined) return lit;
  const { defSpecial, ...rest } = lit;
  const m = { ...rest };
  if (defSpecial) {
    const [fid, spId] = defSpecial.split('.');
    const f = BY_ID[fid];
    const sp = (f.specials || []).find((s) => s.id === spId) || (f.super && f.super.id === spId ? f.super : null);
    if (!sp) throw new Error(`no special ${spId} on ${fid}`);
    m.def = sp;
  }
  return m;
}

function seedFighter(f, s) {
  for (const k of FIELDS) if (s[k] !== undefined) f[k] = s[k];
  if (s.move !== undefined) f.move = s.move === null ? null : resolveMove(s.move);
  if (s.buffs !== undefined) f.buffs = JSON.parse(JSON.stringify(s.buffs));
  if (s.intent !== undefined) f.intent = { x: s.intent.x ?? 0, up: !!s.intent.up, down: !!s.intent.down, btn: s.intent.btn ?? null };
  if (s.generalInvuln !== undefined) f.generalInvuln = s.generalInvuln;
  if (s.countering !== undefined) f.countering = !!s.countering;
  if (s.disarmed !== undefined) f.disarmed = !!s.disarmed;
  if (s.hidden !== undefined) f.hidden = !!s.hidden;
  // grasp_parity's seedF shapes — the gate compares Some/None only.
  if (s.buffer !== undefined) f.buffer = s.buffer ? { x: 1, btn: 'A', t: 5 } : null;
  if (s.frozen !== undefined) f.frozenEvade = s.frozen ? { x: 1, evade: true } : null;
}

function applyMatchSeed(m, s) {
  if (s.phase !== undefined) m.phase = s.phase;
  if (s.round !== undefined) m.round = s.round;
  // [attIdx, defIdx] -> the live grasp record (catchGrasp's {att, def} shape,
  // game.js:268). Mirrors the grasp gate's seed-match mapping.
  if (s.grasp !== undefined) {
    m.grasp = s.grasp === null ? null : { att: m.f[s.grasp[0]], def: m.f[s.grasp[1]] };
  }
  if (s.hitstop !== undefined) m.hitstop = s.hitstop;
  if (s.punch !== undefined) m.punch = s.punch;
  if (s.combo !== undefined) { m.combo[0] = s.combo[0]; m.combo[1] = s.combo[1]; }
}

const BASE = {
  f0: { x: -1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: 1, state: 'idle', sf: 0, mf: 0 },
  f1: { x: 1.2, y: 0, z: 0, vx: 0, vy: 0, vz: 0, facing: -1, state: 'idle', sf: 0, mf: 0 },
};

function scenario(id, p1, p2, setup, opsIn) {
  const { ctx, calls } = makeCtx();
  const m = new Match({ p1: BY_ID[p1], p2: BY_ID[p2], seed: 4242, cpu: [false, false], rounds: 2, timer: 60 }, ctx);
  const setupResolved = {
    f0: { ...BASE.f0, ...(setup.f0 ?? {}) },
    f1: { ...BASE.f1, ...(setup.f1 ?? {}) },
    match: setup.match ?? {},
  };
  seedFighter(m.f[0], setupResolved.f0);
  seedFighter(m.f[1], setupResolved.f1);
  applyMatchSeed(m, setupResolved.match);
  // The constructor's traffic is not part of the ops' stream; rngBefore IS.
  calls.length = 0;
  const rngBefore = m.rng.calls;
  const ops = opsIn.map((op) => {
    if (op.op === 'time-up') return { op: 'time-up' };
    return op; // seed / seed-match as written
  });
  for (const op of ops) {
    if (op.op === 'time-up') {
      m.timeUp();
    } else if (op.op === 'seed') {
      seedFighter(m.f[op.who], op.fields);
    } else if (op.op === 'seed-match') {
      applyMatchSeed(m, op.fields);
    } else {
      throw new Error(`unknown op: ${op.op}`);
    }
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'tu', p1, p2, seed: 4242,
    setup: setupResolved,
    ops, rngBefore, rngAfter,
    post: { f: [hitSnap(m.f[0]), hitSnap(m.f[1])], match: matchSnap(m), calls },
  });
}

// ===================== winner selection (tu.draw / p1 / p2 / ratio) =====================

// 1. equal ratios (500/1000 = 475/950 = 0.5) -> |ra-rb| = 0 < 0.001 -> draw:
//    koWinner/koLoser null, phase ko, pf 0, one announce, rng pure.
scenario('tu.draw-equal', 'natsuko', 'rensei',
  { f0: { hp: 500 }, f1: { hp: 475 } },
  [{ op: 'time-up' }]);

// 2. p1 ratio clearly higher (0.7 vs ~0.6316) -> koWinner p1, koLoser p2.
scenario('tu.p1-wins', 'natsuko', 'rensei',
  { f0: { hp: 700 }, f1: { hp: 600 } },
  [{ op: 'time-up' }]);

// 3. p2 ratio higher (0.3 vs ~0.4211) -> koWinner p2, koLoser p1.
scenario('tu.p2-wins', 'natsuko', 'rensei',
  { f0: { hp: 300 }, f1: { hp: 400 } },
  [{ op: 'time-up' }]);

// 4. RATIO not RAW hp: f0 900/1000 = 0.9 vs f1 890/950 ~= 0.93684 — raw hp
//    favors p1 (900 > 890) but the ratio favors p2 -> koWinner p2. Pins the
//    hp/maxHp division against a raw-hp port.
scenario('tu.ratio-not-raw', 'natsuko', 'rensei',
  { f0: { hp: 900 }, f1: { hp: 890 } },
  [{ op: 'time-up' }]);

// ===================== the 0.001 draw threshold (strict <) =====================

// 5. EXACT threshold: 1/1000 = 0.001 vs 0/950 = 0.0 -> |ra-rb| is the double
//    0.001 EXACTLY -> '< 0.001' is FALSE -> winner branch: koWinner p1 (0.001
//    > 0). A '<=' port would draw here; this vector fails it.
scenario('tu.threshold-exact', 'natsuko', 'rensei',
  { f0: { hp: 1 }, f1: { hp: 0 } },
  [{ op: 'time-up' }]);

// 6. just UNDER: 500/1000 = 0.5 vs 474.5/950 ~= 0.49947 -> diff ~= 0.000526
//    < 0.001 -> draw.
scenario('tu.threshold-just-under', 'natsuko', 'rensei',
  { f0: { hp: 500 }, f1: { hp: 474.5 } },
  [{ op: 'time-up' }]);

// 7. just OVER: 500/1000 = 0.5 vs 474/950 ~= 0.49895 -> diff ~= 0.0010526
//    > 0.001 -> koWinner p1. (5+6+7 bracket the threshold from both sides.)
scenario('tu.threshold-just-over', 'natsuko', 'rensei',
  { f0: { hp: 500 }, f1: { hp: 474 } },
  [{ op: 'time-up' }]);

// ===================== breakGrasp interlock (tu.with-grasp / no-grasp) =====================

// 8. WITH a live grasp: f0 graspHold (att) + f1 grasped (def), both with
//    buffer/frozenEvade/countering planted, f0 carrying a live move + vx 2.5
//    + sf 7, f1 vx -1.5 + sf 3. timeUp -> breakGrasp: buffers/frozen cleared
//    on BOTH, toNeutral on BOTH (idle, sf 0, move null, countering false, vx
//    0), grasp null. Winner by ratio (600/1000 = 0.6 > 500/950 ~= 0.5263) ->
//    p1. The ONLY call is the announce.
scenario('tu.with-grasp', 'natsuko', 'rensei',
  {
    f0: { hp: 600, state: 'graspHold', buffer: true, frozen: true, countering: true, move: { name: 'seed' }, vx: 2.5, sf: 7 },
    f1: { hp: 500, state: 'grasped', buffer: true, frozen: true, countering: true, vx: -1.5, sf: 3 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'time-up' }]);

// 9. NO grasp + countering planted: breakGrasp's early return precedes ALL
//    writes -> f1's countering/buffer/frozen SURVIVE timeUp. Counter-scenario
//    to 8 (the clearing is conditional on the grasp existing). Winner p2
//    (0.3 vs ~0.4211).
scenario('tu.no-grasp-counter-survives', 'natsuko', 'rensei',
  { f0: { hp: 300 }, f1: { hp: 400, countering: true, buffer: true, frozen: true } },
  [{ op: 'time-up' }]);

// ===================== render-only drop + zero-hp edge =====================

// 10. round 2: finishRoundClothes (game.js:509-511) would wear the sprites —
//     render-only, dropped. The post is IDENTICAL to tu.p1-wins except
//     round=2, and the stream is still exactly one announce: the drop proof.
scenario('tu.round2-no-extra-calls', 'natsuko', 'rensei',
  { f0: { hp: 700 }, f1: { hp: 600 }, match: { round: 2 } },
  [{ op: 'time-up' }]);

// 11. both hp 0: 0/1000 = 0/950 = 0 -> diff 0 -> draw (a double-KO timeout).
scenario('tu.both-zero-draw', 'natsuko', 'rensei',
  { f0: { hp: 0 }, f1: { hp: 0 } },
  [{ op: 'time-up' }]);