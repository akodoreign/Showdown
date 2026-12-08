// probe_ai.mjs — U2 oracle probe: the CPU opponent (js/ai.js) inside Match.step.
//
// Records JSONL vectors of CPU-controlled fights on the real js/game.js Match
// (game.js:31 ctor, :116 think, :185 readHumans null, :367 noteBlock). Every
// frame carries the probe_step.mjs frameSnap PLUS an `ai` array (one aiSnap per
// side, null for a human side): the decision state (hold/holdT/guardT/queued/
// cooldowns/flankZ/...) and the full intent think() returned. The AI shares the
// Match rng (ADR-007), so rngCalls per frame pins the draw order.
//
// Vector schema: probe_step.mjs's, with `cpu: [cpu1, cpu2]` (the Match gets
// `{1: cpu1, 2: cpu2}` — game.js:31 indexes opts.cpu by side number).
//
// Run:  node rust/tools/probe_ai.mjs > rust/crates/sim/tests/ai-vectors.jsonl
// Gate: rust/crates/sim/tests/step_parity.rs (ai_* tests).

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

// --- AI snapshot ------------------------------------------------------------
const intentSnap = (r) => ({
  x: r.x ?? 0, up: !!r.up, down: !!r.down, btn: r.btn ?? null, motion: r.motion ?? null,
  strength: r.strength, dash: r.dash ?? 0, superReq: !!r.superReq, evade: !!r.evade,
  depth: r.depth ?? null,
});
const aiSnap = (a) => a ? ({
  d: a.d, style: a.style,
  hold: a.hold ? ('down' in a.hold ? { x: a.hold.x, down: !!a.hold.down } : { x: a.hold.x }) : null,
  holdT: a.holdT, guardT: a.guardT, guardLow: !!a.guardLow,
  queued: a.queued ? a.queued.btn : null,
  opBlocks: a.opBlocks, superCd: a.superCd, graspWalk: a.graspWalk, lateralRead: a.lateralRead,
  cancelled: !!a.cancelled, flankZ: a.flankZ ?? null, flankTicks: a.flankTicks ?? 0,
  cd: Object.fromEntries(Object.keys(a.cd).sort().map((k) => [k, a.cd[k]])),
  last: a._last ? intentSnap(a._last) : null,
}) : null;
const frameSnapAI = (m, c) => {
  const s = frameSnap(m, c);
  if (m.ai.some(Boolean)) s.ai = m.ai.map(aiSnap);
  return s;
};

// --- scenario driver --------------------------------------------------------
function scenario(id, p1, p2, optsIn, setup, script, seedFighters = true) {
  const opts = { seed: 4242, cpu: [false, false], rounds: 2, timer: 60, training: false, ...optsIn };
  let padState = { 1: { raw: {}, pressed: {} }, 2: { raw: {}, pressed: {} } };
  const input = {
    poll() {}, rumble() {},
    pressed: (p, name) => !!(padState[p] && padState[p].pressed && padState[p].pressed[name]),
    cur: { 1: {}, 2: {} },
  };
  const { ctx, calls } = makeCtx(input);
  const trainingOpt = opts.training === 'basic' ? true : opts.training === 'rage' ? 'rage' : false;
  const m = new Match(
    { p1: BY_ID[p1], p2: BY_ID[p2], seed: opts.seed, cpu: { 1: opts.cpu[0], 2: opts.cpu[1] }, difficulty: opts.difficulty ?? 4, rounds: opts.rounds, timer: opts.timer, training: trainingOpt },
    ctx,
  );
  const setupResolved = {
    f0: { ...BASE.f0, ...(setup.f0 ?? {}) },
    f1: { ...BASE.f1, ...(setup.f1 ?? {}) },
    match: setup.match ?? {},
    drops: setup.drops ?? [],
    train: setup.train ?? null,
  };
  if (seedFighters) {
    seedFighter(m.f[0], setupResolved.f0);
    seedFighter(m.f[1], setupResolved.f1);
  }
  applyMatchSeed(m, setupResolved.match);
  seedDrops(m, setupResolved.drops);
  if (setupResolved.train !== null) seedTrain(m, setupResolved.train);
  calls.length = 0;
  const rngBefore = m.rng.calls;
  const frames = [];
  for (let k = 0; k < script.length && !m.over; k++) {
    const sc = script[k];
    padState = {
      1: { raw: sc.p1?.raw || {}, pressed: sc.p1?.pressed || {} },
      2: { raw: sc.p2?.raw || {}, pressed: sc.p2?.pressed || {} },
    };
    input.cur[1] = padState[1].raw;
    input.cur[2] = padState[2].raw;
    m.step();
    frames.push(frameSnapAI(m, calls.splice(0)));
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'step', p1, p2, seed: opts.seed, cpu: opts.cpu, rounds: opts.rounds,
    timer: opts.timer, training: opts.training, difficulty: opts.difficulty ?? 4,
    seedFighters, setup: setupResolved, script, rngBefore, rngAfter, frames,
  });
}

