// probe_counterstrike.mjs — U1-P7 counterStrike() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// the counter-attacker (def) with a razor counter move + the countered fighter
// (att), calls counterStrike(def, att) once, and records the post-call state of
// both fighters + the Match + the ordered hook call stream (calls cleared after
// construction so the stream belongs to counterStrike/ko alone). This gates
// matchsim.rs Match::counter_strike against the JS oracle.
// Regenerate after any change to js/game.js or js/roster.js:
//   node rust/tools/probe_counterstrike.mjs > rust/crates/sim/tests/counterstrike-vectors.jsonl
//
// counterStrike(def, att) (game.js:454-471): def is the COUNTER-ATTACKER, att
// the one who gets read. def is repositioned past att (att.x - att.facing*0.2,
// clamped, +att.facing*0.9), turned to face att, and its move is rebuilt into
// the counter-attack (counter null, total 22, startup 2, active 4, recovery 16,
// dmg 0; frames render-only). att takes counterDmg * def.dmgMul() / att.defense.
// A lethal counter ends the round via ko(def, att, m) — SWAPPED roles (def wins).
// Otherwise att is knocked down (vy 5/60) and a 'hit' event fires with
// attacker=def.def.id / defender=att.def.id / counter:true. popup uses
// m.def.name. wearDamage + fx.sparks/ring/blood are render-only — dropped.
// counterStrike draws NO rng.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'counterstrike', p1, p2, seed, defIdx, attIdx,
//    setup:{ax, az, afacing, ahp, dx, dz, dfacing, draging},
//    rngBefore, rngAfter,
//    post:{ defX, defZ, defFacing, defCountering, defMf,
//           defMoveName, defMoveSpecial, defMoveSuper, defMoveTotal,
//           defMoveStartup, defMoveActive, defMoveRecovery, defMoveDmg,
//           defMoveCounterNull,
//           attHp, attFlash, attMove, attState, attSf, attVy, attVx,
//           hitstop, shakeT, shakeMag },
//    calls:[[name, ...args], ...]}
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

// natsuko's razor counter special — the move's `def` record (popup reads .name).
const RAZOR = ROSTER.find((r) => r.id === 'natsuko').specials.find((s) => s.id === 'razor');

// A minimal counter move object: only the fields counterStrike reads/observes.
// `def` is the razor special (so m.def.name = "Razor's Edge"); counterDmg /
// counterAnim mirror what start_special would store for a counter special.
// The rebuild overwrites total/startup/active/recovery/dmg/counter, so their
// pre-values are irrelevant; name/special/super are spread through.
function counterMove() {
  return { name: 'razor', def: RAZOR, special: true, super: false, counterDmg: 110, counterAnim: 'spin' };
}

// --- ctx stubs: record every sink counterStrike + ko can reach.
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

function scenario(id, {
  p1 = 'natsuko', p2 = 'rensei', seed = 4242,
  defIdx = 0, attIdx = 1,
  ax = 2.0, az = 0.0, afacing = -1, ahp = 950,
  dx = -1.0, dz = 0.0, dfacing = 1, draging = false,
} = {}) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  const defF = match.f[defIdx];
  const attF = match.f[attIdx];
  // --- plant the countered fighter (att).
  attF.x = ax; attF.z = az; attF.facing = afacing; attF.hp = ahp;
  // --- plant the counter-attacker (def): mid a razor counter, countering armed.
  defF.x = dx; defF.z = dz; defF.facing = dfacing;
  defF.move = counterMove();
  defF.countering = true;
  if (draging) { defF.rageT = 600; defF.rage = 100; }
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to counterStrike (+ ko) alone
  match.counterStrike(defF, attF);
  const mv = defF.move;
  out({
    id, t: 'counterstrike', p1, p2, seed, defIdx, attIdx,
    setup: { ax, az, afacing, ahp, dx, dz, dfacing, draging },
    rngBefore, rngAfter: match.rng.calls,
    post: {
      defX: defF.x, defZ: defF.z, defFacing: defF.facing, defCountering: defF.countering, defMf: defF.mf,
      defMoveName: mv ? mv.name : null,
      defMoveSpecial: mv ? !!mv.special : null,
      defMoveSuper: mv ? !!mv.super : null,
      defMoveTotal: mv ? mv.total : null,
      defMoveStartup: mv ? mv.startup : null,
      defMoveActive: mv ? mv.active : null,
      defMoveRecovery: mv ? mv.recovery : null,
      defMoveDmg: mv ? mv.dmg : null,
      defMoveCounterNull: mv ? mv.counter === null : null,
      attHp: attF.hp, attFlash: attF.flash,
      attMove: attF.move ? attF.move.name : null,
      attState: attF.state, attSf: attF.sf, attVy: attF.vy, attVx: attF.vx,
      hitstop: match.hitstop, shakeT: match.shakeT, shakeMag: match.shakeMag,
    },
    calls,
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 4242;
// Normal: att faces left (-1) -> def repositioned to att.x + (-1)*0.7 = 1.3,
// facing = (2.0 > 1.3) ? 1 = +1. Non-lethal (rensei 950 hp survives 110 dmg).
scenario('counterstrike.normal', { seed: S });
// Facing left: att faces right (+1) -> def.x = 2.0 + 0.7 = 2.7, facing =
// (2.0 > 2.7) ? ... false -> -1.
scenario('counterstrike.facing-left', { seed: S, afacing: 1 });
// Wall clamp: att.x=6.0 facing +1 -> raw def.x = 6.7 > STAGE_HALF -> clamped 6.2.
scenario('counterstrike.clamp', { seed: S, ax: 6.0, afacing: 1 });
// Lethal: rensei at 50 hp eats 110*1.0/0.95 -> hp 0 -> ko(def, att, m), SWAPPED
// (natsuko wins). att state/vy/vx come from ko (vy 6/60), not counterStrike.
scenario('counterstrike.lethal', { seed: S, ahp: 50 });
// Raging: natsuko rageT 600 -> dmgMul 1.3 -> dmg 110*1.3/0.95 = 150.5 (vs 115.8).
scenario('counterstrike.raging', { seed: S, draging: true });