// probe_grasp.mjs — U1-P8b2 grasp-machine parity vectors (catchGrasp/alignGrasp/breakGrasp).
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, seeds
// both fighters (position + non-default state: live move, buffer, frozenEvade,
// countering, sf, velocities, invuln), runs an op list (catch / break /
// start-round / seed-f / seed-buffer) and records the post-op state of both
// fighters + Match.grasp (as SIDES, the record-sim.mjs:170 schema) + the
// ordered hook call stream. This gates matchsim.rs Match::catch_grasp +
// Match::align_grasp + Match::break_grasp + the startRound grasp clear
// against the JS oracle. Regenerate after any change to js/game.js or
// js/roster.js:
//   node rust/tools/probe_grasp.mjs > rust/crates/sim/tests/grasp-vectors.jsonl
//
// catchGrasp(att, def) (game.js:264-274): guard = phase 'fight' + def
//   grounded + !def.invuln (the getter: EVADE covers dodge/roll only) + def
//   state not in [knockdown, down, getup, ko]; gap = (def.x - att.x) *
//   att.facing must be EXCLUSIVE in (0, 0.95). On a catch: grasp = {att, def};
//   att.state='graspHold'; def.state='grasped'; def.move=null; then for BOTH:
//   sf=0, y=vx=vy=vz=0, buffer=null, countering=false, frame=pickFrame()
//   (render-only — the port drops it); then alignGrasp.
// alignGrasp (game.js:276-281): offset = att.facing * 0.56; def.x =
//   clamp(att.x + offset, ±STAGE_HALF); att.x = def.x - offset (the WALL
//   SLIDE: att is pulled back, proven by grasp.catch.wall); def.z = att.z;
//   def.facing = -att.facing.
// breakGrasp (game.js:311-322): no-op without a grasp (a stray break never
//   touches buffers — grasp.break.no-grasp proves it). With a grasp: both
//   lose buffer/frozenEvade; ONLY fighters still in graspHold/grasped go
//   toNeutral (the release path sets att.state='attack' before hit →
//   breakGrasp, so the thrower keeps the throw — grasp.break.partial pins
//   the conditional); grasp = null. The CommandReader rebuild (:315) is input
//   plumbing and pickFrame (:318) render-only — the port drops both.
// startRound (:52) clears grasp first — grasp.start-round-clears.
// NONE of these methods draws rng, emits or touches MatchHooks (except
// start-round, whose intro voice/stamp/sfx/emit stream is recorded).
//
// Vector shape (one JSON line per scenario):
//   {id, t:'grasp', p1, p2, seed, phase,
//    setup:{f0:{x,z,y,facing,state,sf,vx,vy,vz,buffer,frozen,countering,move,invuln},
//           f1:{...same...}},
//    ops:[{op:'catch'|'break'|'start-round'|'seed-buffer'|'seed-f', who?, state?}, ...],
//    rngBefore, rngAfter,
//    post:{phase, grasp:null|{att,def}(sides),
//          a:{x,z,y,facing,state,sf,vx,vy,vz,buffer,frozen,countering,move},
//          b:{...}, calls:[[name, ...args], ...]}}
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

// --- ctx stubs: same surface as probe_drops.mjs. The grasp methods reach no
// fx/audio/hud at all — the recorder exists to PROVE that (empty call streams).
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

// Seed template: every field explicit so the vectors are self-describing.
const SEED = { x: 0, z: 0, y: 0, facing: 1, state: 'idle', sf: 0, vx: 0, vy: 0, vz: 0, buffer: false, frozen: false, countering: false, move: false, invuln: 0 };
const seedOf = (o) => ({ ...SEED, ...o });

