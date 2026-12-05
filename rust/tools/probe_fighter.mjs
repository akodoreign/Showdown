// probe_fighter.mjs — U1-P3 vector generator for the Fighter core.
//
//   node rust/tools/probe_fighter.mjs        (run from the repo root)
//
// Imports the REAL js/fighter.js Fighter and runs the P3 scenarios (constructor,
// getters, dmgMul/speedMul, invuln suite, hurtbox/hitbox, sampleButtons,
// blocking, heal/hurtRaw, buff(), toNeutral, reset), emitting one JSON object
// per line to rust/crates/sim/tests/fighter-vectors.jsonl:
//
//   {"id":"...","t":"num","v":1.5} | {"t":"str","v":"idle"} | {"t":"bool","v":true} | {"t":"null"}
//
// tests/fighter_parity.rs mirrors every scenario against the Rust port and
// compares by id (floats via str::parse + to_bits — the rng_parity pattern).
// Regenerate after ANY change to js/fighter.js, js/roster.js, js/evasion.js
// or js/body-scale.js.
import { writeFileSync } from 'node:fs';

const localStorageStub = { getItem: () => null, setItem() {} };
Object.defineProperty(globalThis, 'localStorage', { value: localStorageStub, configurable: true });
globalThis.addEventListener = () => {};

const { Fighter } = await import('../../js/fighter.js');
const { BY_ID } = await import('../../js/roster.js');

const out = [];
const num = (id, v) => {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`probe_fighter: non-finite ${id} = ${v}`);
  out.push({ id, t: 'num', v });
};
const str = (id, v) => out.push({ id, t: 'str', v: String(v) });
const bool = (id, v) => out.push({ id, t: 'bool', v: !!v });
const nul = (id) => out.push({ id, t: 'null' });
// undefined-vs-null emit helper: JS fields absent before first assignment.
const maybeNull = (id, v) => { if (v === null || v === undefined) nul(id); else out.push({ id, t: 'num', v }); };

// The game ref: only fx/audio sinks are touched by the P3 methods.
const game = {
  fx: { dust() {}, healNumbers() {}, aura() {}, notes() {}, quake() {}, breath() {} },
  audio: { sfx() {}, voice() {}, duck() {} },
  time: 0,
};
const it = (o = {}) => ({ x: 0, up: false, down: false, btn: null, motion: null, strength: 1, dash: 0, superReq: false, ...o });
const nat = () => new Fighter(BY_ID.natsuko, 1, game);

// ---------------------------------------------------------------- S1/S2 constructor
{
  const f = nat();
  num('new1.x', f.x); num('new1.y', f.y); num('new1.z', f.z);
  num('new1.vx', f.vx); num('new1.vy', f.vy); num('new1.vz', f.vz);
  num('new1.facing', f.facing);
  num('new1.hp', f.hp); num('new1.maxHp', f.maxHp);
  num('new1.rage', f.rage); num('new1.rageT', f.rageT);
  str('new1.state', f.state); num('new1.sf', f.sf); num('new1.mf', f.mf);
  num('new1.hitCount', f.hitCount); num('new1.lastHitF', f.lastHitF);
  num('new1.stun', f.stun); num('new1.invuln', f.invuln);
  maybeNull('new1.generalInvuln', f.generalInvuln);
  num('new1.armorT', f.armorT);
  num('new1.focus', f.focus); bool('new1.disarmed', f.disarmed);
  maybeNull('new1.weaponDrop', f.weaponDrop);
  num('new1.combo', f.combo); bool('new1.airAttackUsed', f.airAttackUsed);
  bool('new1.countering', f.countering);
  maybeNull('new1.buffer', f.buffer);
  bool('new1.riseDown', f.riseDown); num('new1.riseTicks', f.riseTicks);
  num('new1.flash', f.flash); num('new1.afterimage', f.afterimage);
  num('new1.wins', f.wins);
  maybeNull('new1.move', f.move);
  num('new1.intentX', f.intent.x); bool('new1.intentUp', f.intent.up); bool('new1.intentDown', f.intent.down);
  maybeNull('new1.prevState', f.prevState);
  bool('new1.hidden', f.hidden);
  maybeNull('new1.hitShake', f.hitShake);
  bool('new1.crouchGuard', f.crouchGuard);
  const g = new Fighter(BY_ID.natsuko, 2, game);
  num('new2.x', g.x); num('new2.facing', g.facing); num('new2.hp', g.hp); num('new2.maxHp', g.maxHp);
  str('new2.state', g.state);
}

