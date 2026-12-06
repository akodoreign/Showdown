// probe_projupdate.mjs — U1-P9 projectile-update + pillar parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js over the record-sim ctx
// stub surface, constructs a match, seeds both fighters (and, for the cancel/
// contact vectors, the live projectile records directly), runs an op list and
// records the post state. This gates matchsim.rs Match::update_projectiles +
// puff + spawn_pillar + update_pillars + the ProjArg widening of hit against
// the JS oracle. Regenerate after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_projupdate.mjs > rust/crates/sim/tests/projectile-update-vectors.jsonl
//
// updateProjectiles() (game.js:569-595): per projectile — x += vx; if arc
//   { vy += -18/3600; y += vy; if (y <= 0.15) { life = 0; sparks; if
//   (effect?.poison) puff(p); } }; life--; if (cd > 0) cd--; then the contact
//   scan (target BY SIDE, hb from the POST-motion x/y, cd <= 0 AND
//   |p.z - target.z| < size + .25 AND overlap(hb, hurtbox) -> hitCount++,
//   cd = 6, hit(owner, target, move, p), then hitCount >= hits -> dead); then
//   |x| > STAGE_HALF + 3 || life <= 0 -> dead. Then the pairwise CANCEL pass
//   over the LIVE list (ordered pairs i != j, skip either-dead INCLUDING this
//   pass's marks): p.owner !== q.owner && |dz| < p.size+q.size && |dx| <
//   p.size+q.size && |dy| < 0.8 -> super eats non-super else both die; sfx
//   impactDust(element) / block(edge) / woodGuard. Then filter dead.
// puff(p) (game.js:596): 20 particles x TWO rng draws each = 40 draws per
//   puff (render-only emit, but the STREAM advance is sim-observable).
// spawnPillar(owner, sp) (game.js:597-602): x/z = the TARGET's position
//   frozen at spawn (target BY SIDE), t = sp.delay, record {owner, x, z, t, sp}.
// updatePillars() (game.js:603-613): --p.t === 0 (EXACT) -> sfx 'pillar' +
//   shake(5) + (|p.z - target.z| < .8 AND overlap({x0:p.x-.55,x1:p.x+.55,
//   y0:0,y1:2.2}, hurtbox) -> hit(owner, target, {literal}, {x:p.x,y:1,vx:0}
//   — the BARE proj literal, material 'element', razor-evade dead-mark is a
//   no-op)); filter t > 0.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'pu', p1, p2, seed,
//    setup:{f0:{...}, f1:{...}, match:{phase?,hitstop?,punch?,combo?}},
//    ops:[{op:'spawn',who,special,s,isSuper,returnWeapon}
//         | {op:'seed-proj',idx,fields} | {op:'update-projectiles',n}
//         | {op:'update-pillars',n} | {op:'tick',n}
//         | {op:'spawn-pillar',who,special} | {op:'seed-pillar',idx,fields}
//         | {op:'seed',who,fields} | {op:'seed-match',fields}
//         | {op:'start-round'}, ...],
//    rngBefore, rngAfter,
//    post:{f:[hitSnap,hitSnap], match:matchSnap(18 keys), calls:[[name,...],...]}}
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
settings.shake = true; // shakeT/shakeMag observable (pillar fire shake(5))
settings.flash = true;

// --- ctx stubs: same surface as probe_grab.mjs. updateProjectiles reaches
// fx.sparks/projTrail/norm + audio.sfx; updatePillars reaches fx.pillarMesh +
// audio.sfx + shake; hit reaches the full presentation surface. The recorder
// exists to PROVE the stream (sfx names, popups, emits, ordering).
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

// --- snapshots (probe_grab.mjs's, + pillarSnap, matchSnap gains pillars) ---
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

const pillarSnap = (p) => ({ owner: p.owner.side, x: p.x, z: p.z, t: p.t, id: p.sp.id });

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
  pillars: m.pillars.map(pillarSnap),
  drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
  grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
});