const FIGHT = { match: { phase: 'fight', pf: 100, clock: 60 } };
// p1 human scripts (p1 faces right at spawn: "back" = left).
const holdBack = (n) => Array.from({ length: n }, () => frame(pad({ left: true }), NEUTRAL));
const holdBackLow = (n) => Array.from({ length: n }, (_, k) => frame(pad({ left: true, down: k % 90 < 45 }), NEUTRAL));
const masher = (n) => Array.from({ length: n }, (_, k) =>
  frame(pad({ right: k % 40 < 12 }, k % 23 === 0 ? { A: true } : k % 37 === 0 ? { C: true } : k % 51 === 0 ? { B: true } : {}), NEUTRAL));

// 1-2. CPU vs CPU from the constructor (intro -> fight -> rounds): the full
//      loop incl. the ctor's two style draws (rngBefore) and the null-human path.
scenario('ai.cpu-cpu.full-a', 'rensei', 'akuro', { seed: 4242, cpu: [true, true], difficulty: 4 }, {}, neutralFrames(600), false);
scenario('ai.cpu-cpu.full-b', 'sayo', 'yasurugi', { seed: 777, cpu: [true, true], difficulty: 2 }, {}, neutralFrames(600), false);
// 3-4. Game plans head to head from the fight phase (keepaway vs power; rushdown vs keepaway).
scenario('ai.cpu-cpu.keepaway-power', 'natsuko', 'katsuo', { seed: 9001, cpu: [true, true], difficulty: 1 }, FIGHT, neutralFrames(240));
scenario('ai.cpu-cpu.rush-keepaway', 'mitsue', 'tamotsu', { seed: 31337, cpu: [true, true], difficulty: 3 }, FIGHT, neutralFrames(240));
// 5. CPU side 2 vs a turtling human: noteBlock (game.js:367) feeds opBlocks -> grasp approach.
scenario('ai.cpu2.vs-turtle', 'shizue', 'chihaya', { seed: 2024, cpu: [false, true], difficulty: 4 }, FIGHT, holdBackLow(240));
// 6. CPU side 1 vs a mashing human: blockstun punish queue, judged blocks, whiff punish.
scenario('ai.cpu1.vs-masher', 'sachiko', 'yosai', { seed: 555, cpu: [true, false], difficulty: 4 }, FIGHT, masher(240));
// 7. Rage training: both raging -> the super branch (ai.js:218-222).
scenario('ai.cpu-cpu.rage', 'haruki', 'shogen', { seed: 8080, cpu: [true, true], difficulty: 3, training: 'rage' }, FIGHT, neutralFrames(240));
// 8. Late clock + hp deficit: `urgent` aggression (ai.js:247); human holds back.
scenario('ai.cpu2.urgent', 'gendo', 'katsuo', { seed: 1234, cpu: [false, true], difficulty: 2 },
  { match: { phase: 'fight', pf: 100, clock: 20 }, f1: { hp: 300 } }, holdBack(200));
// 9. Seeded Rage with the timer nearly out (rageT < 90): the super branch
//    (ai.js:218-222 — superReq + superCd 1500..2399) fires.
scenario('ai.cpu-cpu.super', 'shizue', 'rensei', { seed: 4040, cpu: [true, true], difficulty: 4 },
  { match: { phase: 'fight', pf: 100, clock: 60 }, f0: { x: -0.9, rage: 100, rageT: 80 }, f1: { x: 0.9, rage: 100, rageT: 80 } }, neutralFrames(160));