// ---------------------------------------------------------------- S3 weapon getter
{
  const f = nat();
  num('weapon.natReach', f.weapon.reach); num('weapon.natLen', f.weapon.len);
  num('weapon.natPower', f.weapon.power); num('weapon.natSpeed', f.weapon.speed);
  num('weapon.natGrip', f.weapon.grip);
  bool('weapon.natTwoHand', f.weapon.twoHand); bool('weapon.natSheath', f.weapon.sheath);
  f.disarmed = true;
  num('weapon.fistReach', f.weapon.reach); num('weapon.fistPower', f.weapon.power);
  num('weapon.fistSpeed', f.weapon.speed); num('weapon.fistLen', f.weapon.len);
}

// ---------------------------------------------------------------- S4 scale
{
  num('scale.nat', nat().scale);
  num('scale.yosai', new Fighter(BY_ID.yosai, 1, game).scale);
  num('scale.sayo', new Fighter(BY_ID.sayo, 1, game).scale);
}

// ---------------------------------------------------------------- S5 getters
{
  const f = nat();
  bool('g.idle.grounded', f.grounded); bool('g.idle.free', f.free);
  bool('g.idle.crouching', f.crouching); bool('g.idle.raging', f.raging);
  f.state = 'crouch';
  bool('g.crouch.crouching', f.crouching); bool('g.crouch.free', f.free);
  f.state = 'attack'; f.move = { name: 'sweep', crouch: true };
  bool('g.attackCrouchMove.crouching', f.crouching); bool('g.attackCrouchMove.free', f.free);
  f.move = null; f.state = 'blockstun'; f.crouchGuard = true;
  bool('g.blockstunCG.crouching', f.crouching); bool('g.blockstunCG.free', f.free);
  f.crouchGuard = false;
  f.rageT = 30; bool('g.raging', f.raging);
  f.rageT = 0; bool('g.notRaging', f.raging);
  f.y = 0.5; f.vy = -1; bool('g.air.grounded', f.grounded);
  f.y = 0; f.vy = 0.1; bool('g.rise.grounded', f.grounded);
  f.vy = 0; bool('g.rest.grounded', f.grounded);
  f.y = 0.0001; bool('g.edge.grounded', f.grounded);
  f.y = 0.0002; bool('g.over.grounded', f.grounded);
  f.y = 0;
}

// ---------------------------------------------------------------- S6 dmgMul
{
  const f = nat();
  num('dmg.base', f.dmgMul());
  f.rageT = 600; num('dmg.raging', f.dmgMul());
  f.disarmed = true; num('dmg.ragingDisarmed', f.dmgMul());
  f.rageT = 0; f.disarmed = false;
  f.buffs.atk = { t: 5, mag: 1.3 }; num('dmg.atk', f.dmgMul());
  f.buffs.deduce = { t: 5, mag: 1.3 }; num('dmg.atkDeduce', f.dmgMul());
  f.buffs.atkdown = { t: 5, mag: 0.7 }; num('dmg.all', f.dmgMul());
  delete f.buffs.atk; delete f.buffs.deduce;
  num('dmg.atkdownOnly', f.dmgMul());
  f.buffs.atkdown.t = 0; num('dmg.atkdownExpired', f.dmgMul());
  // base dmgMul for the whole roster (captures every power stat)
  for (const d of Object.values(BY_ID)) num('dmgBase.' + d.id, new Fighter(d, 1, game).dmgMul());
}