// --- seeding (probe_grab.mjs's) ---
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
  if (s.hitstop !== undefined) m.hitstop = s.hitstop;
  if (s.punch !== undefined) m.punch = s.punch;
  if (s.combo !== undefined) { m.combo[0] = s.combo[0]; m.combo[1] = s.combo[1]; }
}

// seed-proj field set — the Projectile record keys the update path reads.
const PROJ_FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'life', 'cd', 'hitCount', 'size', 'hits'];
function seedProj(p, fields) {
  for (const k of PROJ_FIELDS) if (fields[k] !== undefined) p[k] = fields[k];
  if (fields.effect !== undefined) p.effect = JSON.parse(JSON.stringify(fields.effect));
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
    if (op.op === 'spawn') return { op: 'spawn', who: op.who, special: op.special, s: op.s, isSuper: !!op.isSuper, returnWeapon: op.returnWeapon !== false };
    if (op.op === 'spawn-pillar') return { op: 'spawn-pillar', who: op.who, special: op.special };
    if (op.op === 'seed-proj') return { op: 'seed-proj', idx: op.idx, fields: op.fields };
    if (op.op === 'seed-pillar') return { op: 'seed-pillar', idx: op.idx, fields: op.fields };
    if (op.op === 'update-projectiles') return { op: 'update-projectiles', n: op.n ?? 1 };
    if (op.op === 'update-pillars') return { op: 'update-pillars', n: op.n ?? 1 };
    if (op.op === 'tick') return { op: 'tick', n: op.n ?? 1 };
    return op; // seed / seed-match / start-round as written
  });
  for (const op of ops) {
    if (op.op === 'spawn') {
      const owner = m.f[op.who];
      const sp = findSpecial(owner.def.id, op.special);
      m.spawnProjectile(owner, sp.proj, op.s, op.isSuper, op.returnWeapon);
    } else if (op.op === 'spawn-pillar') {
      const owner = m.f[op.who];
      const sp = findSpecial(owner.def.id, op.special);
      m.spawnPillar(owner, sp);
    } else if (op.op === 'seed-proj') {
      seedProj(m.projectiles[op.idx], op.fields);
    } else if (op.op === 'seed-pillar') {
      const p = m.pillars[op.idx];
      for (const k of ['t', 'x', 'z']) if (op.fields[k] !== undefined) p[k] = op.fields[k];
    } else if (op.op === 'update-projectiles') {
      for (let i = 0; i < op.n; i++) m.updateProjectiles();
    } else if (op.op === 'update-pillars') {
      for (let i = 0; i < op.n; i++) m.updatePillars();
    } else if (op.op === 'tick') {
      for (let i = 0; i < op.n; i++) { m.updateProjectiles(); m.updatePillars(); }
    } else if (op.op === 'seed') {
      seedFighter(m.f[op.who], op.fields);
    } else if (op.op === 'seed-match') {
      applyMatchSeed(m, op.fields);
    } else if (op.op === 'start-round') {
      m.startRound();
    } else {
      throw new Error(`unknown op: ${op.op}`);
    }
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'pu', p1, p2, seed: 4242,
    setup: setupResolved,
    ops, rngBefore, rngAfter,
    post: { f: [hitSnap(m.f[0]), hitSnap(m.f[1])], match: matchSnap(m), calls },
  });
}

// ===================== motion / arc / ground / death (pu.fly/arc/oob) =====================

// 1. straight flight — spear (no arc), 1 tick: x += vx, life--. No contact
//    (target far), survives. life 72 -> 71.
scenario('pu.fly.straight', 'natsuko', 'rensei',
  { f0: { x: -1.2, facing: 1 }, f1: { x: 3.5, facing: -1 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'update-projectiles' }]);

// 2. life expiry — seed life 1 -> tick -> life 0 -> dead -> filtered (empty).
scenario('pu.fly.life-expiry', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { life: 1 } }, { op: 'update-projectiles' }]);

