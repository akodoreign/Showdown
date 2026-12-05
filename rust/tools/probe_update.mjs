// probe_update.mjs — U1-P4 vector generator for Fighter.update().
//
//   node rust/tools/probe_update.mjs        (run from the repo root)
//
// Imports the REAL js/fighter.js Fighter and runs the P4 scenarios (update head
// timers, buff tick / poison DoT / regen, stun/knockdown/down/getup/ko chain,
// evade run, dash + backstep lifecycle, jump, physics + clamps, taunt/grasp,
// blind-blocked motion specials, sample_buttons wiring through update, weapon
// pickup), emitting one JSON object per line to
// rust/crates/sim/tests/fighter-update-vectors.jsonl (same token format as
// probe_fighter.mjs). tests/update_parity.rs mirrors every scenario.
//
// P4 TRIPWIRE RULE: no scenario may reach startNormal/startSpecial/cancelInto/
// runMove (the Rust port panics there until P5). Consequences:
//   - no free-state fighter is ever updated with a btn intent;
//   - attack-state fighters are never updated at all;
//   - motion buffers use btn:null (an 'S'-btn special matches a btn-null want,
//     and the btn path below it is then skipped).
//
// num() rejects -0: JSON.stringify(-0) === "0" would silently lose the sign the
// Rust gate compares by to_bits(). (The frozen match-level schema has the same
// blind spot, so a -0/+0 divergence is unobservable there by design.)
//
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
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`probe_update: non-finite ${id} = ${v}`);
  if (Object.is(v, -0)) throw new Error(`probe_update: negative zero at ${id}`);
  out.push({ id, t: 'num', v });
};
const str = (id, v) => out.push({ id, t: 'str', v: String(v) });
const bool = (id, v) => out.push({ id, t: 'bool', v: !!v });
const nul = (id) => out.push({ id, t: 'null' });
const maybeNull = (id, v) => { if (v === null || v === undefined) nul(id); else out.push({ id, t: 'num', v }); };

// The game ref: P4 paths touch fx.dust / audio.sfx / onPickup only. Calls are
// recorded so the vectors pin the hook traffic itself (the Rust gate's
// StubHooks records the same).
const calls = [];
const game = {
  fx: {
    dust: (x, y, dir, z) => calls.push(['dust', x, y, dir, z]),
    healNumbers() {}, aura() {}, notes() {}, quake() {}, breath() {},
  },
  audio: { sfx: (name, delay, vol) => calls.push(['sfx', name, delay, vol]), voice() {}, duck() {} },
  onPickup: (f) => { calls.push(['pickup', f.side]); f.weaponDrop = null; },
  time: 0,
};
const it = (o = {}) => ({ x: 0, up: false, down: false, btn: null, motion: null, strength: 1, dash: 0, superReq: false, ...o });
const nat = () => new Fighter(BY_ID.natsuko, 1, game);
// Faraway dummy opponent: the P4 paths only read opp in the (unreachable)
// throw-close check, so its fields barely matter — but keep it valid.
const oppFar = () => { const o = nat(); o.x = 5; return o; };

// ---------------------------------------------------------------- S17 update head
{
  const opp = oppFar();
  const f = nat(); f.state = 'idle';
  f.rageT = 2; f.rage = 50; f.generalInvuln = 3; f.flash = 2; f.afterimage = 2;
  f.buffer = { ...it(), btn: null, t: 2, rising: false };
  f.vz = 0.5;
  f.update(it(), opp);
  num('upd.head.sf', f.sf); num('upd.head.vz', f.vz);
  num('upd.head.rageT', f.rageT); num('upd.head.rage', f.rage);
  num('upd.head.genInv', f.generalInvuln); num('upd.head.flash', f.flash);
  num('upd.head.afterimage', f.afterimage);
  num('upd.head.bufT', f.buffer.t); bool('upd.head.bufKept', !!f.buffer);
  f.update(it(), opp);
  num('upd.head2.sf', f.sf);
  num('upd.head2.rageT', f.rageT); num('upd.head2.rage', f.rage);   // rageT lands on 0 -> rage cleared
  num('upd.head2.genInv', f.generalInvuln); num('upd.head2.flash', f.flash);
  num('upd.head2.afterimage', f.afterimage);
  nul('upd.head2.buf', f.buffer);
  // Fractional rageT never lands on 0 -> rage survives (faithful quirk).
  const g = nat(); g.state = 'idle'; g.rageT = 1.5; g.rage = 40;
  g.update(it(), opp);
  num('upd.frac.rageT', g.rageT); num('upd.frac.rage', g.rage);
  g.update(it(), opp);
  num('upd.frac2.rageT', g.rageT); num('upd.frac2.rage', g.rage);
  g.update(it(), opp);
  num('upd.frac3.rageT', g.rageT); num('upd.frac3.rage', g.rage);
}