function scenario(id, {
  p1 = 'natsuko', p2 = 'rensei', seed = 4242,
  phase = 'fight',
  setup,             // {f0: {...}, f1: {...}} — both fighters, full seeds
  ops = [],          // [{op, who?, state?}] in order
} = {}) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  match.phase = phase;
  const seedF = (f, s) => {
    f.x = s.x; f.z = s.z; f.y = s.y; f.facing = s.facing;
    f.state = s.state; f.sf = s.sf;
    f.vx = s.vx; f.vy = s.vy; f.vz = s.vz;
    f.buffer = s.buffer ? { x: 1, btn: 'A', t: 5 } : null;
    f.frozenEvade = s.frozen ? { x: 1, evade: true } : null;
    f.countering = s.countering;
    f.move = s.move ? { name: 'seed', startup: 2, active: 3, recovery: 10, dmg: 0 } : null;
    f.invuln = s.invuln; // setter -> generalInvuln (fighter.js:71)
  };
  seedF(match.f[0], seedOf(setup.f0));
  seedF(match.f[1], seedOf(setup.f1));
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to the ops alone
  for (const op of ops) {
    if (op.op === 'catch') match.catchGrasp(match.f[0], match.f[1]);
    else if (op.op === 'break') match.breakGrasp();
    else if (op.op === 'start-round') match.startRound();
    else if (op.op === 'seed-buffer') {
      for (const f of match.f) { f.buffer = { x: 1, btn: 'B', t: 5 }; f.frozenEvade = { x: -1, evade: true }; }
    } else if (op.op === 'seed-f') match.f[op.who].state = op.state;
    else throw new Error(`unknown op: ${op.op}`);
  }
  const rngAfter = match.rng.calls;
  const snapF = (f) => ({
    x: f.x, z: f.z, y: f.y, facing: f.facing, state: f.state, sf: f.sf,
    vx: f.vx, vy: f.vy, vz: f.vz,
    buffer: !!f.buffer, frozen: !!f.frozenEvade, countering: f.countering, move: !!f.move,
  });
  out({
    id, t: 'grasp', p1, p2, seed, phase, setup: { f0: seedOf(setup.f0), f1: seedOf(setup.f1) }, ops,
    rngBefore, rngAfter,
    post: {
      phase: match.phase,
      grasp: match.grasp ? { att: match.grasp.att.side, def: match.grasp.def.side } : null,
      a: snapF(match.f[0]), b: snapF(match.f[1]), calls,
    },
  });
}

