// probe_hit.mjs — U1-P7 hit-group parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match,
// seeds both fighters (position/state/buffs/intent/move/ledger fields),
// runs an op list (hit / spawn / seed / seed-match) and records the post
// state: both fighters via hitSnap (every field hit or its callees can
// write, plus the fields its branches read), the match snapshot (phase/
// hitstop/punch/shake/combo/firstBlood/projectiles+dead/drops/grasp/
// koWinner/rngCalls) and the ordered hook call stream. This gates
// matchsim.rs Match::hit (game.js:336-439) against the JS oracle.
// Regenerate after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_hit.mjs > rust/crates/sim/tests/hit-vectors.jsonl
//
// hit() branch map (game.js:336-439):
//   :337 phase-ko guard            -> hit.phase.ko-noop
//   :338 wasHurt (hitstun/knockdown/stunned) feeds :433 -> hit.combo.chain-washurt
//   :339 toss = !proj && !!m.graspRelease           -> hit.evade.toss-skip (also :376 armor suppression)
//   :340 once-per-swing (hitDoneFrame === mf)       -> hit.ledger.once-per-swing
//   :342-345 ledger (skip when proj && att.move.guard==='throw')
//                                                     -> hit.proj.spear-throw-ledger / once-per-swing (!proj clause)
//   :346 invuln (generalInvuln / state ko)           -> hit.invuln.general / hit.invuln.ko-state
//   :348 counter redirect -> counterStrike           -> hit.counter.redirect
//   :349 razor evades a live projectile (proj.dead)  -> hit.counter.razor-proj-evade
//   :350 evade-buff roll (THE ONLY rng draw; short-circuited by toss/taunt/super)
//                                                     -> hit.evade.buff-always / buff-never / toss-skip / taunt-skip
//   :351 dir = sign(def.x - (proj ? proj.x-proj.vx : att.x)) || att.facing
//   :352 material = attackMaterial(att, m, proj)     (proj scenarios pin kind->material)
//   :354-371 GUARD: blockstun+chip+rage+2+guard sfx+Block emit (:369);
//             guardBreak (:355-359) -> stunned 45 + 'break' + hitstop 10, no emit
//                                                     -> hit.basic.blocked / guard.chip-special /
//                                                        guard.guard-break / guard.low-vs-standing /
//                                                        guard.high-vs-crouch / guard.unblockable-move
//   :373-377 damage: counterHit (*1.25, +4 stop), armor buff (*mag) / armor move window
//                                                     -> hit.counterhit.startup / hit.grasp.armor-holds /
//                                                        hit.armor.move-window
//   :378-388 hp/flash/combo/gainRage/heavy/punch/hitShake
//                                                     -> hit.basic.melee / hit.heavy.threshold-dmg300 /
//                                                        hit.rage.cap-rage
//   :391 impact sfx (volume arg NOT recorded — audio-internal; Rust hook takes name only)
//   :393 hurt voice (hp > 0 gate)                    -> hit.ko.lethal (silent)
//   :406 hitstop max (?? 8 baked into construction — every literal carries stop)
//   :407 heavy shake+hud.flash                       -> hit.heavy.threshold-dmg300
//   :411-414 effects: poison/blind buffs + Blinded/text popups (move effect OR projectile effect)
//                                                     -> hit.effects.poison-blind-text / hit.proj.powder-body
//   :416 super disarm (rng draw + drop + popup)      -> hit.super.disarm
//   :417 grasp break unless armored/non-lethal       -> hit.grasp.breaks-on-hit / armor-holds
//   :418 lethal -> ko (early return: no main emit, no combo, no firstBlood)
//                                                     -> hit.ko.lethal
//   :419 armored emit (RAW dmg, 3 keys, early return — victim keeps state)
//                                                     -> hit.grasp.armor-holds / hit.armor.move-window
//   :420-421 move/countering clear + pull teleport   -> hit.effects.pull-projectile
//   :422-430 reaction: stun effect > knock/launch/airborne/heavy+special > hitstun
//                                                     -> hit.effects.stun / hit.knock.launch /
//                                                        hit.knockdown.airborne / hit.super.disarm (heavy+special)
//   :427 hs/bs/push ?? defaults (16/12/0.8)          -> hit.defaults.block-bs-push / hit.defaults.hitstun-hs-push
//   :432-435 combo bookkeeping + firstBlood state    -> hit.combo.chain-washurt (+ every landing vector)
//   :438 main emit (ROUNDED dmg + move + super)
//
// Fidelity notes:
// - hitDoneFrame: the JS constructor never initializes it (begin() sets -1,
//   fighter.js:354); hitSnap normalizes undefined -> -1 = the Rust
//   Fighter::new default (fighter.rs:555). Equivalent at the only read
//   site (:340 compares vs att.mf; no scenario seeds mf = -1).
// - hitShake: JS undefined until shakeHit; normalized to 0 (= Rust default).
// - sfx records NAME ONLY: the offset/volume args (:391 0/0.42/1, :392) are
//   audio-internal, never recorded by record-sim.mjs, and MatchHooks.sfx
//   takes name only. voice records all four args hit/gainRage/ko pass.
// - hud.callout/comboCount/comboEnd and input.rumble are NO-OP stubs: the
//   port drops those render/output calls; the first_blood + combo STATE
//   writes are recorded instead (matchSnap).
// - projectiles: projSnap's 16 record-sim fields + `dead` (:349 write).
// - move literals: `defSpecial: '<fighter>.<id>'` is the sentinel for the
//   move's `def` (Special record) — resolved here to the real roster object;
//   the gate maps it back through data.rs (identical roster, P1/P2 gated).
// - hit ops with `proj` carry move: null — the move is the projectile's
//   synthesized move (game.js:559, pinned by the projectile gate).
// - rng: the constructor draws once (rngBefore = 1 on every vector); hit
//   draws ONLY at :350 (evade roll) and inside disarm (:475).
// - BASE seeds state 'idle' (the constructor leaves 'intro').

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
settings.shake = true; // shakeT/shakeMag observable (hit :388/:407, counterStrike, ko)
settings.flash = true;