// ---------------------------------------------------------------- S18 buffs
{
  const opp = oppFar();
  // Buff ticks but sf%30 !== 0 -> no DoT yet.
  const f = nat(); f.state = 'idle';
  f.buffs.poison = { t: 2, mag: 1 };
  f.update(it(), opp);
  num('upd.buff.sf', f.sf); num('upd.buff.poisonT', f.buffs.poison.t); num('upd.buff.hp', f.hp);
  // Poison DoT at sf % 30 === 0 (sf starts 29 -> 30 after the head tick).
  const g = nat(); g.state = 'idle'; g.hp = 100;
  g.buffs.poison = { t: 5, mag: 1 }; g.sf = 29;
  g.update(it(), opp);
  num('upd.dot.sf', g.sf); num('upd.dot.hp', g.hp); num('upd.dot.poisonT', g.buffs.poison.t);
  // hp floor: poison never takes hp below 1.
  const h = nat(); h.state = 'idle'; h.hp = 1;
  h.buffs.poison = { t: 5, mag: 1 }; h.sf = 29;
  h.update(it(), opp);
  num('upd.dotFloor.hp', h.hp);
  // Regen heals maxHp * mag / 10 at sf % 30 === 0.
  const r = nat(); r.state = 'idle'; r.hp = 800;
  r.buffs.regen = { t: 5, mag: 1.3 }; r.sf = 29;
  r.update(it(), opp);
  num('upd.regen.hp', r.hp); num('upd.regen.t', r.buffs.regen.t);
  // Expired buff (t <= 0): no tick, no DoT.
  const e = nat(); e.state = 'idle'; e.hp = 50;
  e.buffs.poison = { t: 0, mag: 1 }; e.sf = 29;
  e.update(it(), opp);
  num('upd.expired.hp', e.hp); num('upd.expired.t', e.buffs.poison.t);
  // Insertion order is observable: poison->regen clamps differently than
  // regen->poison at the same starting hp (maxHp - 5).
  const o1 = nat(); o1.state = 'idle'; o1.sf = 29; o1.hp = o1.maxHp - 5;
  o1.buffs.poison = { t: 1, mag: 1 };
  o1.buffs.regen = { t: 1, mag: 1.3 };
  o1.update(it(), opp);
  num('upd.orderPR.hp', o1.hp);   // DoT first, heal clamps at maxHp
  const o2 = nat(); o2.state = 'idle'; o2.sf = 29; o2.hp = o2.maxHp - 5;
  o2.buffs.regen = { t: 1, mag: 1.3 };
  o2.buffs.poison = { t: 1, mag: 1 };
  o2.update(it(), opp);
  num('upd.orderRP.hp', o2.hp);   // heal clamps first, then DoT
}