// --- scenarios ----------------------------------------------------------------
// Catching positions: att f0, def f1. gap = (def.x - att.x) * att.facing in
// (0, 0.95) exclusive. offset = facing * 0.56.
//
// catch.normal: the full catch — BOTH fighters planted non-default (live move,
// buffer, countering, sf, velocities) so every zeroing/clearing assignment is
// observable. def.facing planted +1 (same as att) so the -att.facing flip is
// seen; def.z planted 0.3 vs att.z 0.1 so def.z = att.z is seen; def.move
// planted so the def-only move clear is seen (att.move survives the catch).
scenario('grasp.catch.normal', {
  setup: {
    f0: { x: -1.0, z: 0.1, facing: 1, sf: 9, vx: 0.7, buffer: true, countering: true, move: true },
    f1: { x: -0.3, z: 0.3, facing: 1, sf: 7, vx: 2.0, buffer: true, countering: true, move: true },
  },
  ops: [{ op: 'catch' }],
});
// catch.gap-zero: gap == 0 -> rejected (exclusive lower bound). Planted walk/
// sf/vx/buffer prove NOTHING changed.
scenario('grasp.catch.gap-zero', {
  setup: {
    f0: { x: -1.0, facing: 1 },
    f1: { x: -1.0, state: 'walk', sf: 3, vx: 1.5, buffer: true },
  },
  ops: [{ op: 'catch' }],
});
// catch.gap-95: gap == 0.95 EXACTLY -> rejected (>= is exclusive). x=0.0/0.95
// makes the f64 gap exact (0.95 - 0.0 is the literal itself).
scenario('grasp.catch.gap-95', {
  setup: {
    f0: { x: 0.0, z: 0.1, facing: 1 },
    f1: { x: 0.95, state: 'walk', sf: 3 },
  },
  ops: [{ op: 'catch' }],
});
// catch.gap-94: the boundary pair — gap 0.94 < 0.95 -> CAUGHT. Proves the
// rejection above is the boundary, not a blanket miss.
scenario('grasp.catch.gap-94', {
  setup: {
    f0: { x: 0.0, z: 0.1, facing: 1 },
    f1: { x: 0.94, facing: -1, sf: 2 },
  },
  ops: [{ op: 'catch' }],
});
// catch.behind: defender behind the attacker's facing -> gap negative ->
// rejected.
scenario('grasp.catch.behind', {
  setup: {
    f0: { x: 0.0, facing: 1 },
    f1: { x: -0.5, state: 'walk', sf: 2 },
  },
  ops: [{ op: 'catch' }],
});
// catch.facing-left: att faces -1, def to the LEFT in world space but RIGHT
// in facing space -> gap (0.3-1.0)*(-1) = 0.7 -> caught. The facing sign
// flips both the gap test and the align offset (-0.56).
scenario('grasp.catch.facing-left', {
  setup: {
    f0: { x: 1.0, z: 0.2, facing: -1, sf: 4 },
    f1: { x: 0.3, z: 0.0, facing: 1 },
  },
  ops: [{ op: 'catch' }],
});
// catch.wall: att at x=6.0 facing +1, def at 6.5 -> raw def.x 6.56 > STAGE_HALF
// -> clamped to 6.2 and att PULLED BACK to 6.2-0.56 (the wall slide: att.x
// moves from 6.0).
scenario('grasp.catch.wall', {
  setup: {
    f0: { x: 6.0, z: 0.0, facing: 1 },
    f1: { x: 6.5, z: 0.4 },
  },
  ops: [{ op: 'catch' }],
});
// catch.def-invuln: def.invuln = 5 (the setter -> generalInvuln; EVADE covers
// dodge/roll only, so the state is irrelevant here) -> rejected, and the
// planted sf/vx/buffer SURVIVE (the guard returns before any writes).
scenario('grasp.catch.def-invuln', {
  setup: {
    f0: { x: 0.0, facing: 1 },
    f1: { x: 0.5, invuln: 5, sf: 3, vx: 1.0, buffer: true },
  },
  ops: [{ op: 'catch' }],
});
// catch.def-airborne: def.y = 1.0 -> !grounded -> rejected.
scenario('grasp.catch.def-airborne', {
  setup: {
    f0: { x: 0.0, facing: 1 },
    f1: { x: 0.5, y: 1.0, sf: 3 },
  },
  ops: [{ op: 'catch' }],
});
// catch.state-*: the four unthrowable states -> rejected. sf=3 planted and
// surviving (EVADE has no entries for these states, so invuln stays 0 and the
// STATE list is what rejects — unambiguous).
for (const st of ['knockdown', 'down', 'getup', 'ko']) {
  scenario(`grasp.catch.state-${st}`, {
    setup: {
      f0: { x: 0.0, facing: 1 },
      f1: { x: 0.5, state: st, sf: 3, vx: 1.0 },
    },
    ops: [{ op: 'catch' }],
  });
}
// catch.phase-ko: the match is in the KO phase -> rejected even with a valid
// gap (the phase guard runs first).
scenario('grasp.catch.phase-ko', {
  phase: 'ko',
  setup: {
    f0: { x: 0.0, facing: 1 },
    f1: { x: 0.5, sf: 3 },
  },
  ops: [{ op: 'catch' }],
});
// break.both: catch, then RE-PLANT buffer/frozenEvade on both (the catch
// cleared them), then break -> both go idle (toNeutral; y=0), att.move (which
// the catch did NOT clear) is cleared by toNeutral, buffers gone, grasp null.
scenario('grasp.break.both', {
  setup: {
    f0: { x: 0.0, z: 0.2, facing: 1, sf: 4, move: true },
    f1: { x: 0.5, z: 0.3, facing: -1, sf: 6, move: true },
  },
  ops: [{ op: 'catch' }, { op: 'seed-buffer' }, { op: 'break' }],
});
// break.no-grasp: a stray break with NO active grasp -> total no-op. The
// planted buffers/frozenEvades SURVIVE (the early return precedes the loop) —
// the strongest discriminator in the set.
scenario('grasp.break.no-grasp', {
  setup: {
    f0: { state: 'walk', sf: 3, vx: 1.2, buffer: true, frozen: true, move: true },
    f1: { state: 'walk', sf: 5, buffer: true, frozen: true },
  },
  ops: [{ op: 'break' }],
});
// break.partial: catch, re-plant buffers, then att.state='attack' (the
// release path, game.js:305, sets this BEFORE hit -> breakGrasp), then break
// -> att KEEPS the throw (state attack, move survives, toNeutral skipped) but
// still loses its buffers; def (still grasped) goes idle.
scenario('grasp.break.partial', {
  setup: {
    f0: { x: 0.0, z: 0.2, facing: 1, sf: 4, move: true },
    f1: { x: 0.5, z: 0.3, facing: -1, sf: 6, move: true },
  },
  ops: [{ op: 'catch' }, { op: 'seed-buffer' }, { op: 'seed-f', who: 0, state: 'attack' }, { op: 'break' }],
});
// start-round-clears: catch, then startRound -> grasp null (:52, first
// statement), fighters reset, phase back to 'intro', ONE rng draw (the intro
// voice index, round 1) and the deterministic stamp/taiko/voice/emit stream.
scenario('grasp.start-round-clears', {
  setup: {
    f0: { x: 0.0, z: 0.2, facing: 1 },
    f1: { x: 0.5, z: 0.3, facing: -1 },
  },
  ops: [{ op: 'catch' }, { op: 'start-round' }],
});