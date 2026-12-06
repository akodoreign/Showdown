// probe_clash.mjs — U1-P7 clash() parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match, plants
// both fighters' facing + a minimal move, calls clash() once, and records the
// post-call fighter/match state + the ordered hook call stream (calls cleared
// after construction so the stream belongs to clash alone). This gates
// matchsim.rs Match::clash against the JS oracle.
// Regenerate after any change to js/game.js, js/roster.js, js/audio.js:
//   node rust/tools/probe_clash.mjs > rust/crates/sim/tests/clash-vectors.jsonl
//
// clash() (game.js:324-334):
//   const clashSound = [a,b].some(f => attackMaterial(f, f.move) === 'wood')
//     ? 'woodGuard' : 'clang';
//   this.audio.sfx(clashSound); this.hitstop = 18; this.shake(8);
//   this.punch = 0.6; this.hud.flash(0.3);
//   this.hud.announce('鍔迫り合い Clash!', 'small');
//   for (const f of this.f) { f.toNeutral(); f.state='blockstun'; f.stun=16;
//     f.vx = -f.facing * 5 / 60; }
//   this.emit('clash', {});
//
// attackMaterial's move branch (audio.js:29-34) returns 'wood' only for a
// bo/yumi weapon carrying a non-kick / non-throw / non-breath move. Roster wood
// weapons: gendo (bo), haruki (bo). The clashSound branch is therefore
// exercised by pairing wood-weapon fighters against non-wood ones.
//
// clash draws NO rng (shake() only writes shakeT/shakeMag), so rngBefore ===
// rngAfter in every vector. fx.sparks/ring/impact (:327-328) are render-only
// and dropped. The Rust port pairs each fighter's move with Move::blank
// ("clashTest") — name/guard/breath stay at the blank defaults (no 'kick' in
// the name, guard "mid", breath None); only `kick` is planted per scenario.
//
// Vector shape (one JSON line per scenario):
//   {id, t:'clash', p1, p2, seed, facing:[a,b], kickA, kickB,
//    rngBefore, rngAfter,
//    post:{f0:{state,sf,stun,vx,move,countering}, f1:{...},
//          hitstop, shakeT, shakeMag, punch},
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
settings.shake = true; // clash() calls this.shake(8)
settings.flash = true;

// --- ctx stubs: record every sink clash can reach (sfx/flash/announce/emit).
// The rest are no-ops so construction traffic never leaks into `calls`.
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

function snapPost(f) {
  return { state: f.state, sf: f.sf, stun: f.stun, vx: f.vx, move: f.move, countering: f.countering };
}

function scenario(id, { p1, p2, seed = 888, facing = [1, -1], kickA = false, kickB = false }) {
  const { ctx, calls } = makeCtx();
  const f1 = ROSTER.find((r) => r.id === p1);
  const f2 = ROSTER.find((r) => r.id === p2);
  if (!f1 || !f2) throw new Error(`unknown fighter: ${p1}/${p2}`);
  const match = new Match({ p1: f1, p2: f2, cpu: {}, difficulty: 2, rounds: 2, timer: 60, seed, training: false }, ctx);
  // --- plant the pre-clash state clash reads: facing (drives the pushback vx)
  // and a minimal move (attackMaterial reads breath/name/kick/guard only).
  const fA = match.f[0], fB = match.f[1];
  fA.facing = facing[0];
  fB.facing = facing[1];
  fA.move = { name: 'clashTest', kick: kickA, guard: 'mid', breath: null };
  fB.move = { name: 'clashTest', kick: kickB, guard: 'mid', breath: null };
  const rngBefore = match.rng.calls;
  calls.length = 0; // the recorded stream belongs to clash alone
  match.clash();
  out({
    id, t: 'clash', p1, p2, seed, facing, kickA, kickB,
    rngBefore, rngAfter: match.rng.calls,
    post: {
      f0: snapPost(fA), f1: snapPost(fB),
      hitstop: match.hitstop, shakeT: match.shakeT, shakeMag: match.shakeMag, punch: match.punch,
    },
    calls,
  });
}

// --- scenarios ----------------------------------------------------------------
const S = 888;
// clang: natsuko (yari->spear) vs rensei (katana->edge). Neither wood.
scenario('clash.clang', { seed: S, p1: 'natsuko', p2: 'rensei' });
// woodGuard (p1 wood): gendo (bo->wood) vs rensei (katana->edge).
scenario('clash.woodguard-p1', { seed: S, p1: 'gendo', p2: 'rensei' });
// woodGuard (p2 wood): natsuko (yari->spear) vs haruki (bo->wood).
scenario('clash.woodguard-p2', { seed: S, p1: 'natsuko', p2: 'haruki' });
// woodGuard (both wood): gendo (bo) vs haruki (bo).
scenario('clash.woodguard-both', { seed: S, p1: 'gendo', p2: 'haruki' });
// Discriminator: gendo carries a bo, but a KICK move -> material 'body' (not
// wood), so the clash is 'clang', not 'woodGuard'. Catches a port that ignores
// m.kick in attackMaterial.
scenario('clash.wood-weapon-kick', { seed: S, p1: 'gendo', p2: 'rensei', kickA: true });
// Facing flip: same clang pair, mirrored facing -> pushback vx signs swap.
scenario('clash.facing-flip', { seed: S, p1: 'natsuko', p2: 'rensei', facing: [-1, 1] });