// ---------------------------------------------------------------- S19 stun / knockdown / down / getup / ko
{
  const opp = oppFar();
  // Hitstun ticks down; toNeutral clears move/countering, zeroes vx on idle.
  const f = nat(); f.state = 'hitstun'; f.stun = 2; f.sf = 5; f.vx = 1;
  f.move = { name: 'x' }; f.countering = true;
  f.update(it(), opp);
  str('upd.stun1.state', f.state); num('upd.stun1.stun', f.stun); num('upd.stun1.sf', f.sf);
  f.update(it(), opp);
  str('upd.stun2.state', f.state); num('upd.stun2.stun', f.stun); num('upd.stun2.sf', f.sf);
  num('upd.stun2.vx', f.vx); bool('upd.stun2.countering', f.countering);
  maybeNull('upd.stun2.move', f.move);
  // Blockstun keeps crouchGuard through toNeutral.
  const g = nat(); g.state = 'blockstun'; g.stun = 1; g.crouchGuard = true;
  g.update(it(), opp);
  str('upd.bs.state', g.state); bool('upd.bs.cg', g.crouchGuard);
  // Stun 0 -> -1 still exits.
  const h = nat(); h.state = 'stunned'; h.stun = 0;
  h.update(it(), opp);
  str('upd.stun0.state', h.state); num('upd.stun0.stun', h.stun);
  // Knockdown -> down at grounded && sf > 4 (+ slam sfx).
  const k = nat(); k.state = 'knockdown'; k.sf = 4; k.vx = 2;
  calls.length = 0;
  k.update(it(), opp);
  str('upd.kd.state', k.state); num('upd.kd.sf', k.sf); num('upd.kd.vx', k.vx);
  const slam = calls.find(c => c[0] === 'sfx');
  str('upd.kd.sfx', slam[1]); num('upd.kd.sfxDelay', slam[2]); num('upd.kd.sfxVol', slam[3]);
  // sf 3 -> 4: not > 4, stays knockdown; knockdown friction is 0.8 only.
  const l = nat(); l.state = 'knockdown'; l.sf = 3; l.vx = 2;
  l.update(it(), opp);
  str('upd.kd2.state', l.state); num('upd.kd2.sf', l.sf); num('upd.kd2.vx', l.vx);
  // Airborne knockdown: no transition; gravity applies.
  const m = nat(); m.state = 'knockdown'; m.sf = 10; m.y = 0.5; m.vy = -0.1;
  m.update(it(), opp);
  str('upd.kd3.state', m.state); num('upd.kd3.sf', m.sf); num('upd.kd3.y', m.y); num('upd.kd3.vy', m.vy);
  // down -> getup at sf > 36 (invuln 24).
  const n = nat(); n.state = 'down'; n.sf = 36; n.hp = 500;
  n.update(it(), opp);
  str('upd.down.state', n.state); num('upd.down.sf', n.sf); num('upd.down.genInv', n.generalInvuln);
  // down + hp <= 0 -> ko (priority over getup).
  const p = nat(); p.state = 'down'; p.sf = 37; p.hp = 0;
  p.update(it(), opp);
  str('upd.ko.state', p.state);
  // down held: sf 35 -> 36 is not > 36.
  const q = nat(); q.state = 'down'; q.sf = 35; q.hp = 500;
  q.update(it(), opp);
  str('upd.down2.state', q.state); num('upd.down2.sf', q.sf);
  // getup -> neutral at sf > 22.
  const r = nat(); r.state = 'getup'; r.sf = 22;
  r.update(it(), opp);
  str('upd.getup.state', r.state); num('upd.getup.sf', r.sf);
  const s = nat(); s.state = 'getup'; s.sf = 21;
  s.update(it(), opp);
  str('upd.getup2.state', s.state); num('upd.getup2.sf', s.sf);
  // Frozen states: sf still ticks, friction still applies, nothing else.
  const t = nat(); t.state = 'win'; t.sf = 9; t.vx = 1;
  t.update(it(), opp);
  str('upd.frozen.state', t.state); num('upd.frozen.sf', t.sf); num('upd.frozen.vx', t.vx);
}

