// probe_match.mjs — U1-P6 Match-skeleton parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js and constructs matches with
// the same ctx stub surface record-sim.mjs uses (record-harness.md §4), then
// records the post-construction state and the ordered MatchHooks call stream.
// This gates matchsim.rs (Match::new / start_round / speak_intro) against the
// JS oracle. Regenerate after any change to js/game.js, js/roster.js or
// js/fighter.js:  node rust/tools/probe_match.mjs > rust/crates/sim/tests/match-vectors.jsonl
//
// What a construction exercises (game.js:23-73):
//   - Match.rng = new Rng(seed); one speakIntro draw for f[0] when round===1
//     => rngCalls === 1 after construction (the second speakIntro is the step
//     intro phase, gated separately with the step port).
//   - startRound: reset both fighters, phase='intro', pf=0, clock=timer,
//     victoryOff, stamp (numeral '壱' / 'Round 1'), sfx 'taiko', speakIntro,
//     emit 'roundStart'.
//   - replyFrame/fightFrame from the voice length: seconds ?? 0. The harness
//     audio.voice is configurable per scenario so the math is exercised for
//     undefined (->0), and fixed lengths.
//   - speakIntro index = floor(rng.next() * (yasurugi ? 1 : 2)) — recorded as
//     the voice call's 5th arg so the gate pins the Yasurugi single-line case.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'match', seed, p1, p2, rounds, voiceSecs, rngCalls, phase, pf, clock,
//    replyFrame, fightFrame, firstBlood, combo, round, over, camX, camZ, camDepth,
//    a:{snap}, b:{snap}, calls:[[name, ...args], ...]}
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

// --- ctx stubs (record-sim.mjs §4 — full surface, no-ops) --------------------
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
function makeCtx(voiceSecs) {
  const calls = [];
  const audio = {
    sfx: (name) => calls.push(['sfx', name]),
    voice: (id, line, side, chance, index) => {
      calls.push(['voice', id, line, side, chance, index]);
      return voiceSecs; // undefined => speakIntro coalesces to 0
    },
    duck() {}, playMusic() {},
  };
  const hud = {
    update() {}, announce: (t, k) => calls.push(['announce', t, k]), callout() {}, comboCount() {},
    comboEnd: (i) => calls.push(['comboEnd', i]), cutFighter: null, cutIn() {}, flash() {}, popup() {},
    stamp: (big, small) => calls.push(['stamp', big, small]),
    victory: () => calls.push(['victory']), victoryOff: () => calls.push(['victoryOff']),
    show() {}, wipe() {},
  };
  const ctx = {
    scene, camera, fx, audio, hud, input,
    visuals: { views: [null, null], dispose() {} },
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

// A compact fighter snapshot — pins reset()/constructor placement.
const snap = (f) => ({
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy, vz: f.vz, facing: f.facing,
  state: f.state, sf: f.sf, mf: f.mf, hp: f.hp, maxHp: f.maxHp, wins: f.wins,
  rage: f.rage, rageT: f.rageT, stun: f.stun, focus: f.focus,
});

function scenario(id, p1, p2, seed, rounds, voiceSecs) {
  const { ctx, calls } = makeCtx(voiceSecs);
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const m = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds, timer: 60, seed, training: false }, ctx);
  out({
    id, t: 'match', seed, p1, p2, rounds, voiceSecs: voiceSecs === undefined ? null : voiceSecs,
    rngCalls: m.rng.calls, phase: m.phase, pf: m.pf, clock: m.clock,
    replyFrame: m.replyFrame, fightFrame: m.fightFrame, firstBlood: m.firstBlood,
    combo: m.combo, round: m.round, over: m.over,
    camX: m.camX, camZ: m.camZ, camDepth: m.camDepth,
    a: snap(m.f[0]), b: snap(m.f[1]), calls,
  });
}

// --- scenarios ---------------------------------------------------------------
// Pairs cover the Yasurugi single-intro-line case (mult 1) vs the normal case
// (mult 2); voiceSecs exercises the replyFrame/fightFrame math; seeds confirm
// the stream is seed-dependent.
const SEED = 12345;
scenario('mcr.nat-aku.u', 'natsuko', 'akuro', SEED, 2, undefined);
scenario('mcr.nat-aku.15', 'natsuko', 'akuro', SEED, 2, 1.5);
scenario('mcr.nat-aku.3', 'natsuko', 'akuro', SEED, 2, 3.0);
scenario('mcr.yas-ren.u', 'yasurugi', 'rensei', SEED, 2, undefined);
scenario('mcr.yas-ren.2', 'yasurugi', 'rensei', SEED, 2, 2.0);
scenario('mcr.say-kat.u', 'sayo', 'katsuo', SEED, 2, undefined);
scenario('mcr.ren-yas.u', 'rensei', 'yasurugi', SEED, 2, undefined); // yasurugi on side 2
scenario('mcr.nat-aku.s2', 'natsuko', 'akuro', 54321, 2, undefined); // different seed
scenario('mcr.sachiko-gen.u', 'sachiko', 'gendo', SEED, 2, undefined);