// ---------------------------------------------------------------- S7 speedMul
{
  const f = nat();
  num('spd.none', f.speedMul());
  f.buffs.speed = { t: 5, mag: 1.35 }; num('spd.buff', f.speedMul());
  f.buffs.speed.t = 0; num('spd.expired', f.speedMul());
}

// ---------------------------------------------------------------- S8 invuln suite
{
  const f = nat();
  num('inv.new', f.invuln);
  f.invuln = 24; num('inv.set24', f.invuln);
  f.invuln = 5; num('inv.replace5', f.invuln);
  f.invuln = 0;
  f.state = 'dodge'; f.sf = 0; num('inv.dodge0', f.invuln);
  f.sf = 1; num('inv.dodge1', f.invuln);
  f.sf = 6; num('inv.dodge6', f.invuln);
  f.sf = 7; num('inv.dodge7', f.invuln);
  f.state = 'roll'; f.sf = 2; num('inv.roll2', f.invuln);
  f.sf = 3; num('inv.roll3', f.invuln);
  f.sf = 10; num('inv.roll10', f.invuln);
  f.sf = 11; num('inv.roll11', f.invuln);
  f.state = 'dodge'; f.sf = 3;
  num('inv.dodge3.null', f.invuln);
  num('inv.dodge3.track', f.invulnAgainst({ name: 'trackingStrike' }));
  num('inv.dodge3.light', f.invulnAgainst({ name: 'light' }));
  f.state = 'taunt'; f.invuln = 5; num('inv.tauntGeneral', f.invuln);
  f.state = 'dodge'; f.sf = 3; num('inv.generalPlusDodge', f.invuln);
}

// ---------------------------------------------------------------- S9 hurtbox
{
  const f = nat(); f.x = 1.0;
  const box = (id, b) => {
    if (b === null || b === undefined) { nul(id); return; }
    num(id + '.x0', b.x0); num(id + '.x1', b.x1); num(id + '.y0', b.y0); num(id + '.y1', b.y1);
  };
  box('hb.idle', f.hurtbox());
  f.state = 'crouch'; box('hb.crouch', f.hurtbox());
  f.state = 'idle'; f.y = 0.5; box('hb.jump', f.hurtbox());
  f.y = 0.05; box('hb.y05', f.hurtbox());   // NOT > 0.05 -> ground box (quirk preserved)
  f.y = 0.06; box('hb.y06', f.hurtbox());   // air box
  f.y = 0;
  f.state = 'dodge'; f.sf = 3; box('hb.dodgeIframe', f.hurtbox());
  f.sf = 8; box('hb.dodgeAfter', f.hurtbox());
  box('hb.dodgeTracked', f.hurtbox({ name: 'trackingStrike' })); // tracked -> i-frame voided
  f.state = 'roll'; f.sf = 3; box('hb.rollIframe', f.hurtbox());
  f.state = 'down'; box('hb.down', f.hurtbox());
  f.state = 'ko'; box('hb.ko', f.hurtbox());
  f.state = 'getup'; box('hb.getup', f.hurtbox());
  f.state = 'attack'; f.move = { name: 'light' }; box('hb.attack', f.hurtbox());
}

// ---------------------------------------------------------------- S10 hitbox
{
  const f = nat(); f.x = 0; f.y = 0;
  const s = f.scale;
  f.move = { name: 'light', reach: [0.15, 1.6575], y: [0.9, 1.7] };
  const box = (id, b) => {
    num(id + '.x0', b.x0); num(id + '.x1', b.x1); num(id + '.y0', b.y0); num(id + '.y1', b.y1);
  };
  box('hit.face1', f.hitbox());
  // sanity: x**2 and x*x agree for the values we exercise (Rust uses x*x)
  const q = 0.55 / 1.1;
  bool('hit.powSanity', (q ** 2) === (q * q));
  f.move.depthArc = 1.1;
  box('hit.arc055', f.hitbox(0.55));
  box('hit.arc11', f.hitbox(1.1));
  box('hit.arc2', f.hitbox(2.0));
  f.move.depthArc = undefined; f.facing = -1;
  box('hit.faceNeg', f.hitbox());
  f.facing = 1; f.y = 0.5;
  box('hit.yOff', f.hitbox());
}