// ---------------------------------------------------------------- S20 evade run
{
  const opp = oppFar();
  // Dodge entry from idle via live press (depth truthy -> dodge, dir +1).
  const f = nat(); f.state = 'idle';
  f.update(it({ evade: true, depth: 1 }), opp);
  str('evd.dodge.state', f.state); num('evd.dodge.dir', f.evadeDir); num('evd.dodge.sf', f.sf);
  num('evd.dodge.vz', f.vz); num('evd.dodge.vx', f.vx); num('evd.dodge.z', f.z);
  // Run out the 18-frame cycle; sf=10 is past travelFrames -> stationary.
  for (let i = 2; i <= 19; i++) {
    f.update(it(), opp);
    if (i === 11) num('evd.dodge.vz10', f.vz);
  }
  str('evd.dodge.end.state', f.state); num('evd.dodge.end.sf', f.sf);
  num('evd.dodge.end.z', f.z); num('evd.dodge.end.vx', f.vx); num('evd.dodge.end.vz', f.vz);
  // Roll entry (depth falsy, x truthy -> roll, dir -1; vx = facing * delta).
  const g = nat(); g.state = 'idle'; g.facing = 1;
  g.update(it({ evade: true, x: -1 }), opp);
  str('evd.roll.state', g.state); num('evd.roll.dir', g.evadeDir);
  num('evd.roll.vx', g.vx); num('evd.roll.vz', g.vz); num('evd.roll.x', g.x);
  for (let i = 2; i <= 29; i++) g.update(it(), opp);
  str('evd.roll.end.state', g.state); num('evd.roll.end.sf', g.sf);
  num('evd.roll.end.x', g.x); num('evd.roll.end.vx', g.vx);
  // Direction edges: depth 0 + x 0 -> dodge, dir +1 (the || chain's 1).
  const h = nat(); h.state = 'idle';
  h.update(it({ evade: true, x: 0, depth: 0 }), opp);
  str('evd.zero.state', h.state); num('evd.zero.dir', h.evadeDir);
  // depth truthy beats x: dodge, dir = sign(depth).
  const k = nat(); k.state = 'idle';
  k.update(it({ evade: true, x: 2, depth: -1 }), opp);
  str('evd.depth.state', k.state); num('evd.depth.dir', k.evadeDir);
  // Negative-x roll with facing -1: vx = facing * delta flips positive.
  const m = nat(); m.state = 'idle'; m.facing = -1;
  m.update(it({ evade: true, x: -1 }), opp);
  str('evd.rollneg.state', m.state); num('evd.rollneg.dir', m.evadeDir); num('evd.rollneg.vx', m.vx);
  // frozenEvade: held() stashed a press; update consumes and clears it.
  const n = nat(); n.state = 'idle';
  n.frozenEvade = it({ evade: true, x: -1 });
  n.update(it(), opp);
  str('evd.frozen.state', n.state); num('evd.frozen.dir', n.evadeDir);
  nul('evd.frozen.cleared', n.frozenEvade);
  // Evade while not free: skipped, falls through (x=1 -> walk).
  const p = nat(); p.state = 'blockstun'; p.stun = 5;
  p.neutralInput(it({ evade: true, x: 1 }), opp);
  str('evd.notfree.state', p.state); num('evd.notfree.sf', p.sf); num('evd.notfree.vx', p.vx);
}

// ---------------------------------------------------------------- S21 dash + backstep
{
  const opp = oppFar();
  // Dash entry: dust hook at -facing.
  calls.length = 0;
  const f = nat(); f.state = 'idle'; f.facing = 1;
  f.update(it({ dash: 1 }), opp);
  str('dsh.state', f.state); num('dsh.sf', f.sf);
  str('dsh.dustKind', calls[0][0]); num('dsh.dustX', calls[0][1]); num('dsh.dustY', calls[0][2]);
  num('dsh.dustDir', calls[0][3]); num('dsh.dustZ', calls[0][4]);
  // Dash continues: vx = facing * 7.5/60 * speedMul each tick, no friction.
  f.update(it(), opp);
  num('dsh.vx', f.vx); num('dsh.sf2', f.sf); num('dsh.x', f.x);
  // Dash end: sf > 14 -> toNeutral.
  const g = nat(); g.state = 'dash'; g.sf = 14; g.facing = 1;
  g.update(it(), opp);
  str('dsh.end.state', g.state); num('dsh.end.sf', g.sf); num('dsh.end.vx', g.vx);
  // Dash cancel via motion-only intent: no buffer, no btn -> want null ->
  // neutralInput falls through to idle (leaves dash immediately).
  const h = nat(); h.state = 'dash'; h.sf = 5;
  h.update(it({ motion: 'bogus' }), opp);
  str('dsh.cancel.state', h.state); num('dsh.cancel.sf', h.sf);
  // Backstep: full hop arc + invuln window + landing transition.
  const k = nat(); k.state = 'idle'; k.facing = 1;
  k.update(it({ dash: -1 }), opp);
  str('bst.state', k.state); num('bst.sf', k.sf); num('bst.vy', k.vy); num('bst.vx', k.vx);
  num('bst.y', k.y); num('bst.x', k.x);
  for (let i = 2; i <= 24; i++) {
    k.update(it(), opp);
    num(`bst.u${i}.sf`, k.sf); str(`bst.u${i}.state`, k.state);
    num(`bst.u${i}.genInv`, k.generalInvuln); num(`bst.u${i}.y`, k.y);
    num(`bst.u${i}.vy`, k.vy); num(`bst.u${i}.vx`, k.vx); num(`bst.u${i}.x`, k.x);
  }
}

