// probe_grab.mjs — U1-P8 grab-parity vectors (updateGrasp throw machine + tryGrab specials).
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, seeds
// both fighters + (for the ug.* group) the grasp record directly through the
// setup block (applyMatchSeed's grasp: [attIdx, defIdx] — the same shape the
// input loop leaves behind), runs an op list (update-grasp / try-grab /
// set-press / set-breakpress / seed / seed-match) and records the post-op
// state of both fighters + Match.grasp (as SIDES, the record-sim.mjs:170
// schema) + the ordered hook call stream. This gates matchsim.rs
// Match::update_grasp + Match::try_grasp against the JS oracle. Regenerate
// after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_grab.mjs > rust/crates/sim/tests/grab-vectors.jsonl
//
// updateGrasp() (game.js:283-309): state-mismatch guard -> breakGrasp (:285);
//   alignGrasp (:286); the defender's break window (:288 — def.sf <= 10 AND
//   ('A' this frame OR the grasp.breakPress latch); def wins simultaneous
//   decisions) -> breakGrasp + 'Throw Break!' popup + throwBreak emit (:289-
//   291); the attacker's press (:294 — live 'C' intent else grasp.press);
//   no press -> hold, or silent timeout break at att.sf >= 45 (:295-298);
//   else the RELEASE (:299-308): grasp nulled, dir = Math.sign(press.x) || 1
//   (±0/NaN coalesce to +1), negative dir PIVOTS the pair by swapping x (no
//   clamp — "including at a wall"), facings flip, the throw move is mutated
//   (graspRelease = dir, launch = true), att jumps to state 'attack' with
//   mf = sf = startup + active, hit() resolves the TOSS, and a knockdown
//   victim's vx/vy are OVERWRITTEN (att.facing * 6/60, 6/60) read AFTER hit.
//   pickFrame (:308) is render-only — the port drops it.
// tryGrab(f, sp) (game.js:622-636): phase-ko no-op; opponent BY SIDE; five
//   guards (|dz| >= MELEE_DEPTH .50, |dx| > (sp.range ?? 1), !grounded,
//   invuln > 0 — the GETTER, knockdown/down/getup/ko); dmg = sp.dmg *
//   dmgMul / defense; hp max(0) + flash 6; wearDamage render-only (dropped);
//   drain heal (truthy sp.drain); popup (sp.name, sp.color ?? 0xffffff);
//   sparks render-only; sfx 'slam' + shake(10) + hitstop ASSIGN 12; lethal
//   path returns through ko(f, o, {name: sp.id}); else the victim is knocked
//   down (sf 0, vy 6/60, vx facing * 2/60) and repositioned (x = f.x +
//   facing * 0.6, z = f.z) and the 4-key hit emit fires ({attacker,
//   defender, dmg: Math.round, move: sp.id} — no super/counter keys).
//
// THROW — the seeded throw-move literal (the att.move updateGrasp mutates and
//   hit resolves): the probe_hit MD field set (name/dmg/hits/guard/hs/bs/
//   push/stop/heavy/special/super/knock/launch/kick/unblockable/guardBreak/
//   armor) + the :305 reads (startup/active/recovery) + guard 'throw' +
//   knock true by default (the :307 overwrite needs the knockdown state;
//   ug.release.no-knock flips it).
//
// The fighter snapshot adds two fields over probe_hit's hitSnap:
//   moveGraspRelease (f.move.graspRelease, null-normalized) and moveLaunch
//   (!!f.move.launch) — the :304 mutations are sim-visible (hit :339 reads
//   graspRelease for the toss flag), so the vectors must pin them.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'grab', p1, p2, seed,
//    setup:{f0:{...hit-gate FIELDS + move/intent/generalInvuln...},
//           f1:{...}, match:{phase?,grasp?,hitstop?,punch?,combo?}},
//    ops:[{op:'update-grasp'} | {op:'try-grab',who,special,specialOf?}
//         | {op:'set-press',x,btn} | {op:'set-breakpress'}
//         | {op:'seed',who,fields} | {op:'seed-match',fields}, ...],
//    rngBefore, rngAfter,
//    post:{f:[hitSnap+2, hitSnap+2],
//          match:{phase,round,pf,hitstop,freeze,slow,shakeT,shakeMag,punch,
//                 combo,firstBlood,koWinner,koLoser,rngCalls,projectiles,drops,grasp},
//          calls:[[name, ...args], ...]}}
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
settings.shake = true; // shakeT/shakeMag observable (tryGrab :631 shake(10))
settings.flash = true;