// ---------------------------------------------------------------- S11 sampleButtons
{
  const f = nat();
  f.sampleButtons(it({ btn: 'A' }), false);
  str('sb.a.btn', f.buffer.btn); num('sb.a.t', f.buffer.t); bool('sb.a.rising', f.buffer.rising);
  num('sb.a.riseTicks', f.riseTicks); bool('sb.a.riseDown', f.riseDown);
  num('sb.a.bufX', f.buffer.x); num('sb.a.bufStrength', f.buffer.strength);
  bool('sb.a.bufSuperReq', f.buffer.superReq);
  f.buffer = null;
  f.sampleButtons(it({ btn: 'A' }), true);
  num('sb.b.t', f.buffer.t); bool('sb.b.rising', f.buffer.rising);
  // rising flow, unfrozen
  f.buffer = null; f.riseTicks = 0; f.riseDown = false;
  f.sampleButtons(it({ down: true }), false);
  bool('sb.c.riseDownAfterDown', f.riseDown); num('sb.c.riseTicksAfterDown', f.riseTicks);
  f.sampleButtons(it({ btn: 'B' }), false);
  bool('sb.c.rising', f.buffer.rising); num('sb.c.riseTicks', f.riseTicks);
  bool('sb.c.riseDownAfterB', f.riseDown); num('sb.c.t', f.buffer.t);
  // frozen suppresses arming while not crouching
  f.buffer = null; f.riseTicks = 0; f.riseDown = false; f.state = 'idle';
  f.sampleButtons(it({ down: true }), true);
  bool('sb.d.riseDownFrozen', f.riseDown);
  f.sampleButtons(it({ btn: 'B' }), true);
  bool('sb.d.risingFrozen', f.buffer.rising); num('sb.d.riseTicksFrozen', f.riseTicks);
  // crouching state arms rising even when frozen
  f.buffer = null; f.riseTicks = 0; f.riseDown = false; f.state = 'crouch';
  f.sampleButtons(it({ down: true }), true);
  bool('sb.d2.riseDownCrouchFrozen', f.riseDown);
  // up clears the rising tag but keeps the buffer
  f.state = 'idle'; f.buffer = { ...it({ btn: 'B' }), t: 5, rising: true }; f.riseTicks = 6;
  f.sampleButtons(it({ up: true }), false);
  bool('sb.e.risingCleared', f.buffer.rising); num('sb.e.riseTicks', f.riseTicks);
  bool('sb.e.bufferKept', !!f.buffer);
  // not ready (attack): buffer still created, rising false, riseTicks 0
  f.buffer = null; f.state = 'attack'; f.move = null; f.riseTicks = 4; f.riseDown = true;
  f.sampleButtons(it({ btn: 'A' }), false);
  num('sb.f.t', f.buffer.t); bool('sb.f.rising', f.buffer.rising); num('sb.f.riseTicks', f.riseTicks);
  // blockstun + crouchGuard counts as ready
  f.buffer = null; f.state = 'blockstun'; f.crouchGuard = true; f.riseTicks = 0; f.riseDown = true;
  f.sampleButtons(it({ btn: 'A' }), false);
  num('sb.g.riseTicks', f.riseTicks); bool('sb.g.rising', f.buffer.rising);
  // motion intent is copied into the buffer verbatim
  f.buffer = null; f.state = 'idle'; f.riseTicks = 0; f.riseDown = false;
  f.sampleButtons(it({ btn: 'C', motion: '236', strength: 2 }), false);
  str('sb.h.motion', f.buffer.motion); num('sb.h.strength', f.buffer.strength);
}