// ---------------------------------------------------------------- S22 jump
{
  const opp = oppFar();
  // Jump entry: vy = 10.4/60, then gravity ticks in the same frame.
  const f = nat(); f.state = 'idle'; f.facing = 1;
  f.update(it({ up: true }), opp);
  str('jmp.state', f.state); num('jmp.sf', f.sf); num('jmp.vy', f.vy);
  num('jmp.vx', f.vx); num('jmp.y', f.y); bool('jmp.aau', f.airAttackUsed);
  // Jump with direction: vx = x * facing * 3/60 * speedMul.
  const g = nat(); g.state = 'idle'; g.facing = 1;
  g.update(it({ up: true, x: 1 }), opp);
  num('jmp.x.vy', g.vy); num('jmp.x.vx', g.vx); num('jmp.x.y', g.y);
  // Landing: physics grounds it this frame, sf > 2 next frame -> toNeutral + land().
  const h = nat(); h.state = 'jump'; h.sf = 3; h.y = 0.005; h.vy = -0.05;
  calls.length = 0;
  h.update(it(), opp);
  str('jmp.land1.state', h.state); num('jmp.land1.sf', h.sf); num('jmp.land1.y', h.y); num('jmp.land1.vy', h.vy);
  h.update(it(), opp);
  str('jmp.land2.state', h.state); num('jmp.land2.sf', h.sf);
  const sfx = calls.find(c => c[0] === 'sfx');
  str('jmp.land.sfx', sfx[1]); num('jmp.land.sfxDelay', sfx[2]); num('jmp.land.sfxVol', sfx[3]);
  const dust = calls.find(c => c[0] === 'dust');
  str('jmp.land.dustKind', dust[0]); num('jmp.land.dustX', dust[1]); num('jmp.land.dustY', dust[2]);
  num('jmp.land.dustDir', dust[3]); num('jmp.land.dustZ', dust[4]);
  // sf boundary: jump grounded sf=2 -> 3 is not > 2, stays jump.
  const k = nat(); k.state = 'jump'; k.sf = 2; k.y = 0; k.vy = 0;
  k.update(it(), opp);
  str('jmp.edge.state', k.state); num('jmp.edge.sf', k.sf);
}

// ---------------------------------------------------------------- S23 physics
{
  const opp = oppFar();
  // Fall from y=0.5: neutralInput returns early while airborne; gravity ticks.
  const f = nat(); f.state = 'idle'; f.y = 0.5; f.vy = 0;
  f.update(it(), opp);
  num('phys.fall1.vy', f.vy); num('phys.fall1.y', f.y); str('phys.fall1.state', f.state);
  let frames = 1;
  while (f.y > 0 && frames < 200) { f.update(it(), opp); frames++; }
  num('phys.fall.frames', frames); num('phys.fall.y', f.y); num('phys.fall.vy', f.vy);
  str('phys.fall.state', f.state);
  // Floaty move: gravity * 0.6.
  const g = nat(); g.state = 'idle'; g.y = 0.5; g.vy = 0;
  g.move = { name: 'x', floaty: true };
  g.update(it(), opp);
  num('phys.floaty.vy', g.vy); num('phys.floaty.y', g.y);
  // Friction: idle * 0.7; knockdown * 0.8 only.
  const h = nat(); h.state = 'idle'; h.vx = 2;
  h.update(it(), opp);
  num('phys.fric.idle.vx', h.vx);
  const k = nat(); k.state = 'knockdown'; k.sf = 1; k.vx = 2;
  k.update(it(), opp);
  num('phys.fric.kd.vx', k.vx); str('phys.fric.kd.state', k.state);
  // Walk: forward stat, backward * 0.78, then friction.
  const w = nat(); w.state = 'walk'; w.facing = 1;
  w.update(it({ x: 1 }), opp);
  str('phys.walk.state', w.state); num('phys.walk.vx', w.vx); num('phys.walk.vz', w.vz);
  const w2 = nat(); w2.state = 'walk'; w2.facing = 1;
  w2.update(it({ x: -1 }), opp);
  num('phys.walkneg.vx', w2.vx);
  // Diagonal walk: the hypot call site — vx/vz share the diagonal divisor.
  const d = nat(); d.state = 'walk'; d.facing = 1;
  d.update(it({ x: 1, depth: 1 }), opp);
  num('phys.diag.vx', d.vx); num('phys.diag.vz', d.vz); num('phys.diag.z', d.z);
  // X clamp at STAGE_HALF.
  const c = nat(); c.state = 'walk'; c.facing = 1; c.x = 6.18;
  c.update(it({ x: 1 }), opp);
  num('phys.clampX.x', c.x);
  // Z clamp at STAGE_DEPTH over repeated depth walks.
  const zc = nat(); zc.state = 'walk'; zc.facing = 1; zc.z = 1.6;
  for (let i = 0; i < 10; i++) zc.update(it({ depth: 1 }), opp);
  num('phys.clampZ.z', zc.z);
  // vz head reset: a stale vz never survives a frame.
  const e = nat(); e.state = 'idle'; e.vz = 0.5; e.z = 0.3;
  e.update(it(), opp);
  num('phys.vzReset.vz', e.vz); num('phys.vzReset.z', e.z);
}