// --- ctx stubs: same surface as probe_hit.mjs. The live-fighter stub's
// sprite carries a no-op wearDamage(), so tryGrab :628 is safe AND silent
// (render-only — the Rust port drops it; the vectors prove nothing records).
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

// --- snapshots (probe_hit.mjs's, + the two move-mutation fields) ---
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
});

const projSnap = (p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc, dead: !!p.dead });

const matchSnap = (m) => ({
  phase: m.phase, round: m.round, pf: m.pf,
  hitstop: m.hitstop, freeze: m.freeze, slow: m.slow,
  shakeT: m.shakeT, shakeMag: m.shakeMag,
  punch: m.punch === undefined ? 0 : m.punch,
  combo: [m.combo[0], m.combo[1]], firstBlood: !!m.firstBlood,
  koWinner: m.koWinner ? m.koWinner.side : null,
  koLoser: m.koLoser ? m.koLoser.side : null,
  rngCalls: m.rng.calls,
  projectiles: m.projectiles.map(projSnap),
  drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
  grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
});

// --- seeding (probe_hit.mjs's, intent gains btn — updateGrasp reads it) ---
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'facing', 'state', 'sf', 'mf', 'stun',
  'hitCount', 'lastHitF', 'hitDoneFrame', 'flash', 'combo', 'afterimage', 'hp', 'rage', 'rageT'];

const findSpecial = (fighterId, spId) => {
  const f = BY_ID[fighterId];
  const sp = (f.specials || []).find((s) => s.id === spId) || (f.super && f.super.id === spId ? f.super : null);
  if (!sp) throw new Error(`no special ${spId} on ${fighterId}`);
  return sp;
};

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
  if (s.intent !== undefined) f.intent = { x: s.intent.x ?? 0, up: !!s.intent.up, down: !!s.intent.down, btn: s.intent.btn ?? null };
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

// THROW — the seeded throw-move literal (see the header). knock defaults
// TRUE so the release vectors exercise the :307 knockdown overwrite. frames
// exists only so JS's pickFrame (:308, render-only — the port drops it)
// cannot crash on the attack state; the values never reach a snapshot.
const THROW = (over) => ({
  name: 'probeGrab', guard: 'throw', dmg: 150, hits: 1,
  hs: 16, bs: 12, push: 0.8, stop: 8,
  heavy: false, special: false, super: false,
  knock: true, launch: false, kick: false,
  unblockable: false, guardBreak: false, armor: false,
  startup: 6, active: 4, recovery: 26,
  frames: ['grab_w', 'grab_s'],
  ...over,
});

// BASE — position defaults (probe_hit's).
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
  // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
  // the ops' stream; rngBefore IS (the constructor's one draw).
  calls.length = 0;
  const rngBefore = m.rng.calls;
  const ops = opsIn.map((op) => {
    if (op.op === 'try-grab') {
      return { op: 'try-grab', who: op.who, special: op.special, specialOf: op.specialOf ?? null };
    }
    if (op.op === 'set-press') {
      return { op: 'set-press', x: op.x ?? 0, btn: op.btn ?? null };
    }
    return op; // update-grasp / set-breakpress / seed / seed-match as written
  });
  for (const op of ops) {
    if (op.op === 'update-grasp') {
      m.updateGrasp();
    } else if (op.op === 'try-grab') {
      m.tryGrab(m.f[op.who], findSpecial(op.specialOf ?? m.f[op.who].def.id, op.special));
    } else if (op.op === 'set-press') {
      m.grasp.press = { x: op.x, btn: op.btn };
    } else if (op.op === 'set-breakpress') {
      m.grasp.breakPress = true;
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
    id, t: 'grab', p1, p2, seed: 4242,
    setup: setupResolved,
    ops, rngBefore, rngAfter,
    post: { f: [hitSnap(m.f[0]), hitSnap(m.f[1])], match: matchSnap(m), calls },
  });
}

// ============================ updateGrasp (ug.*) ============================
// Grasp seeded directly (match.grasp [0,1] + the graspHold/grasped states) —
// the state catchGrasp leaves behind, without its guards. att f0 faces +1 at
// x -1.0; def f1 at x 0.5. alignGrasp moves def.x to -0.44 and def.facing to
// -1 every frame, so the hold vectors pin the aligned positions.