// ---------------------------------------------------------------- S12 blocking
{
  const g = (id, state, x, down, guard, grounded = true, cg0 = false) => {
    const f = nat(); f.state = state; f.intent = it({ x, down }); f.crouchGuard = cg0;
    if (!grounded) { f.y = 0.5; f.vy = -0.1; }
    const r = f.blocking(guard);
    bool(id + '.blocks', r); bool(id + '.crouchGuard', f.crouchGuard);
  };
  g('blk.midBack', 'idle', -1, false, 'mid');
  g('blk.midFwd', 'idle', 1, false, 'mid');
  g('blk.midZero', 'idle', 0, false, 'mid');
  g('blk.lowCrouch', 'idle', -1, true, 'low');
  g('blk.lowStand', 'idle', -1, false, 'low');
  g('blk.highCrouch', 'idle', -1, true, 'high');
  g('blk.midCrouch', 'idle', -1, true, 'mid');
  g('blk.throw', 'idle', -1, false, 'throw', true, true);   // cg preserved on unblockable/throw
  g('blk.unblockable', 'idle', -1, false, 'unblockable', true, true);
  g('blk.bsBack', 'blockstun', -1, false, 'mid');
  g('blk.bsFwd', 'blockstun', 1, false, 'mid');
  g('blk.air', 'idle', -1, false, 'mid', false);
  g('blk.walk', 'walk', -1, false, 'mid');
  g('blk.attack', 'attack', -1, false, 'mid');
  g('blk.jump', 'jump', -1, false, 'mid');
  g('blk.crouchState', 'crouch', -1, false, 'mid');
  // crouchGuard is overwritten by each successful block
  const f = nat(); f.state = 'idle'; f.intent = it({ x: -1, down: false }); f.crouchGuard = true;
  bool('blk.overwrite.blocks', f.blocking('mid')); bool('blk.overwrite.cg', f.crouchGuard);
}

// ---------------------------------------------------------------- S13 heal / hurtRaw
{
  const f = nat();
  f.heal(50); num('heal.full', f.hp);
  f.hp = 900; f.heal(200); num('heal.clamp', f.hp);
  f.hp = 100; f.hurtRaw(150); num('hurt.floor', f.hp);
  f.hp = 1000; f.hurtRaw(0.5); num('hurt.small', f.hp);
  f.hp = 1; f.hurtRaw(5); num('hurt.atFloor', f.hp);
}

// ---------------------------------------------------------------- S14 buff()
{
  const f = nat();
  f.buffs.poison = { t: 2, mag: 1 };
  num('buff.poison.t', f.buff('poison').t); num('buff.poison.mag', f.buff('poison').mag);
  maybeNull('buff.speed.none', f.buff('speed'));
  f.buffs.poison.t = 0;
  maybeNull('buff.expired', f.buff('poison'));
  f.buffs.poison.t = -0.5;
  maybeNull('buff.negative', f.buff('poison'));
  // insertion order + update-in-place (the recorder dumps Object.entries order)
  const g2 = nat();
  g2.buffs.atk = { t: 7, mag: 1.3 };
  g2.buffs.speed = { t: 6, mag: 1.4 };
  g2.buffs.atk = { t: 3, mag: 1.1 };
  str('buff.order', Object.keys(g2.buffs).join(','));
  num('buff.orderAtkT', g2.buff('atk').t); num('buff.orderAtkMag', g2.buff('atk').mag);
  num('buff.orderSpeedT', g2.buff('speed').t);
}