// --- ctx stubs (same surface as probe_projectile.mjs) ---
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

// projSnap — record-sim.mjs:151's 16 fields + dead (:349).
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

// MD — the base move literal. Fields hit reads on the INCOMING move
// (game.js:336-439): name/dmg/hits/guard/hs/bs/push/stop/heavy/special/
// super/knock/launch/kick/unblockable/guardBreak/effect/graspRelease.
// startup/active/recovery/total are read only on DEF's move (counterHit
// :374, armor window :376) — seeded per scenario there.
const MD = {
  name: 'probeHit', dmg: 60, hits: 1, guard: 'mid',
  hs: 16, bs: 12, push: 0.8, stop: 8,
  heavy: false, special: false, super: false,
  knock: false, launch: false, kick: false,
  unblockable: false, guardBreak: false, armor: false,
};
const mv = (over) => ({ ...MD, ...over });

// BASE — position defaults (facing each other, grounded, idle).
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
  // Normalize ops: spawn gets explicit defaults; hit records the move
  // literal as written (null when the projectile carries it).
  const ops = opsIn.map((op) => {
    if (op.op === 'spawn') {
      return { op: 'spawn', who: op.who, special: op.special, s: op.s, isSuper: !!op.isSuper, returnWeapon: op.returnWeapon !== false };
    }
    if (op.op === 'hit') {
      return { op: 'hit', att: op.att, def: op.def, move: op.move ?? null, proj: op.proj ?? null };
    }
    return op; // seed / seed-match carry their fields as written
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
    }
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'hit', p1, p2, seed: 4242,
    setup: setupResolved,
    ops, rngBefore, rngAfter,
    post: { f: [hitSnap(m.f[0]), hitSnap(m.f[1])], match: matchSnap(m), calls },
  });
}

// The counter-special seed (razor — natsuko, roster.js:31-32): hit reads
// def.move.def.id at :349; counterStrike reads def.name/counterDmg/
// counterAnim at :456/:462/:464.
const COUNTER_MOVE = {
  name: "Razor's Edge", defSpecial: 'natsuko.razor', counterDmg: 110, counterAnim: 'spin',
  startup: 3, active: 26, recovery: 14, dmg: 110, guard: 'mid', hits: 1, special: true,
};
const THROW_MOVE = { name: 'probeGrab', guard: 'throw', dmg: 0, hits: 1, startup: 0, active: 0, recovery: 0 };

// 1. the canonical landing: damage branch -> hitstun, ledger, main emit
//    (rounded dmg), firstBlood + combo[0] = 1, punch 0.35, hitstop 8,
//    hitShake 6, voice 0.45, impact sfx (spear material: natsuko yari).
scenario('hit.basic.melee', 'natsuko', 'rensei', {}, [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 2. blocked mid: blockstun (bs 12), pushback vx, rage +2, hitShake 4,
//    hitstop max(0,5)=5, guard sfx ('block': spear material vs katana),
//    attacker recoil (:366 — att.state 'attack'), Block emit, NO damage,
//    NO firstBlood/combo (the branch returns before :432-438).
scenario('hit.basic.blocked', 'natsuko', 'rensei',
  { f0: { state: 'attack' }, f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 3. chip: a blocked SPECIAL chips max(2, dmg*0.12) through hurtRaw
//    (floor 1 — chip can never kill).
scenario('hit.guard.chip-special', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ special: true }) }]);

