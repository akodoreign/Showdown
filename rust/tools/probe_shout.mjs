// probe_shout.mjs — U1-P8 shout parity vectors (game.js:637-647).
//
// Imports the REAL js/game.js Match + js/roster.js over the same ctx stub
// surface as probe_p7a.mjs (record-harness.md §4), builds a match, overrides
// the two fighters' sim fields, then calls Match.shout(attacker, sp) and
// records the victim's post-state + every hud.popup call. shout emits no
// audio and no sim-affecting hooks beyond popup; the fx.ring particle is
// render-only and deliberately NOT recorded (the Rust port emits no particles).
//
// Four real roster shout specials drive most scenarios (exact field values, no
// transcription); synthetic sp objects cover the branches the roster never
// exercises (absent range -> 2.5, absent color -> 0xffffff, absent text, the
// full-combo intersection, and a low-hp floor test).
//
// Regenerate after any change to js/game.js, js/roster.js or js/fighter.js:
//   node rust/tools/probe_shout.mjs > rust/crates/sim/tests/shout-vectors.jsonl
//
// Vector shape (one JSON line per scenario):
//   {id, func:'shout', p1, p2, attSide, phase,
//    f0:{...}, f1:{...},                 // attacker/victim descriptors as fed
//    sp:{dmg,range,stun,push,text,color,debuff_atkdown},   // null when absent
//    out:{hp,flash,vx,state,stun,sf,moveNull,
//         atkdown:{t,mag}|null,
//         popups:[[side,text,color],...]}}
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

// Module-level popup sink. Every scenario's hud.popup closure captures this one
// binding; the emitter clears it (length = 0) before each shout so the recorded
// array belongs to exactly one call.
const popups = [];

// --- ctx stubs (probe_p7a.mjs surface; only hud.popup records) --------------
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
  const audio = { sfx() {}, voice: () => undefined, duck() {}, playMusic() {} };
  const hud = {
    update() {}, announce() {}, callout() {}, comboCount() {}, comboEnd() {}, cutFighter: null,
    cutIn() {}, flash() {}, stamp() {}, victory() {}, victoryOff() {}, show() {}, wipe() {},
    popup: (side, text, color) => { popups.push([side, text, color]); },
  };
  const ctx = { scene, camera, fx, audio, hud, input, visuals: { views: [null, null], dispose() {} }, events: () => {}, arena: undefined };
  return ctx;
}

function build(p1, p2, seed = 12345) {
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  return new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, makeCtx());
}

// Apply a fighter descriptor. Only fields present are written, so a scenario can
// leave position/state at construction defaults. `invuln` goes through the
// setter (-> generalInvuln); `armor` plants a live armor buff so buff('armor')
// is truthy; `hp` seeds the floor test.
function setup(f, d) {
  if (d.state !== undefined) f.state = d.state;
  if (d.x !== undefined) f.x = d.x;
  if (d.y !== undefined) f.y = d.y;
  if (d.z !== undefined) f.z = d.z;
  if (d.facing !== undefined) f.facing = d.facing;
  if (d.vx !== undefined) f.vx = d.vx;
  if (d.vy !== undefined) f.vy = d.vy;
  if (d.vz !== undefined) f.vz = d.vz;
  if (d.mf !== undefined) f.mf = d.mf;
  if (d.sf !== undefined) f.sf = d.sf;
  if (d.move !== undefined) f.move = d.move;
  if (d.rageT !== undefined) f.rageT = d.rageT;
  if (d.disarmed !== undefined) f.disarmed = d.disarmed;
  if (d.hp !== undefined) f.hp = d.hp;
  if (d.invuln !== undefined) f.invuln = d.invuln;
  if (d.armor) f.buffs.armor = { t: 5, mag: 1 };
}

// Look up a real roster special by id (shout reads sp independent of owner).
function specialById(id) {
  const sp = ROSTER.flatMap((r) => r.specials || []).find((s) => s.id === id);
  if (!sp) throw new Error(`unknown special: ${id}`);
  return sp;
}

// The sp fields shout reads, recorded uniformly (null when the field is absent)
// so the Rust gate can rebuild an equivalent Special from the vector alone.
function spConfig(sp) {
  return {
    dmg: sp.dmg ?? null,
    range: sp.range ?? null,
    stun: sp.stun ?? null,
    push: sp.push ?? null,
    text: sp.text ?? null,
    color: sp.color ?? null,
    debuff_atkdown: sp.debuff?.atkdown ?? null,
  };
}