// ---------------------------------------------------------------- S15 toNeutral
{
  const f = nat();
  f.state = 'attack'; f.move = { name: 'light', startup: 5, active: 3, recovery: 10, total: 18 };
  f.sf = 7; f.mf = 7; f.vx = 3; f.countering = true; f.y = 0;
  f.toNeutral();
  str('tn.ground.state', f.state); num('tn.ground.sf', f.sf);
  maybeNull('tn.ground.move', f.move);
  bool('tn.ground.countering', f.countering); num('tn.ground.vx', f.vx);
  const g2 = nat();
  g2.state = 'attack'; g2.move = null; g2.y = 0.5; g2.vx = 3;
  g2.toNeutral();
  str('tn.air.state', g2.state); num('tn.air.vx', g2.vx); num('tn.air.sf', g2.sf);
  const h = nat(); h.y = 0.01; h.toNeutral(); str('tn.edge01.state', h.state);
  const k = nat(); k.y = 0.02; k.toNeutral(); str('tn.edge02.state', k.state);
}

// ---------------------------------------------------------------- S16 reset gaps
{
  const f = nat();
  f.hp = 123; f.rage = 50; f.rageT = 10; f.state = 'hitstun'; f.stun = 5;
  f.x = 4; f.z = 1; f.vx = 2; f.disarmed = true; f.buffs.poison = { t: 3, mag: 1 };
  f.focus = 2; f.buffer = { ...it({ btn: 'A' }), t: 4, rising: false };
  f.move = { name: 'x' }; f.mf = 3; f.hitCount = 2; f.lastHitF = 500;
  f.riseTicks = 4; f.riseDown = true; f.flash = 3; f.afterimage = 9; f.wins = 1;
  f.combo = 3; f.countering = true; f.airAttackUsed = true; f.generalInvuln = 7; f.armorT = 2;
  f.evadeDir = 1; f.frozenEvade = it({ evade: true }); f.crouchGuard = true; f.hitShake = 4;
  f.intent = it({ x: 1, down: true, btn: 'C' });
  f.reset(-2.2);
  num('reset.x', f.x); num('reset.hp', f.hp); num('reset.rage', f.rage); num('reset.rageT', f.rageT);
  str('reset.state', f.state); num('reset.sf', f.sf); num('reset.stun', f.stun);
  num('reset.generalInvuln', f.generalInvuln); num('reset.armorT', f.armorT);
  num('reset.focus', f.focus); bool('reset.disarmed', f.disarmed);
  num('reset.buffCount', Object.keys(f.buffs).length);
  maybeNull('reset.buffer', f.buffer);
  maybeNull('reset.move', f.move);
  num('reset.mf', f.mf); num('reset.hitCount', f.hitCount); num('reset.lastHitF', f.lastHitF);
  num('reset.riseTicks', f.riseTicks); bool('reset.riseDown', f.riseDown);
  num('reset.flash', f.flash); num('reset.afterimage', f.afterimage);
  num('reset.wins', f.wins);
  num('reset.combo', f.combo); bool('reset.countering', f.countering); bool('reset.airAttackUsed', f.airAttackUsed);
  num('reset.evadeDir', f.evadeDir);
  maybeNull('reset.frozenEvade', f.frozenEvade);
  num('reset.z', f.z); num('reset.vx', f.vx); num('reset.intentX', f.intent.x);
  bool('reset.intentUp', f.intent.up);
  // the faithful gaps: reset() does NOT clear these
  bool('reset.crouchGuardKept', f.crouchGuard); num('reset.hitShakeKept', f.hitShake);
  maybeNull('reset.prevStateKept', f.prevState);
  bool('reset.hiddenKept', f.hidden);
  num('reset.facing', f.facing); num('reset.y', f.y); num('reset.vy', f.vy);
  num('reset.maxHp', f.maxHp);
}

// ---------------------------------------------------------------- write
const ids = new Set();
for (const o of out) {
  if (ids.has(o.id)) throw new Error('probe_fighter: duplicate id ' + o.id);
  ids.add(o.id);
}
const path = new URL('../crates/sim/tests/fighter-vectors.jsonl', import.meta.url);
writeFileSync(path, out.map((o) => JSON.stringify(o)).join('\n') + '\n');
console.log(`probe_fighter: wrote ${out.length} vectors to rust/crates/sim/tests/fighter-vectors.jsonl`);