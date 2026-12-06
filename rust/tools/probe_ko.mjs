// probe_ko.mjs — U1-P10a ko() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// pre-call fighter/match state, calls ko(att, def, m) and records the post-call
// state + the ordered hook call stream. `calls` is cleared after construction so
// the recorded stream belongs to ko alone. This gates matchsim.rs Match::ko +
// Match::shake against the JS oracle. Regenerate after any change to js/game.js,
// js/roster.js or js/fighter.js:
//   node rust/tools/probe_ko.mjs > rust/crates/sim/tests/ko-vectors.jsonl
//
// What ko exercises (game.js:487-498 + shake :652):
//   - visualGroundKO = grounded && !m?.launch && !m?.super, with `grounded`
//     sampled BEFORE the state overwrite (:489 reads def.grounded, :490 writes
//     state). Airborne / launch / super pin the false branches; the rest true.
//   - Knockback vx = (Math.sign(def.x - att.x) || 1) * 4 / 60 — right/left/
//     same-x pin the `|| 1` coalesce (sign(0)=0 is falsy -> +1).
//   - state knockdown, sf 0, vy 6/60, move null (a planted live move proves
//     the clear), hp untouched (ko never reads/writes hp).
//   - phase 'ko', pf 0, slow 120, hitstop 26, punch 1.4, koWinner/koLoser.
//   - shake(16) gated by settings.shake: fresh (0->16, 0->0.192), partial-max
//     (10->16, 0.05->0.192), pre-max (20->20, 0.5->0.5 — max, no stacking),
//     disabled (no writes). shakeT/shakeMag are in the frozen frame schema
//     (record-sim.mjs:164), so they are sim-observable state.
//   - Presentation in source order: announce 一本！ Ippon! / 一閃 ISSEN (super),
//     sfx 'ko', duck .25/2.4, flash .9, voice (id, 'ko', side, chance 1,
//     index undefined), emit 'ko' {winner, loser, super}.
//   - ko consumes NO rng: rngAfter === rngBefore (stream safety — the shared
//     Match stream must not drift).
//   - finishRoundClothes() + fx.impact are render-only and emit no calls here.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'ko', p1, p2, seed, rounds, m, attIdx, defIdx, setup:{...},
//    rngBefore, rngAfter, phase, pf, slow, hitstop, punch, shakeT, shakeMag,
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
// duck/flash are recorded here (the P6 probe left them no-op) so the KO's
// presentation order is pinned end to end. The voice stub mirrors audio.js:139's
// signature defaults (`side = 0, chance = 1`) — ko's 3-arg call (game.js:496)
// leaves chance/index to the defaults, and the sink must record the EFFECTIVE
// args the real audio system receives (speakIntro passes all five explicitly,
// game.js:48, so its recording is unaffected).
function makeCtx() {
  const calls = [];
  const audio = {
    sfx: (name) => calls.push(['sfx', name]),
    voice: (id, line, side = 0, chance = 1, index) => {
      calls.push(['voice', id, line, side, chance, index]);
      return undefined; // record-sim harness voice stub — speakIntro coalesces to 0
    },
    duck: (level, sec) => calls.push(['duck', level, sec]),
    playMusic() {},
  };
  const hud = {
    update() {}, announce: (t, k) => calls.push(['announce', t, k]), callout() {}, comboCount() {},
    comboEnd() {}, cutFighter: null, cutIn() {}, flash: (a) => calls.push(['flash', a]), popup() {},
    stamp() {}, victory() {}, victoryOff() {}, show() {}, wipe() {},
  };
  const ctx = {
    scene, camera, fx, audio, hud, input,
    visuals: { views: [null, null], dispose() {} },
    events: (t, d) => calls.push(['emit', t, d.round ?? d]),
    arena: undefined,
  };
  return { ctx, calls };
}

// A fighter snapshot — pins every field ko may write (and the attacker's, to
// prove ko is read-only on the attacker). moveNull observes `def.move = null`.
// hitShake is deliberately absent: JS leaves it `undefined` until shakeHit
// writes (hence the `?? 0` there), so JSON.stringify drops the key — Rust's
// 0.0 default is the observationally identical coalesce. visualGroundKO is
// present on the defender's snap only (ko writes it there); the attacker's is
// undefined -> dropped, and the gate asserts the key's absence.
const snap = (f) => ({
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy, vz: f.vz, facing: f.facing,
  state: f.state, sf: f.sf, mf: f.mf, hp: f.hp, maxHp: f.maxHp, wins: f.wins,
  rage: f.rage, rageT: f.rageT, stun: f.stun, focus: f.focus,
  visualGroundKO: f.visualGroundKO, moveNull: f.move == null,
});