// 4. guard break: toNeutral -> Stunned 45, popup gold, 'break' sfx,
//    hitstop = 10 (ASSIGN, not max), no damage, no emit.
scenario('hit.guard.guard-break', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ guardBreak: true }) }]);

// 5. low move vs a STANDING guard: blocking('low') requires crouch ->
//    damage branch.
scenario('hit.guard.low-vs-standing', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ guard: 'low' }) }]);

// 6. high move vs a STANDING guard: blocking('high') only forbids crouch ->
//    the standing guard BLOCKS (blockstun).
scenario('hit.guard.high-vs-standing', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ guard: 'high' }) }]);

// 6b. high move vs a CROUCHING guard: blocking('high') forbids crouch ->
//    damage branch.
scenario('hit.guard.high-vs-crouch', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: true } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ guard: 'high' }) }]);

// 7. unblockable move vs a holding guard: :354's `!m.unblockable` sends it
//    to the damage branch.
scenario('hit.guard.unblockable-move', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ unblockable: true }) }]);

// 8. projectile + throw-guarded att.move: the ledger is SKIPPED (:343 —
//    a lingering projectile never spends the new grab's catch). The move is
//    the projectile's synthesized move (hs 20 / push 1 / stop 8 / special).
scenario('hit.proj.spear-throw-ledger', 'natsuko', 'rensei',
  { f0: { move: THROW_MOVE } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'hit', att: 0, def: 1, proj: 0 },
  ]);

// 9. once-per-swing: hitDoneFrame seeded EQUAL to mf -> the first hit is a
//    no-op (:340); after a mid-sequence mf bump the next hit lands and the
//    ledger IS written despite the throw guard (the `!proj` clause).
scenario('hit.ledger.once-per-swing', 'natsuko', 'rensei',
  { f0: { hitDoneFrame: 0, mf: 0, move: THROW_MOVE } },
  [
    { op: 'hit', att: 0, def: 1, move: mv() },
    { op: 'seed', who: 0, fields: { mf: 1 } },
    { op: 'hit', att: 0, def: 1, move: mv() },
  ]);