// ---------------------------------------------------------------- S24 taunt / grasp
{
  const opp = oppFar();
  // Taunt entry: state/sf/vx reset.
  const f = nat(); f.state = 'idle'; f.vx = 2;
  f.update(it({ taunt: true }), opp);
  str('tnt.state', f.state); num('tnt.sf', f.sf); num('tnt.vx', f.vx);
  // Taunt state: buffer cleared each tick, sf still counts.
  f.buffer = { ...it(), btn: 'A', t: 3, rising: false };
  f.update(it(), opp);
  nul('tnt2.buf', f.buffer); str('tnt2.state', f.state); num('tnt2.sf', f.sf);
  // Taunt while not free: skipped, falls through to idle.
  const g = nat(); g.state = 'blockstun'; g.stun = 5;
  g.neutralInput(it({ taunt: true }), opp);
  str('tnt.notfree.state', g.state);
  // graspHold: Match owns completion; buffer cleared, sf ticks.
  const h = nat(); h.state = 'graspHold';
  h.buffer = { ...it(), btn: 'A', t: 3, rising: false };
  h.update(it(), opp);
  nul('grasp.buf', h.buffer); str('grasp.state', h.state); num('grasp.sf', h.sf);
  // grasped: same case.
  const k = nat(); k.state = 'grasped';
  k.update(it(), opp);
  str('grasped.state', k.state); num('grasped.sf', k.sf);
}

// ---------------------------------------------------------------- S25 blind blocks motion specials
{
  const opp = oppFar();
  const f = nat(); f.state = 'idle';
  // Natsuko's spearthrow: input '236', btn 'S' — a btn-null want matches
  // (predicate: s.btn === 'S' ? want.btn !== 'D' : want.btn === 'D').
  const sp = f.def.specials.find(s => s.input === '236');
  str('blind.spId', sp.id);
  // blind blocks the special and FALLS THROUGH: the buffer survives (decayed
  // by the head tick) and the intent lands on idle (no x/up/down).
  f.buffer = { ...it(), btn: null, motion: '236', t: 5, rising: false };
  f.buffs.blind = { t: 5, mag: 1 };
  f.update(it(), opp);
  str('blind.state', f.state);
  num('blind.bufT', f.buffer.t); str('blind.bufMotion', f.buffer.motion);
  nul('blind.bufBtn', f.buffer.btn);
  num('blind.blindT', f.buffs.blind.t);
  // Non-matching motion: find fails -> same fall-through, buffer survives.
  const g = nat(); g.state = 'idle';
  g.buffer = { ...it(), btn: null, motion: '999', t: 5, rising: false };
  g.update(it(), opp);
  str('blind.nomatch.state', g.state); num('blind.nomatch.bufT', g.buffer.t);
}