// --- emitter ----------------------------------------------------------------
function shout(id, p1, p2, attSide, f0, f1, sp, phase = 'fight') {
  const m = build(p1, p2);
  setup(m.f[0], f0);
  setup(m.f[1], f1);
  m.phase = phase;
  popups.length = 0;
  m.shout(m.f[attSide], sp);
  const o = m.f[1 - attSide];
  out({
    id, func: 'shout', p1, p2, attSide, phase,
    f0, f1, sp: spConfig(sp),
    out: {
      hp: o.hp, flash: o.flash, vx: o.vx, state: o.state,
      stun: o.stun, sf: o.sf, moveNull: o.move === null,
      atkdown: o.buffs.atkdown ? { t: o.buffs.atkdown.t, mag: o.buffs.atkdown.mag } : null,
      popups: popups.map((p) => [p[0], p[1], p[2]]),
    },
  });
}

const NAT = 'natsuko', YOS = 'yosai';
const INTERROGATE = specialById('interrogate');
const SOULROAR = specialById('soulroar');
const WORDSPEACE = specialById('wordspeace');
const SOULSROAR = specialById('soulsroar');

// --- scenarios ---------------------------------------------------------------
// 1. phase 'ko' -> shout returns before the ring; victim untouched, no popup.
shout('sh.phase-ko', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  SOULROAR, 'ko');

// 2. distance (6) > sp.range (2.4) -> guard; victim untouched.
shout('sh.out-of-range', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 5, y: 0, z: 0, vy: 0, hp: 1000 },
  SOULROAR);

// 3. sp with no range and no color -> default range 2.5 (distance 2 lands) and
//    popup color defaults to 0xffffff.
shout('sh.default-range', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  { dmg: 30, text: 'X' });

// 4. victim invulnerable -> guard; untouched.
shout('sh.invuln', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000, invuln: 5 },
  SOULROAR);

// 5. victim already KO -> guard; untouched.
shout('sh.o-ko', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'ko', x: 1, y: 0, z: 0, vy: 0, hp: 0 },
  SOULROAR);

// 6. wordspeace: dmg 0 is falsy -> no hp cut; debuff.atkdown 6 -> buff; text
//    PEACE -> popup; no stun, no push.
shout('sh.wordspeace', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  WORDSPEACE);

// 7. big dmg on low hp -> hp floors at 1 (Math.max(1, ...)); flash 4.
shout('sh.dmg-floor', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 50 },
  { dmg: 200, range: 3, text: 'BIG', color: 0xff0000 });

// 8. soulroar: dmg + push + stun + popup, no debuff (grounded idle victim).
shout('sh.soulroar', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  SOULROAR);

// 9. push with attacker facing -1 -> victim vx is negative.
shout('sh.push-negative', NAT, YOS, 0,
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, facing: -1 },
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, vx: 0, hp: 1000 },
  { push: 3, range: 3 });

// 10. interrogate: dmg + stun + text but NO push -> victim vx preserved (0.5).
shout('sh.interrogate', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, vx: 0.5, hp: 1000 },
  INTERROGATE);

// 11. victim taunting -> stun fires through the `state === 'taunt'` branch.
shout('sh.stun-taunt', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'taunt', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  INTERROGATE);

// 12. victim armored -> stun blocked (state stays idle) though dmg/push land.
shout('sh.stun-armor', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000, armor: true },
  SOULROAR);

// 13. victim airborne (y 1, vy 0.1) -> not grounded -> stun blocked.
shout('sh.stun-airborne', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 1, z: 0, vy: 0.1, hp: 1000 },
  SOULSROAR);

// 14. sp with no text -> damage + stun land but NO popup.
shout('sh.no-text', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, hp: 1000 },
  { dmg: 40, range: 3, stun: 20 });

// 15. attacker on side 1 -> victim is side 0; popup carries the VICTIM's side.
shout('sh.swap-side', NAT, YOS, 1,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1, hp: 1000 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, facing: -1 },
  SOULROAR);

// 16. every optional field present -> dmg + debuff + push + stun + popup fire.
shout('sh.full-combo', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'idle', x: 1, y: 0, z: 0, vy: 0, vx: 0, hp: 1000 },
  { dmg: 50, range: 3, stun: 30, push: 4, text: 'COMBO', color: 0x00ff00, debuff: { atkdown: 5 } });

// 17. the stun branch's `o.move = null; o.sf = 0` are unobservable in scenarios
//     1-16 (a constructed fighter's move/sf are already null/0). Plant a live
//     move + sf on an attacking victim so the stun CLEAR is seen flipping both.
shout('sh.stun-clears-move', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'attack', x: 1, y: 0, z: 0, vy: 0, sf: 7, move: { name: 'slash' }, hp: 1000 },
  INTERROGATE);

// 18. the inverse: a shout WITHOUT stun (wordspeace) leaves move/sf/state intact
//     even though dmg/debuff/popup still fire — guards against "always clear".
shout('sh.nostun-keeps-move', NAT, YOS, 0,
  { state: 'idle', x: -1, y: 0, z: 0, vy: 0, facing: 1 },
  { state: 'attack', x: 1, y: 0, z: 0, vy: 0, sf: 7, move: { name: 'slash' }, hp: 1000 },
  WORDSPEACE);