// 3. oob under — seed x 9.19 vx 0 -> |x| > 9.2 false -> survives.
scenario('pu.oob.under', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 9.19, vx: 0 } }, { op: 'update-projectiles' }]);

// 4. oob over — seed x 9.21 vx 0 -> |x| > 9.2 true -> dead -> empty.
scenario('pu.oob.over', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 9.21, vx: 0 } }, { op: 'update-projectiles' }]);

// 5. arc gravity — coin (arc), seed y 2.0 vy 0 -> 1 tick: vy -0.005, y 1.995.
scenario('pu.arc.gravity', 'tamotsu', 'rensei',
  { f0: { x: 0 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'bartercoin', s: 2 }, { op: 'seed-proj', idx: 0, fields: { y: 2.0, vy: 0 } }, { op: 'update-projectiles' }]);

// 6. arc multi-tick — cumulative gravity over 3 ticks (vy -0.015, y 1.970).
scenario('pu.arc.multi-tick', 'tamotsu', 'rensei',
  { f0: { x: 0 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'bartercoin', s: 2 }, { op: 'seed-proj', idx: 0, fields: { y: 2.0, vy: 0 } }, { op: 'update-projectiles', n: 3 }]);

// 7. ground impact (no poison) — coin arc seed y 0.16 vy -0.01 -> y 0.145 <=
//    0.15 -> life 0 -> dead. coin effect is stun (no poison) -> NO puff, rng pure.
scenario('pu.arc.ground-impact', 'tamotsu', 'rensei',
  { f0: { x: 0 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'bartercoin', s: 2 }, { op: 'seed-proj', idx: 0, fields: { y: 0.16, vy: -0.01 } }, { op: 'update-projectiles' }]);

// 8. ground impact + POISON puff — sayo bitterroot (arc + poison 5) ground ->
//    life 0 -> puff -> rng +40 -> dead. Pins the 40-draw stream advance.
scenario('pu.arc.ground-poison-puff', 'sayo', 'rensei',
  { f0: { x: 0 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'bitterroot', s: 1 }, { op: 'seed-proj', idx: 0, fields: { y: 0.16, vy: -0.01 } }, { op: 'update-projectiles' }]);

// 9. ground impact + poison ZERO — effect {poison: 0} is falsy -> NO puff,
//    rng pure (the truthiness discriminator against 8).
scenario('pu.arc.ground-poison-zero', 'sayo', 'rensei',
  { f0: { x: 0 }, f1: { x: 3.5 } },
  [{ op: 'spawn', who: 0, special: 'bitterroot', s: 1 }, { op: 'seed-proj', idx: 0, fields: { y: 0.16, vy: -0.01, effect: { poison: 0 } } }, { op: 'update-projectiles' }]);

// ===================== contact / hit (pu.hit) =====================

// 10. single contact — spear seed hits 2, overlap rensei -> hitCount 1, cd 6,
//     hit lands (dmg 100, knockdown), projectile SURVIVES (1 < 2). Full stream.
scenario('pu.hit.single', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 2 } }, { op: 'update-projectiles' }]);

// 11. exhaustion — spear (hits 1 default) contact -> hitCount 1 >= 1 -> dead
//     -> empty. Target still takes the hit.
scenario('pu.hit.exhausts', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0 } }, { op: 'update-projectiles' }]);

// 12. cd gate — seed cd 3 + overlap -> tick: cd 3->2, NO contact, survives,
//     target untouched (hp 950).
scenario('pu.hit.cd-gate', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, cd: 3, hits: 2 } }, { op: 'update-projectiles' }]);

// 13. cd countdown — hits 3, contact tick 1 (hitCount 1, cd 6), tick 2 cd
//     6->5 no contact. Survives.
scenario('pu.hit.cd-countdown', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 3 } }, { op: 'update-projectiles' }, { op: 'update-projectiles' }]);

