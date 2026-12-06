// probe_superflash.mjs — U1-P10b superFlash() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, then
// calls superFlash(f, sp) and records the post-call state + the ordered hook
// call stream (calls cleared after construction so the stream belongs to
// superFlash alone). This gates matchsim.rs Match::super_flash against the JS
// oracle. Regenerate after any change to js/game.js, js/roster.js or
// js/fighter.js:
//   node rust/tools/probe_superflash.mjs > rust/crates/sim/tests/superflash-vectors.jsonl
//
// What superFlash exercises (game.js:543-549):
//   - freeze = 48 (assignment, not max/increment — the freeze-pre scenario
//     pins overwrite of a pre-existing 10).
//   - hud.cutIn(f.def, sp.name) — recorded as [cutIn, def.id, name]; the def's
//     sim-relevant half is its id.
//   - audio.sfx('superFlash'), audio.duck?.(0.35, 1.1).
//   - emit 'super' { fighter: f.def.id, move: sp.name }.
//   - fx.ring (:547) is render-only and emits no call here (its absence from
//     the stream is the pin).
//   - The caster is strictly read-only (the full snap proves it); superFlash
//     draws NO rng (rngAfter === rngBefore).
//   - Roster super names carry an em-dash (natsuko 'Veil of Spirits — Twin
//     Whirl'), so the vectors also exercise the gate's UTF-8 string parser.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'superflash', p1, p2, seed, fIdx, spName, freezePre,
//    rngBefore, rngAfter, freeze, caster:{snap}, calls:[[name, ...args], ...]}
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

// --- ctx stubs (record-sim.mjs §4 — full surface, no-ops except the recorders)
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: {} });
const fx = {
  aura() {}, blood() {}, breath() {}, dressProjectile() {}, dust() {}, healNumbers() {},
  impact() {}, notes() {}, pillarMesh() {}, projTrail() {}, quake() {}, rageFlame() {},
  ring() {}, slash() {}, sparks() {}, warn() {},
  norm: { emit() {} },
  projectileMesh: () => meshStub(), dropWeapon: () => meshStub(),
};
const scene = { remove() {}, add() {} };
const camera = { position: { set() {} }, lookAt() {}, setViewOffset() {}, clearViewOffset() {}, view: null, aspect: 16 / 9 };
const input = { poll() {}, rumble() {}, pressed: () => false, cur: { 1: {}, 2: {} } };

// A recording ctx: audio/hud/events push normalized scalar tuples into `calls`.
// cutIn records [name, def.id, sp.name] — the def's sim-relevant half.
function makeCtx() {
  const calls = [];
  const audio = {
    sfx: (name) => calls.push(['sfx', name]),
    voice: (id, line, side = 0, chance = 1, index) => {
      calls.push(['voice', id, line, side, chance, index]);
      return undefined;
    },
    duck: (level, sec) => calls.push(['duck', level, sec]),
    playMusic() {},
  };
  const hud = {
    update() {}, announce() {}, callout() {}, comboCount() {},
    comboEnd() {}, cutFighter: null, cutIn: (def, name) => calls.push(['cutIn', def.id, name]),
    flash() {}, popup() {}, stamp() {}, victory() {}, victoryOff() {}, show() {}, wipe() {},
  };
  const ctx = {
    scene, camera, fx, audio, hud, input,
    visuals: { views: [null, null], dispose() {} },
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

// A compact caster snapshot — superFlash writes nothing to the fighter, so the
// snap proves it is read-only.
const snap = (f) => ({
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy, vz: f.vz, facing: f.facing,
  state: f.state, sf: f.sf, mf: f.mf, hp: f.hp, maxHp: f.maxHp, wins: f.wins,
  rage: f.rage, rageT: f.rageT, stun: f.stun, focus: f.focus, moveNull: f.move == null,
});

function scenario(id, { p1 = 'natsuko', p2 = 'akuro', seed = 777, fIdx = 0, useRealSuper = false, spName = null, freezePre = null }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  // Resolve the super object: the caster's real roster super, or a synthetic {name}.
  const casterDef = fIdx === 0 ? f1 : f2;
  let sp;
  if (useRealSuper) {
    sp = casterDef.super;
    if (!sp) throw new Error(`${casterDef.id} has no super`);
  } else {
    sp = { name: spName };
  }
  if (freezePre !== null) match.freeze = freezePre;
  const f = match.f[fIdx];
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to superFlash alone
  match.superFlash(f, sp);
  out({
    id, t: 'superflash', p1, p2, seed, fIdx, spName: sp.name, freezePre,
    rngBefore, rngAfter: match.rng.calls,
    freeze: match.freeze,
    caster: snap(f),
    calls,
  });
}

// --- scenarios ---------------------------------------------------------------
// superFlash is straight-line (no branches), so coverage is about the inputs
// that flow into the hooks: both fighter indices + their real roster supers (an
// em-dash name exercises the gate's UTF-8 parser), the freeze overwrite, and a
// synthetic name.
const SEED = 777;
scenario('sf.p1-veil', { seed: SEED, p1: 'natsuko', fIdx: 0, useRealSuper: true });
scenario('sf.p2-nothought', { seed: SEED, p1: 'natsuko', p2: 'rensei', fIdx: 1, useRealSuper: true });
// freezePre=60 (> 48) discriminates the assignment from a max(): JS is
// `this.freeze = 48` (game.js:544), so 60 must come back as exactly 48. A
// max(freeze, 48) port would keep 60; this vector fails it.
scenario('sf.freeze-overwrite', { seed: SEED, p1: 'natsuko', fIdx: 0, useRealSuper: true, freezePre: 60 });
scenario('sf.custom-name', { seed: SEED, p1: 'natsuko', fIdx: 0, spName: 'Test Cut' });