// Plant pre-call state. Only the keys present are written (the gate mirrors
// this descriptor exactly — same names, same optionality).
function applySetup(match, attIdx, defIdx, setup) {
  const att = match.f[attIdx];
  const def = match.f[defIdx];
  if (setup.attX !== undefined) att.x = setup.attX;
  if (setup.defX !== undefined) def.x = setup.defX;
  if (setup.defY !== undefined) def.y = setup.defY;
  if (setup.defVy !== undefined) def.vy = setup.defVy;
  if (setup.defState !== undefined) def.state = setup.defState;
  if (setup.defSf !== undefined) def.sf = setup.defSf;
  if (setup.defHp !== undefined) def.hp = setup.defHp;
  if (setup.defMove) {
    def.move = {
      name: 'planted',
      startup: setup.defMove.startup ?? 3,
      active: setup.defMove.active ?? 2,
      dmg: setup.defMove.dmg ?? 10,
    };
  }
  if (setup.shakeT !== undefined) match.shakeT = setup.shakeT;
  if (setup.shakeMag !== undefined) match.shakeMag = setup.shakeMag;
}

function scenario(id, { p1 = 'natsuko', p2 = 'akuro', seed = 777, rounds = 2, m = null, attIdx = 0, defIdx = 1, setup = {} }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds, timer: 60, seed, training: false }, ctx);
  applySetup(match, attIdx, defIdx, setup);
  const rngBefore = match.rng.calls;
  // settings.shake is read live inside shake() (game.js:652) — pin it per call.
  settings.shake = setup.shakeEnabled !== undefined ? setup.shakeEnabled : true;
  calls.length = 0; // the recorded stream belongs to ko alone
  match.ko(match.f[attIdx], match.f[defIdx], m === null ? undefined : m);
  settings.shake = true; // restore for the next scenario
  out({
    id, t: 'ko', p1, p2, seed, rounds, m: m === null ? null : m, attIdx, defIdx, setup,
    rngBefore, rngAfter: match.rng.calls,
    phase: match.phase, pf: match.pf, slow: match.slow, hitstop: match.hitstop,
    punch: match.punch, shakeT: match.shakeT, shakeMag: match.shakeMag,
    koWinner: match.koWinner == null ? null : match.f.indexOf(match.koWinner),
    koLoser: match.koLoser == null ? null : match.f.indexOf(match.koLoser),
    a: snap(match.f[0]), b: snap(match.f[1]),
    calls,
  });
}

// --- scenarios ---------------------------------------------------------------
// Coverage is driven by observable effects (the kit's rule): every branch of
// visualGroundKO, both knockback signs + the sign(0) coalesce, the move-null
// clear on a planted live move, all three shake max/disabled paths, both
// announce variants, and the side-2 attacker (voice side + emit ids swap).
const SEED = 777;
scenario('ko.basic', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2 } });
scenario('ko.left', { seed: SEED, m: null, setup: { attX: 2.2, defX: -2.2 } });
scenario('ko.same-x', { seed: SEED, m: null, setup: { attX: 0, defX: 0 } }); // sign(0)||1 -> +1
scenario('ko.airborne', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, defY: 2.0, defVy: 0.5 } });
scenario('ko.launch', { seed: SEED, m: { launch: true }, setup: { attX: -2.2, defX: 2.2 } });
scenario('ko.super', { seed: SEED, m: { super: true }, setup: { attX: -2.2, defX: 2.2 } });
scenario('ko.launch-super', { seed: SEED, m: { launch: true, super: true }, setup: { attX: -2.2, defX: 2.2 } });
scenario('ko.name-only', { seed: SEED, m: { name: 'spearthrow' }, setup: { attX: -2.2, defX: 2.2 } }); // tryGrab's synthetic shape
scenario('ko.live-move', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, defMove: { startup: 3, active: 2 }, defState: 'attack', defSf: 5 } });
scenario('ko.shake-pre', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, shakeT: 20, shakeMag: 0.5 } }); // max keeps 20/0.5
scenario('ko.shake-partial', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, shakeT: 10, shakeMag: 0.05 } }); // 16/0.192 wins
scenario('ko.shake-disabled', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, shakeEnabled: false } });
scenario('ko.swap', { seed: SEED, attIdx: 1, defIdx: 0, m: null, setup: { attX: 2.2, defX: -2.2 } }); // side-2 attacker
scenario('ko.damaged', { seed: SEED, m: null, setup: { attX: -2.2, defX: 2.2, defHp: 0 } }); // hp untouched