// 14. z miss — seed z 1.0 -> |1.0 - 0| >= 0.6 -> no contact. Survives, target untouched.
scenario('pu.hit.z-miss', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 1.0, hits: 2 } }, { op: 'update-projectiles' }]);

// 15. y miss — seed y 3.0 -> box [2.65,3.35] vs hurtbox [0,1.668] -> no overlap.
scenario('pu.hit.y-miss', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 3.0, z: 0, hits: 2 } }, { op: 'update-projectiles' }]);

// 16. effect carrier (blind) — mitsue metsubishi (powder, blind 3.5) contact ->
//     hit applies blind buff {t:3.5,mag:1} + popup 'Blinded'; dmg 20 -> hitstun.
scenario('pu.hit.poison-blind', 'mitsue', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [{ op: 'spawn', who: 0, special: 'metsubishi', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 2 } }, { op: 'update-projectiles' }]);

// 17. razor evade (List proj) — defender natsuko countering + razor; attacker
//     rensei thrown_tanto -> hit :349 -> popup 'Evaded' + proj dead -> empty.
//     No damage; the attacker's ledger is still written.
scenario('pu.hit.razor-evade', 'rensei', 'natsuko',
  { f0: { x: -1.2 }, f1: { x: 0.5, countering: true, move: { name: 'razor', defSpecial: 'natsuko.razor' } } },
  [{ op: 'spawn', who: 0, special: 'thrown_tanto', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0 } }, { op: 'update-projectiles' }]);

// 18. evade roll (rng) — defender rensei evade buff {t:5,mag:1.0}; attacker
//     natsuko spear -> hit :350 roll (rng < 1.0 -> always) -> popup 'Evade!' +
//     afterimage 12 -> return. Projectile SURVIVES (hitCount 1, cd 6); rng +1.
scenario('pu.hit.evade-roll', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, buffs: { evade: { t: 5, mag: 1.0 } } } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 2 } }, { op: 'update-projectiles' }]);

// 19. ko through projectile — defender rensei hp 50; attacker natsuko spear
//     (dmg 100) -> hit :418 lethal -> ko() (phase ko, koWinner/koLoser). The
//     projectile (hits 2) survives the KO tick (hitCount 1 < 2).
scenario('pu.hit.ko', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, hp: 50 } },
  [{ op: 'spawn', who: 0, special: 'spearthrow', s: 1 }, { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 2 } }, { op: 'update-projectiles' }]);

// ===================== cancel pass (pu.cancel) =====================
// Both projectiles seeded to x 0 y 1.0 z 0 vx 0 so they overlap for the cancel
// pass without contacting either fighter (seated at +/-1.2 / 3.5).

