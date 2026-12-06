// probe_gainrage.mjs — U1-P7 gainRage() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// a fighter's rage/rageT directly, calls gainRage(f, amount) once, and records
// the post-call rage state + the ordered hook call stream (calls cleared after
// construction so the stream belongs to gainRage alone). This gates
// matchsim.rs Match::gain_rage against the JS oracle.
// Regenerate after any change to js/game.js, js/roster.js:
//   node rust/tools/probe_gainrage.mjs > rust/crates/sim/tests/gainrage-vectors.jsonl
//
// gainRage(f, amount) (game.js:441-448):
//   if (f.raging) return;                       // rageT > 0 -> no-op
//   f.rage = Math.min(100, f.rage + amount);
//   if (f.rage < 100) return;                   // below threshold -> no rage
//   f.rageT = 600;
//   this.popup(f, '怒り RAGE', 0xff3020);        // hud.popup(side, text, color)
//   this.audio.sfx('rage');
//   this.audio.voice(f.def.id, 'rage', f.side); // chance=1, index=undefined
//   this.input.rumble(f.side, 0.9, 400);        // haptics — DROPPED (not recorded)
//
// gainRage draws NO rng, so rngBefore === rngAfter in every vector. The Rust
// port drops input.rumble, so the probe's input.rumble stub is a no-op and the
// recorded `calls` stream holds only popup/sfx/voice — exactly what the port
// emits.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'gainrage', p1, p2, seed, fIdx, ragePre, rageTPre, amount,
//    rngBefore, rngAfter, side, fighterId, rage, rageT,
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

// --- ctx stubs: record every sink gainRage can reach (popup/sfx/voice). The
// rest are no-ops so construction traffic never leaks into `calls`.
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: {} });
const fx = {
  aura() {}, blood() {}, breath() {}, dressProjectile() {}, dust() {}, healNumbers() {},
  impact() {}, notes() {}, pillarMesh() {}, projTrail() {}, quake() {}, rageFlame() {},
  ring() {}, slash() {}, sparks() {}, warn() {}, norm: { emit() {} },
  projectileMesh: () => meshStub(), dropWeapon: () => meshStub(),
};
const scene = { remove() {}, add() {} };
const camera = { position: { set() {} }, lookAt() {}, setViewOffset() {}, clearViewOffset() {}, view: null, aspect: 16 / 9 };
// input.rumble is a NO-OP: the Rust port drops it (controller haptics), so it
// must not appear in the recorded call stream.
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
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

function scenario(id, { p1 = 'natsuko', p2 = 'akuro', seed = 888, fIdx = 0, ragePre = 0, rageTPre = 0, amount = 0 }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  // --- plant the pre-call rage state gainRage reads/writes.
  const f = match.f[fIdx];
  f.rage = ragePre;
  f.rageT = rageTPre;
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to gainRage alone
  match.gainRage(f, amount);
  out({
    id, t: 'gainrage', p1, p2, seed, fIdx, ragePre, rageTPre, amount,
    rngBefore, rngAfter: match.rng.calls,
    side: f.side, fighterId: f.def.id,
    rage: f.rage, rageT: f.rageT,
    calls,
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 888;
// Below threshold: rage climbs, no rageT, no calls.
scenario('gr.below', { seed: S, fIdx: 0, ragePre: 0, rageTPre: 0, amount: 50 });
scenario('gr.passive-15', { seed: S, fIdx: 0, ragePre: 0, rageTPre: 0, amount: 15 });
scenario('gr.just-below', { seed: S, fIdx: 0, ragePre: 0, rageTPre: 0, amount: 99.5 });
// Exactly reaches 100: rageT arms to 600, popup+sfx+voice fire.
scenario('gr.exact-100', { seed: S, fIdx: 0, ragePre: 70, rageTPre: 0, amount: 30 });
scenario('gr.from-zero-100', { seed: S, fIdx: 0, ragePre: 0, rageTPre: 0, amount: 100 });
// Overflow: rage clamps to 100 (not 140), rageT arms, calls fire.
scenario('gr.clamp', { seed: S, fIdx: 0, ragePre: 90, rageTPre: 0, amount: 50 });
// Already raging (rageT > 0): early return — rage/rageT untouched, no calls.
scenario('gr.already-raging', { seed: S, fIdx: 0, ragePre: 100, rageTPre: 300, amount: 50 });
// Boundary: rage already 100 but rageT 0 (not raging), amount 0 -> re-arms.
scenario('gr.rearm-at-100', { seed: S, fIdx: 0, ragePre: 100, rageTPre: 0, amount: 0 });
// Side 2 (p2): popup/voice carry side 2 + p2's id.
scenario('gr.side2', { seed: S, fIdx: 1, ragePre: 50, rageTPre: 0, amount: 50 });