// 1. hold.noop: def.sf 20 (break window expired), att.sf 5 (< 45), no press
//    and no btns -> ALIGN ONLY: def.x -0.44, att.x -1.0, def.z = att.z (0.1
//    planted vs 0.3), def.facing -1; every sf/velocity untouched; ZERO calls.
scenario('ug.hold.noop', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, z: 0.1, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, z: 0.3, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 2. break.a-btn: def.sf 5 <= 10 AND def.intent.btn 'A' -> breakGrasp +
//    popup(2, 'Throw Break!', 0xffffff) + emit throwBreak {attacker,
//    defender, side: def.side}. Both toNeutral (att LOSES the throw move —
//    toNeutral clears it; graspHold/grasped are both in the breakGrasp list),
//    grasp null. The order popup-then-emit is pinned (:290-291).
scenario('ug.break.a-btn', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 5, intent: { x: 0, btn: 'A' } },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 3. break.latch: no btn, but the input loop latched grasp.breakPress (the
//    set-breakpress op) -> the SAME stream as break.a-btn (the || arm).
scenario('ug.break.latch', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 5 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'set-breakpress' }, { op: 'update-grasp' }]);

// 4. break.edge-10: def.sf EXACTLY 10 -> break (the <= is inclusive).
scenario('ug.break.edge-10', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 10, intent: { x: 0, btn: 'A' } },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 5. break.expired-11: def.sf 11 + btn 'A' -> the window is EXPIRED: no
//    break, no press -> hold (att.sf 5 < 45). Align only, ZERO calls — the
//    boundary pair with edge-10.
scenario('ug.break.expired-11', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 11, intent: { x: 0, btn: 'A' } },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 6. timeout.edge-44: att.sf 44 < 45, def.sf 20, no press -> hold. ZERO calls.
scenario('ug.timeout.edge-44', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 44, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 7. timeout.edge-45: att.sf EXACTLY 45 -> the SILENT timeout break (>= is
//    inclusive): grasp null, both toNeutral, NO popup and NO emit (the
//    :296 breakGrasp is bare — the discriminator against break.a-btn).
scenario('ug.timeout.edge-45', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 45, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 8. release.plus: att.intent.btn 'C' with x +1 -> dir = +1 (no pivot swap).
//    grasp null; facings: att *= 1, def = -att; the move mutated (graspRelease
//    1, launch true — pinned by the snapshot fields); att state 'attack',
//    mf = sf = 6 + 4 = 10; hit resolves the TOSS (toss suppresses the evade
//    roll); knock true -> def knockdown -> :307 OVERWRITES def.vx/vy to
//    att.facing * 6/60 = 0.1 and 0.1 AFTER hit. Full hit call stream recorded.
scenario('ug.release.plus', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: 1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 9. release.minus: x -1 -> dir -1: the PIVOT swaps x (att -0.44, def -1.0 —
//    the post-align values exchange), att.facing *= -1, def.facing = -att.
//    The hit knockback reads the swapped pair (sign flips).
scenario('ug.release.minus', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: -1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 10. release.zero-x: x 0 -> Math.sign(0) = 0, `|| 1` coalesces to +1: NO
//     swap, facings unflipped (att keeps +1). The ±0 branch of the coalesce.
scenario('ug.release.zero-x', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: 0, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 11. release.latch-minus: att has NO btn, but grasp.press was latched with
//     x -1 (the set-press op — the input loop's :84-85 path) -> the release
//     fires through the LATCH with dir -1 (pivot swap).
scenario('ug.release.latch-minus', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'set-press', x: -1 }, { op: 'update-grasp' }]);

// 12. release.def-wins: def.sf 5 + btn 'A' AND att btn 'C' x +1 in the same
//     frame -> the DEFENDER's break wins (:288 precedes :294 — "defender
//     wins simultaneous decisions"): popup + throwBreak emit, both neutral,
//     NO release and NO hit.
scenario('ug.release.def-wins', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: 1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 5, intent: { x: 0, btn: 'A' } },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 13. launch-forces-knockdown: the throw move WITHOUT knock — but :304 set
//     m.launch = true, and hit :423's knockdown branch reads
//     `m.knock || m.launch || !def.grounded || heavy && m.special`, so the
//     TOSS still knocks down (launch arm) -> :307 fires (vx/vy = the
//     overwrite, NOT :424's launch values 7/60 + dir*3.2/60). Proves the
//     knockdown state on a release comes from :304's launch, not m.knock.
scenario('ug.release.launch-forces-knockdown', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW({ knock: false }), intent: { x: 1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 13b. stun-exit: the throw move carries effect.stun -> hit :422 takes the
//     STUNNED exit (state stunned, stun 30, sf 0) BEFORE the knockdown
//     branch — def is NOT knockdown -> :307's conditional is FALSE and the
//     vx/vy overwrite is SKIPPED (the planted 0/0 survive; a port that
//     overwrote unconditionally would show 0.1/0.1). The FALSE branch of
//     :307, unambiguous.
scenario('ug.release.stun-exit', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW({ effect: { stun: 30 } }), intent: { x: 1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 13c. lethal-exit: victim hp 50 < dmg -> hit :418 returns through ko(),
//     which sets def 'knockdown' with the KO physics (vx dir*4/60, vy 6/60)
//     and returns to updateGrasp :306 — :307 then sees 'knockdown' and
//     OVERWRITES ko's vx with att.facing * 6/60 (0.0667 -> 0.1). Pins the
//     ko-integration ordering: the overwrite is the LAST writer.
scenario('ug.release.lethal', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: 1, btn: 'C' } },
    f1: { x: 0.5, facing: -1, state: 'grasped', sf: 20, hp: 50 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 14. state-mismatch: the grasp record exists but def.state is 'idle' (not
//    'grasped') -> the :285 guard routes to breakGrasp: att (graspHold) goes
//    toNeutral, def KEEPS its state/sf/vx (only buffer/frozenEvade clear —
//    toNeutral is conditional on the grasp states), grasp null, ZERO calls.
scenario('ug.state-mismatch', 'natsuko', 'rensei',
  {
    f0: { x: -1.0, facing: 1, state: 'graspHold', sf: 5, move: THROW() },
    f1: { x: 0.5, facing: -1, state: 'idle', sf: 20, vx: 1.5 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// 15. release.wall-pivot: att seeded at x -7.0 facing +1, def at -6.2 ->
//    align clamps def.x_raw (-6.44) to -6.2 and PULLS att back to -6.76
//    (the wall slide, OUT of bounds — alignGrasp never clamps att). dir -1
//    pivots: att.x -6.2, def.x -6.76 — the swap does NOT re-clamp ("including
//    at a wall", :301), so def ends out of bounds. A clamping port diverges.
scenario('ug.release.wall-pivot', 'natsuko', 'rensei',
  {
    f0: { x: -7.0, z: 0, facing: 1, state: 'graspHold', sf: 5, move: THROW(), intent: { x: -1, btn: 'C' } },
    f1: { x: -6.2, z: 0, facing: -1, state: 'grasped', sf: 20 },
    match: { grasp: [0, 1] },
  },
  [{ op: 'update-grasp' }]);

// ============================= tryGrab (tg.*) =============================
// Attacker f0 (natsuko, side 1) at x -1.2 facing +1; victim f1 (rensei) at
// x -0.5 -> dx 0.7 (inside trollbreaker's range 1.0), dz 0. trollbreaker:
// dmg 150, no drain, no color (popup 0xffffff). drainblood (katsuo): dmg
// 120, range 1.1, drain 0.6, color 0xb0101a.

// 16. normal.trollbreaker: the full landing — dmg = 150 * dmgMul / defense
//     off o.hp (max 0), flash 6, popup(2, 'Troll-Breaker', 0xffffff), sfx
//     'slam', shake 10 (shakeT/shakeMag), hitstop ASSIGN 12, def knocked
//     down (state, sf 0, vy 6/60, vx facing * 2/60) and repositioned
//     (x = f.x + facing * 0.6 = -0.6, z = f.z), 4-key hit emit with the
//     ROUNDED dmg. No rng draws (tryGrab never draws; no ko here).
scenario('tg.normal.trollbreaker', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 17. range.at-edge: dx EXACTLY 1.0 -> the > is EXCLUSIVE, the grab LANDS.
scenario('tg.range.at-edge', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.2, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 18. range.over: dx 1.01 -> rejected: EVERYTHING survives (hp, state, sf,
//     positions), zero calls, hitstop/shake untouched — the guard returns
//     before any write.
scenario('tg.range.over', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.19, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 19. range.sp-1-1: katsuo + drainblood (range 1.1): dx 1.05 -> LANDS. The
//     default-1 port would reject; this proves sp.range is read per special.
//     Also pins the drain heal (no clamp here) + the 0xb0101a popup color.
scenario('tg.range.sp-1-1', 'katsuo', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.15, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'drainblood' }]);

// 20. depth.edge-50: |dz| EXACTLY 0.5 -> >= MELEE_DEPTH rejects.
scenario('tg.depth.edge-50', 'natsuko', 'rensei',
  { f0: { x: -1.2, z: 0, facing: 1 }, f1: { x: -0.5, z: 0.5, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 21. depth.pass-49: |dz| 0.49 < 0.5 -> LANDS (the boundary pair with 20).
scenario('tg.depth.pass-49', 'natsuko', 'rensei',
  { f0: { x: -1.2, z: 0, facing: 1 }, f1: { x: -0.5, z: 0.49, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 22. grounded.air: victim y 1.0 -> !grounded (the getter: y <= 0.0001 &&
//     vy <= 0) -> rejected, everything survives.
scenario('tg.grounded.air', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, y: 1.0, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 23. invuln.general: victim generalInvuln 5 -> the invuln GETTER reads 5 >
//     0 -> rejected (state idle: no evade-frame contribution — unambiguous).
scenario('tg.invuln.general', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, facing: -1, generalInvuln: 5, sf: 3, vx: 1.0 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 24-27. state.knockdown/down/getup/ko: the four unthrowable states ->
//     rejected. sf 3 + vx 1.0 planted and SURVIVING (the guard precedes all
//     writes) — unambiguous like the catch gate's state loop.
for (const st of ['knockdown', 'down', 'getup', 'ko']) {
  scenario(`tg.state.${st}`, 'natsuko', 'rensei',
    { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, state: st, sf: 3, vx: 1.0, facing: -1 } },
    [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);
}

// 28. phase-ko: the match is in the KO phase -> the :623 guard: TOTAL no-op
//     (not even the side lookup matters — everything survives).
scenario('tg.phase-ko', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, facing: -1 }, match: { phase: 'ko' } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 29. lethal: victim hp 50 < dmg -> hp floors at 0 and the :632 path runs
//     ko(f, o, {name: sp.id}) — the blank-move literal (launch/super falsy):
//     phase 'ko', koWinner/koLoser, the ko emit/announce/sfx/voice/shake
//     stream, hitstop 26 (ko's ASSIGN over tryGrab's 12). tryGrab's own
//     popup/slam/shake-10/hitstop-12 fire FIRST (the ko path is after :627-
//     631) — the recorded call order pins that.
scenario('tg.lethal', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: -0.5, facing: -1, hp: 50 } },
  [{ op: 'try-grab', who: 0, special: 'trollbreaker' }]);

// 30. side2.attacker: the attacker is f1 (side 2) -> the opponent is f[0]
//     (`f.side === 1 ? 1 : 0`). The special comes from natsuko's roster via
//     specialOf (tryGrab(f, sp) is sp-driven, not f-driven — the JS never
//     checks the sp against the fighter). Victim f0 at x 0.5, dx 0.7.
scenario('tg.side2.attacker', 'natsuko', 'rensei',
  { f0: { x: 0.5, facing: 1 }, f1: { x: 1.2, facing: -1 } },
  [{ op: 'try-grab', who: 1, special: 'trollbreaker', specialOf: 'natsuko' }]);

// 31. drain.normal: katsuo (hp 500, maxHp 1060) + drainblood: dmg 120 *
//     dmgMul / defense, heal = dmg * 0.6 -> hp 500 + heal (UNDER maxHp — the
//     unclamped branch), popup(2, 'Drain Blood', 0xb0101a).
scenario('tg.drain.normal', 'katsuo', 'rensei',
  { f0: { x: -1.2, facing: 1, hp: 500 }, f1: { x: -0.5, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'drainblood' }]);

// 32. drain.clamp: katsuo hp 1059 (maxHp 1060) -> the heal CLAMPS to maxHp
//     (fighter.js:427 Math.min) — 1059 + heal > 1060 floors at 1060.
scenario('tg.drain.clamp', 'katsuo', 'rensei',
  { f0: { x: -1.2, facing: 1, hp: 1059 }, f1: { x: -0.5, facing: -1 } },
  [{ op: 'try-grab', who: 0, special: 'drainblood' }]);