// 20. woodGuard — spear (spear mat) + arrow (arrow mat): neither element nor
//     edge -> woodGuard. Both die -> empty.
scenario('pu.cancel.wood-guard', 'natsuko', 'tamotsu',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn', who: 1, special: 'horsearcher', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// 21. edge beats wood — spear (spear) + tanto (edge) -> block. Both die.
scenario('pu.cancel.edge-beats-wood', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn', who: 1, special: 'thrown_tanto', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// 22. element beats edge + super eats — tide (super, element mat) + tanto
//     (edge): tide.super -> tanto dies, tide SURVIVES; element -> impactDust.
scenario('pu.cancel.element-beats-edge', 'katsuo', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'tide', s: 1, isSuper: true },
    { op: 'spawn', who: 1, special: 'thrown_tanto', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// 23. same owner — two natsuko spears overlap -> NO cancel (owner equality).
//     Both survive, no sfx.
scenario('pu.cancel.same-owner', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// 24. y gap — spear + arrow, |dy| EXACTLY 0.8 -> < 0.8 false -> no cancel.
scenario('pu.cancel.y-gap', 'natsuko', 'tamotsu',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn', who: 1, special: 'horsearcher', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.8, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// 25. triple (mark-reading) — spear(A,o0) + tanto(B,o1) + spear(C,o0), all
//     overlapping. (A,B) cancel -> both die (block sfx); (C,*) skip (A dead /
//     same owner). C SURVIVES — the pass reads dead marks as it goes.
scenario('pu.cancel.triple', 'natsuko', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 3.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn', who: 1, special: 'thrown_tanto', s: 1 },
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 1, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'seed-proj', idx: 2, fields: { x: 0, y: 1.0, z: 0, vx: 0 } },
    { op: 'update-projectiles' },
  ]);

// ===================== pillars (pu.pillar / pu.tick) =====================

// 26. countdown — katsuo taint pillar (delay 26), 5 updates -> t 21, no fire,
//     no calls. pillarSnap t 21.
scenario('pu.pillar.countdown', 'katsuo', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, z: 0 } },
  [{ op: 'spawn-pillar', who: 0, special: 'taint' }, { op: 'update-pillars', n: 5 }]);

// 27. fire + hit — 26 updates -> t 0 on the 26th -> sfx 'pillar' + shake(5) +
//     hit rensei (dmg ~110, knockdown). Pillar removed (t 0 filtered).
scenario('pu.pillar.fire-hit', 'katsuo', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, z: 0 } },
  [{ op: 'spawn-pillar', who: 0, special: 'taint' }, { op: 'update-pillars', n: 26 }]);

// 28. fire miss (z) — pillar z frozen 0, defender moved to z 1.0 -> |0-1.0| >=
//     0.8 -> no hit. sfx 'pillar' + shake still fire; pillar removed.
scenario('pu.pillar.fire-miss-z', 'katsuo', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, z: 0 } },
  [{ op: 'spawn-pillar', who: 0, special: 'taint' }, { op: 'seed', who: 1, fields: { z: 1.0 } }, { op: 'update-pillars', n: 26 }]);

// 29. fire miss (x) — pillar x frozen 0.5, defender moved to x 5.0 -> box
//     miss (z passes). sfx 'pillar' + shake; no damage.
scenario('pu.pillar.fire-miss-x', 'katsuo', 'rensei',
  { f0: { x: -1.2 }, f1: { x: 0.5, z: 0 } },
  [{ op: 'spawn-pillar', who: 0, special: 'taint' }, { op: 'seed', who: 1, fields: { x: 5.0 } }, { op: 'update-pillars', n: 26 }]);

// 30. fire razor (Bare proj) — attacker katsuo pillar targets natsuko (countering
//     + razor) -> hit :349 -> popup 'Evaded', NO damage, dead-mark a no-op.
scenario('pu.pillar.fire-razor', 'natsuko', 'katsuo',
  { f0: { x: -1.2, countering: true, move: { name: 'razor', defSpecial: 'natsuko.razor' } }, f1: { x: 0.5 } },
  [{ op: 'spawn-pillar', who: 1, special: 'taint' }, { op: 'update-pillars', n: 26 }]);

// 31. start-round clears BOTH lists — spawn spear + pillar, then startRound ->
//     projectiles + pillars empty; fighters reset; rng +1 (intro).
scenario('pu.pillar.start-round-clears', 'natsuko', 'katsuo',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'spawn-pillar', who: 1, special: 'taint' },
    { op: 'start-round' },
  ]);

// 32. tick order — spear (owner natsuko) hits katsuo in updateProjectiles,
//     THEN the pillar (owner katsuo, t seeded to 1) fires in updatePillars and
//     hits natsuko. Pins the :139-140 step order in one tick.
scenario('pu.tick.order', 'natsuko', 'katsuo',
  { f0: { x: -1.2 }, f1: { x: 0.5 } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'seed-proj', idx: 0, fields: { x: 0.4, y: 0.8, z: 0, hits: 2 } },
    { op: 'spawn-pillar', who: 1, special: 'taint' },
    { op: 'seed-pillar', idx: 0, fields: { t: 1 } },
    { op: 'tick' },
  ]);
