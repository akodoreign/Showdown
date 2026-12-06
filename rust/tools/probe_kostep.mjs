// probe_kostep.mjs — U1-P10d koStep() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// the pre-call KO state directly (koWinner/wins/hp/round/quote/pf), calls
// koStep() once, and records the post-call state + the ordered hook call
// stream (calls cleared after construction so the stream belongs to koStep
// alone). This gates matchsim.rs Match::ko_step against the JS oracle.
// Regenerate after any change to js/game.js, js/roster.js:
//   node rust/tools/probe_kostep.mjs > rust/crates/sim/tests/kostep-vectors.jsonl
//
// koStep is frame-gated (game.js:512-540): it reads this.pf and runs the
// branch for that frame. Each scenario plants a pf + the state that branch
// reads, so every branch is exercised in isolation:
//   - pf 110 (+koWinner): winner poses (state win, sf 0); popup '完勝 Perfect'
//     when hp >= maxHp. roundWin emoteCue is a render cue (not recorded).
//   - pf 140 (+koWinner, wins+1 >= rounds): match won — ONE rng draw for the
//     quote index, quote set, victory + voice hooks. The not-matchwin variant
//     (wins+1 < rounds) does nothing.
//   - pf 188 (!quote, nobody about to win, not a final draw): hud.wipe. The
//     about-to-win variant blocks it.
//   - pf (quote ? 320 : 220): winner.wins++ (when koWinner), then match-end
//     (over/winner + matchEnd emit) or round++/startRound.
//
// JS stores koWinner/koLoser/winner as FIGHTER OBJECTS; the scenarios plant by
// index and the vector records the index back (the Rust port stores indices).
//
// Vector shape (one JSON line per scenario):
//   {id, t:'kostep', p1, p2, seed, pf, setup:{koWinner,wins,hp,round,quote},
//    rngBefore, rngAfter, round, phase, pfAfter, over, winner, quote,
//    koWinner, koLoser, a:{snap}, b:{snap}, calls:[[name, ...args], ...]}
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

// --- ctx stubs: record every sink koStep (or the startRound it may call) can
// reach, as normalized scalar tuples in `calls`.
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
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

// A compact snapshot of the fields koStep touches or reads: state/sf/wins are
// written (pose, wins++); hp/maxHp feed the perfect check and matchEnd's
// p1Hp/p2Hp.
const snapF = (f) => ({ state: f.state, sf: f.sf, wins: f.wins, hp: f.hp, maxHp: f.maxHp });

function scenario(id, { p1 = 'natsuko', p2 = 'akuro', seed = 888, pf, koWinnerIdx = null, wins = [0, 0], hp = null, round = 1, quote = null }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  // --- plant the pre-call state koStep's branch reads.
  match.pf = pf;
  match.koWinner = koWinnerIdx == null ? null : match.f[koWinnerIdx];
  match.f[0].wins = wins[0];
  match.f[1].wins = wins[1];
  if (hp) { match.f[0].hp = hp[0]; match.f[1].hp = hp[1]; }
  match.round = round;
  match.quote = quote; // null (falsy) or a string (truthy -> target 320)
  const idxOf = (f) => (f == null ? null : f === match.f[0] ? 0 : 1);
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to koStep alone
  match.koStep();
  out({
    id, t: 'kostep', p1, p2, seed, pf,
    setup: { koWinner: koWinnerIdx, wins, hp, round, quote },
    rngBefore, rngAfter: match.rng.calls,
    round: match.round, phase: match.phase, pfAfter: match.pf,
    over: match.over,
    winner: idxOf(match.winner),
    quote: match.quote == null ? null : match.quote,
    koWinner: idxOf(match.koWinner), koLoser: idxOf(match.koLoser),
    a: snapF(match.f[0]), b: snapF(match.f[1]),
    calls,
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 888;
// pf 110: winner poses. Not perfect (hp < maxHp) -> no popup; perfect -> popup.
scenario('ks.pf110-pose', { seed: S, pf: 110, koWinnerIdx: 0, wins: [0, 0], hp: [800, 600] });
scenario('ks.pf110-perfect', { seed: S, pf: 110, koWinnerIdx: 0, wins: [0, 0], hp: [1000, 600] });
// pf 140: not match point (wins+1 < rounds) -> nothing; match point -> quote + victory + voice.
scenario('ks.pf140-notmatchwin', { seed: S, pf: 140, koWinnerIdx: 0, wins: [0, 0], hp: [800, 600] });
scenario('ks.pf140-matchwin', { seed: S, pf: 140, koWinnerIdx: 0, wins: [1, 0], hp: [800, 600] });
// pf 188: wipe fires (nobody about to win, not a final draw); about-to-win blocks it.
scenario('ks.pf188-wipe', { seed: S, pf: 188, koWinnerIdx: 0, wins: [0, 0], hp: [800, 600] });
scenario('ks.pf188-nowipe-abouttowin', { seed: S, pf: 188, koWinnerIdx: 0, wins: [1, 0], hp: [800, 600] });
// pf 220 (quote null -> target 220): not match point -> round++/startRound.
scenario('ks.pf220-nextround', { seed: S, pf: 220, koWinnerIdx: 0, wins: [0, 0], hp: [800, 600], round: 1 });
// pf 320 (quote set -> target 320): match point -> match end, winner = side 1.
scenario('ks.pf320-matchend', { seed: S, pf: 320, koWinnerIdx: 0, wins: [1, 0], hp: [800, 600], round: 1, quote: 'Test Quote' });
// pf 220 draw: no koWinner, round at the final-draw threshold, wins tied -> match end, winner null.
scenario('ks.pf220-matchend-draw', { seed: S, pf: 220, koWinnerIdx: null, wins: [1, 1], hp: [700, 500], round: 3 });