// 10. generalInvuln: the ledger IS written (it precedes :346), then the
//    invuln return — no damage, no emit, no rng.
scenario('hit.invuln.general', 'natsuko', 'rensei',
  { f1: { generalInvuln: 5 } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 11. def.state 'ko': same ordering — ledger written, :346 returns.
scenario('hit.invuln.ko-state', 'natsuko', 'rensei',
  { f1: { state: 'ko' } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 12. phase 'ko': the :337 guard — a TOTAL no-op (not even the ledger).
scenario('hit.phase.ko-noop', 'natsuko', 'rensei',
  { match: { phase: 'ko' } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 13. counter redirect (:348): def.countering eats the hit and counterStrike
//    runs (full gated stream re-recorded for integration): popup, 'counter'
//    sfx, hitstop 18, shake, flash, reposition, def.move -> counter variant
//    (mf 3), dmg = counterDmg * def.dmgMul() / att.defense, att knocked
//    down, 5-key emit with counter:true. The ledger WAS written first
//    (:342-345 precede :348). No combo/firstBlood (early return).
scenario('hit.counter.redirect', 'natsuko', 'rensei',
  { f1: { countering: true, move: COUNTER_MOVE } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 14. razor evades a LIVE projectile (:349): popup 'Evaded', the projectile
//    goes dead, no damage, no emit. Ledger written (proj + att.move null).
scenario('hit.counter.razor-proj-evade', 'natsuko', 'rensei',
  { f1: { countering: true, move: COUNTER_MOVE } },
  [
    { op: 'spawn', who: 0, special: 'spearthrow', s: 1 },
    { op: 'hit', att: 0, def: 1, proj: 0 },
  ]);

// 15. evade buff mag 1: the roll ALWAYS succeeds — one rng draw, popup
//    'Evade!', afterimage 12, no damage, no emit.
scenario('hit.evade.buff-always', 'natsuko', 'rensei',
  { f1: { buffs: { evade: { t: 30, mag: 1 } } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 16. evade buff mag 0: the roll STILL fires (one rng draw — JS evaluates
//    buff truthiness then draws), fails, damage proceeds.
scenario('hit.evade.buff-never', 'natsuko', 'rensei',
  { f1: { buffs: { evade: { t: 30, mag: 0 } } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 17. toss (graspRelease): suppresses BOTH the evade draw and the armor
//    buff — zero rng draws, full damage, hitstun.
scenario('hit.evade.toss-skip', 'natsuko', 'rensei',
  { f1: { buffs: { evade: { t: 30, mag: 1 }, armor: { t: 30, mag: 0.5 } } } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ graspRelease: 1 }) }]);

// 18. taunt state: no evade draw (:350 short-circuit) and invulnAgainst
//    returns 0 for taunt (fighter.js:73) — the hit lands, taunt -> hitstun.
scenario('hit.evade.taunt-skip', 'natsuko', 'rensei',
  { f1: { state: 'taunt', buffs: { evade: { t: 30, mag: 1 } } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 19. heavy by damage threshold (>120): punch floors at 1 (seeded 0.5),
//    hitstop MAXES over the seeded 2 (8+6=14), shake 8, hud.flash 0.35,
//    hitShake 10, voice chance 0.9, emit rounds to the next integer.
scenario('hit.heavy.threshold-dmg300', 'natsuko', 'rensei',
  { match: { hitstop: 2, punch: 0.5 } },
  [{ op: 'hit', att: 0, def: 1, move: mv({ dmg: 300 }) }]);

// 20. move effects: poison + blind buffs (mag 1) + 'Blinded' popup (white)
//    + text popup (gold 0xffd34a), in source order.
scenario('hit.effects.poison-blind-text', 'natsuko', 'rensei', {},
  [{ op: 'hit', att: 0, def: 1, move: mv({ effect: { poison: 120, blind: 60, text: 'Venom!' } }) }]);

// 21. stun effect: the victim goes STUNNED (not hitstun) — :422 wins the
//    reaction chain.
scenario('hit.effects.stun', 'natsuko', 'rensei', {},
  [{ op: 'hit', att: 0, def: 1, move: mv({ effect: { stun: 30 } }) }]);

// 22. pull + stun via the projectile's OWN effect (chihaya thrownet,
//     roster.js:298-299 — effect { pull: true, stun: 30 }): :411 falls back
//     to proj.effect (the synthesized move carries none), :421 yanks the
//     victim to the attacker's face (x = att.x + att.facing*0.9, z = att.z),
//     then :422 stun wins the reaction chain (state stunned, not hitstun —
//     net dmg 30 < 90 so the synthesized move's knock stays false).
//     NOTE: a hit op carrying proj IGNORES the move literal (:276 uses the
//     projectile's synthesized move), so the effect must ride the proj.
scenario('hit.effects.pull-projectile', 'chihaya', 'rensei',
  { f0: { z: 0.15 }, f1: { z: -0.1 } },
  [
    { op: 'spawn', who: 0, special: 'thrownet', s: 1 },
    { op: 'hit', att: 0, def: 1, proj: 0 },
  ]);

// 23. landed super disarms (:416): rng draw + drop (clamped x) + 'Disarmed!'
//    popup + weaponDrop flag; heavy&&special -> KNOCKDOWN (:423); super
//    presentation (shake 14, flash 0.7, punch 1, voice 0.9).
scenario('hit.super.disarm', 'natsuko', 'rensei', {},
  [{ op: 'hit', att: 0, def: 1, move: mv({ super: true, special: true }) }]);

// 24. a landed hit breaks an active grasp (:417, !armored): grasp null +
//    break_grasp's state resets, then the normal hitstun reaction.
scenario('hit.grasp.breaks-on-hit', 'natsuko', 'rensei',
  { match: { grasp: [0, 1] }, f0: { state: 'graspHold' }, f1: { state: 'grasped' } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 25. armored victim HOLDS the grasp (:417): armor buff mag 0.5 halves the
//    damage, the armored emit (:419) carries the RAW dmg with 3 keys and
//    returns early — the victim keeps 'grasped' state, no combo/firstBlood,
//    impact sfx 'armorHit', voice still fires (hp > 0), hitstop 8 written
//    before the return.
scenario('hit.grasp.armor-holds', 'natsuko', 'rensei',
  { match: { grasp: [0, 1] }, f0: { state: 'graspHold' }, f1: { state: 'grasped', buffs: { armor: { t: 30, mag: 0.5 } } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 26. armor MOVE window (no buff): def attacking inside startup+active with
//    m.armor -> armored, NO damage multiply, :419 early return — the victim
//    keeps 'attack' state and its move. mf 5 > startup 4 keeps counterHit
//    (:374) false so the window is isolated.
scenario('hit.armor.move-window', 'natsuko', 'rensei',
  { f1: { state: 'attack', mf: 5, move: { name: 'defArmor', armor: true, startup: 4, active: 6, recovery: 8, dmg: 0, hits: 1, guard: 'mid' } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 27. launch: knockdown with vy 7/60 (:424) — stun stays 0 (the knockdown
//    branch never writes stun).
scenario('hit.knock.launch', 'natsuko', 'rensei', {},
  [{ op: 'hit', att: 0, def: 1, move: mv({ launch: true }) }]);

// 28. airborne victim (!grounded): knockdown even without knock/launch;
//    vy 4.5/60 overwrites the seeded 0.05.
scenario('hit.knockdown.airborne', 'natsuko', 'rensei',
  { f1: { y: 0.5, vy: 0.05 } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 29a. blocked with hs/bs/push ABSENT from the move: bs ?? 12, push ?? 0.8.
const MD_NODEF = (() => { const o = { ...MD }; delete o.hs; delete o.bs; delete o.push; return o; })();
scenario('hit.defaults.block-bs-push', 'natsuko', 'rensei',
  { f1: { intent: { x: -1, up: false, down: false } } },
  [{ op: 'hit', att: 0, def: 1, move: MD_NODEF }]);

// 29b. hitstun with hs/push absent: hs ?? 16, push ?? 0.8.
scenario('hit.defaults.hitstun-hs-push', 'natsuko', 'rensei', {},
  [{ op: 'hit', att: 0, def: 1, move: MD_NODEF }]);

// 30. combo chain: two landed hits across a seed op — the second lands while
//    def is in hitstun (wasHurt) so combo[0] = 2 (:433) and def.combo = 2.
scenario('hit.combo.chain-washurt', 'natsuko', 'rensei', {},
  [
    { op: 'hit', att: 0, def: 1, move: mv() },
    { op: 'seed', who: 0, fields: { mf: 1 } },
    { op: 'hit', att: 0, def: 1, move: mv() },
  ]);

// 31. counter hit (:374-375): def caught in its own startup -> dmg * 1.25,
//    hitstop + 4, emit rounds the multiplied damage.
scenario('hit.counterhit.startup', 'natsuko', 'rensei',
  { f1: { state: 'attack', mf: 1, move: { name: 'defStartup', startup: 5, active: 4, recovery: 8, dmg: 0, hits: 1, guard: 'mid' } } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 32. rage cap inside hit: seeded rage 99 + gainRage(dmg*0.3) -> 100 ->
//    rageT 600 + the full RAGE stream (popup, 'rage' sfx, voice) BEFORE the
//    impact sfx and hurt voice (:381 precedes :391/:393).
scenario('hit.rage.cap-rage', 'natsuko', 'rensei',
  { f1: { rage: 99, rageT: 0 } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 33. the killing blow (:418): ko runs its full gated stream (announce,
//    'ko' sfx, duck, flash, shake 16, voice ko, ko emit) and hit RETURNS —
//    no main emit, no combo, firstBlood stays false, and the hurt voice is
//    SILENT (hp 0 at :393).
scenario('hit.ko.lethal', 'natsuko', 'rensei',
  { f1: { hp: 10 } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);

// 34. projectile material 'body' (mitsue metsubishi, kind powder): impact
//    sfx 'punch'; the projectile's OWN effect (blind powder) is the hit's
//    effect fallback (:411 — the synthesized move carries none) -> blind
//    buff + 'Blinded' popup.
scenario('hit.proj.powder-body', 'mitsue', 'rensei', {},
  [
    { op: 'spawn', who: 0, special: 'metsubishi', s: 1 },
    { op: 'hit', att: 0, def: 1, proj: 0 },
  ]);

// 35. the dir mirror (:351): attacker seeded on the RIGHT — sign(def.x -
// att.x) = -1 flips the knockback direction (f1.vx = -push*4/60) while every
// magnitude, the material, the voice and the emit stay identical to
// hit.basic.melee. att.facing mirrors to -1 as well. This is the facing-mirror
// discriminator the projectile gate pins for vx (projectile_parity header).
scenario('hit.dir.knockback-mirror', 'natsuko', 'rensei',
  { f0: { x: 1.2, facing: -1 }, f1: { x: -1.2, facing: 1 } },
  [{ op: 'hit', att: 0, def: 1, move: mv() }]);