// ---------------------------------------------------------------- S26 sample_buttons wiring through update
{
  const opp = oppFar();
  // update() samples with frozen=false: buffer lives t=8, not 10.
  const f = nat(); f.state = 'dodge'; f.sf = 5; f.evadeDir = 1;
  f.update(it({ btn: 'A' }), opp);
  str('buf.dodge.btn', f.buffer.btn); num('buf.dodge.t', f.buffer.t);
  bool('buf.dodge.rising', f.buffer.rising);
  str('buf.dodge.state', f.state); num('buf.dodge.sf', f.sf);
  num('buf.dodge.vz', f.vz);
  // rising tag: B press with riseTicks > 0 (blockstun+crouchGuard is ready).
  const g = nat(); g.state = 'blockstun'; g.stun = 5; g.crouchGuard = true; g.riseTicks = 3;
  g.update(it({ btn: 'B' }), opp);
  str('buf.rise.btn', g.buffer.btn); num('buf.rise.t', g.buffer.t);
  bool('buf.rise.rising', g.buffer.rising);
  num('buf.rise.riseTicks', g.riseTicks); num('buf.rise.stun', g.stun);
  str('buf.rise.state', g.state);
  // riseDown chain: a down-press zeroes riseTicks and clears rising; the next
  // clean frame re-arms riseTicks=6 via `else if (riseDown)`.
  const h = nat(); h.state = 'blockstun'; h.stun = 5; h.crouchGuard = true;
  h.update(it({ btn: 'B', down: true }), opp);
  bool('buf.chain.riseDown', h.riseDown); num('buf.chain.riseTicks', h.riseTicks);
  bool('buf.chain.rising', h.buffer.rising); num('buf.chain.t', h.buffer.t);
  h.update(it({ btn: 'B' }), opp);
  bool('buf.chain2.riseDown', h.riseDown); num('buf.chain2.riseTicks', h.riseTicks);
  bool('buf.chain2.rising', h.buffer.rising);
  num('buf.chain2.stun', h.stun);
}

// ---------------------------------------------------------------- S27 weapon pickup
{
  const opp = oppFar();
  // Near drop + grounded + free -> pickup (onPickup clears weaponDrop).
  calls.length = 0;
  const f = nat(); f.state = 'idle'; f.disarmed = true;
  f.weaponDrop = { x: f.x + 0.3, z: f.z };
  f.update(it(), opp);
  bool('pk.near.disarmed', f.disarmed); nul('pk.near.drop', f.weaponDrop);
  num('pk.near.pickups', calls.filter(c => c[0] === 'pickup').length);
  num('pk.near.pickupSide', calls.find(c => c[0] === 'pickup')[1]);
  // Boundary: hypot(0.3, 0.4) === 0.5 exactly -> NOT < 0.5 -> no pickup.
  const g = nat(); g.state = 'idle'; g.disarmed = true;
  g.weaponDrop = { x: g.x + 0.3, z: g.z + 0.4 };
  g.update(it(), opp);
  bool('pk.edge.disarmed', g.disarmed);
  num('pk.edge.pickups', calls.filter(c => c[0] === 'pickup').length);
  // Just inside / just outside the radius.
  const h = nat(); h.state = 'idle'; h.disarmed = true;
  h.weaponDrop = { x: h.x + 0.29, z: h.z + 0.4 };
  h.update(it(), opp);
  bool('pk.in.disarmed', h.disarmed);
  const k = nat(); k.state = 'idle'; k.disarmed = true;
  k.weaponDrop = { x: k.x + 0.31, z: k.z + 0.4 };
  k.update(it(), opp);
  bool('pk.out.disarmed', k.disarmed);
  // Not free (jump) -> no pickup.
  const m = nat(); m.state = 'jump'; m.sf = 1; m.disarmed = true; m.y = 0;
  m.weaponDrop = { x: m.x + 0.1, z: m.z };
  m.update(it(), opp);
  bool('pk.jump.disarmed', m.disarmed); str('pk.jump.state', m.state);
  // Not grounded -> no pickup.
  const n = nat(); n.state = 'idle'; n.y = 0.5; n.disarmed = true;
  n.weaponDrop = { x: n.x + 0.1, z: n.z };
  n.update(it(), opp);
  bool('pk.air.disarmed', n.disarmed);
  // Disarmed with no drop record -> nothing happens.
  const p = nat(); p.state = 'idle'; p.disarmed = true;
  p.update(it(), opp);
  bool('pk.nodrop.disarmed', p.disarmed);
}

// ---------------------------------------------------------------- write
const target = new URL('../crates/sim/tests/fighter-update-vectors.jsonl', import.meta.url);
writeFileSync(target, out.map(o => JSON.stringify(o)).join('\n') + '\n');
console.log(`probe_update: wrote ${out.length} vectors to ${target.pathname}`);
const groups = {};
for (const o of out) {
  const g = o.id.split('.')[0];
  groups[g] = (groups[g] || 0) + 1;
}
console.log('probe_update: groups', JSON.stringify(groups));