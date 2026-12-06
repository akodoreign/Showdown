// probe_projectile.mjs — U1-P9b projectile-spawn parity vectors.
//
// Imports the REAL js/game.js Match + js/roster.js, constructs a match,
// seeds both fighters (x/y/z/facing + hidden), runs an op list (spawn /
// start-round) and records the post state: Match.projectiles via the
// record-sim.mjs:151 projSnap schema (16 fields, exact order), both
// fighters' hidden flags, and the ordered hook call stream. This gates
// matchsim.rs Match::spawn_projectile + Projectile + the startRound
// projectiles clear against the JS oracle. Regenerate after any change to
// js/game.js or js/roster.js:
//   node rust/tools/probe_projectile.mjs > rust/crates/sim/tests/projectile-vectors.jsonl
//
// spawnProjectile(owner, P, s, isSuper, returnWeapon) (game.js:550-568):
//   count = P.count ?? 1 (shuriken only: 3); per i: speed = pick(P.speed, s)
//   / 60 (pick is PURE — game.js:18 — zero rng); y = P.ground ? 0.35 :
//   (owner.y + 1.2*owner.scale) + (count>1 ? (i-(count-1)/2)*P.spread : 0);
//   x = owner.x + owner.facing*0.6; z = owner.z; vx = owner.facing*speed;
//   vy = P.arc ? 5.5/60 : 0; life = (P.life ?? 1.5)*60; hitCount/cd = 0;
//   hits = P.hits ?? 1; the synthesized move (game.js:559) carries
//   dmg/hits/guard(P.low?'low':'mid')/hs 20/bs 14/push 1/stop(isSuper?12:8)/
//   knock(isSuper||P.dmg>=90)/special/super — NO effect (hit reads
//   `m.effect || proj?.effect`, game.js:411, so the PROJECTILE carries it)
//   and NO def beyond {color} (render-only readers).
//   After the loop: if (returnWeapon) owner.hidden = false (:566 — hidden is
//   recorded; nothing in the sim sets it true, so the probe SEEDS it to make
//   the write observable); sfx(releaseSound(P.kind)) (:567 — OUTSIDE the
//   loop: one call per spawn, pinned by spawn.shuriken.count3).
//   mesh/dressProjectile/scale.x flip (:561-563) are render-only.
// startRound (:55) clears projectiles (and drops/grasp) — and the fighter
// reset never touches hidden — spawn.start-round-clears.
// NO spawn call draws rng (rng 1->1 on every spawn vector).
//
// Vector shape (one JSON line per scenario):
//   {id, t:'proj', p1, p2, seed, ownerSide,
//    setup:{f0:{x,y,z,facing,hidden}, f1:{...}},
//    ops:[{op:'spawn', who, special, s, isSuper, returnWeapon} | {op:'start-round'}, ...],
//    rngBefore, rngAfter,
//    post:{projectiles:[projSnap...], hidden:[h0,h1], calls:[[name,...],...]}}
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

const { ROSTER, BY_ID } = await import(u('js/roster.js'));
const { Match } = await import(u('js/game.js'));
const { settings } = await import(u('js/settings.js'));
settings.shake = true;
settings.flash = true;

// --- ctx stubs: same surface as probe_grasp.mjs. spawnProjectile reaches
// fx.projectileMesh/dressProjectile + audio.sfx only — the recorder exists
// to PROVE the stream (exactly one sfx per spawn call).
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

// Seed template: every field explicit so the vectors are self-describing.
const SEED = { x: 0, y: 0, z: 0, facing: 1, hidden: false };
const seedOf = (o) => ({ ...SEED, ...o });

// projSnap — record-sim.mjs:151, field order exact (owner is the SIDE).
const projSnap = (p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc });

// Find a projectile special by id (specials[] first, then the super).
const findSpecial = (fighterId, spId) => {
  const f = BY_ID[fighterId];
  const sp = (f.specials || []).find((s) => s.id === spId) || (f.super && f.super.id === spId ? f.super : null);
  if (!sp || !sp.proj) throw new Error(`no projectile special ${spId} on ${fighterId}`);
  return sp;
};

function scenario(id, ownerSide, ownerF, otherF, setup, opsIn) {
  const p1 = ownerSide === 0 ? ownerF : otherF;
  const p2 = ownerSide === 0 ? otherF : ownerF;
  const { ctx, calls } = makeCtx();
  const m = new Match({ p1: BY_ID[p1], p2: BY_ID[p2], seed: 4242, cpu: [false, false], rounds: 2, timer: 60 }, ctx);
  const seedF = (f, s) => {
    const o = seedOf(s);
    f.x = o.x; f.y = o.y; f.z = o.z; f.facing = o.facing; f.hidden = o.hidden;
  };
  seedF(m.f[0], setup.f0);
  seedF(m.f[1], setup.f1);
  // The constructor's traffic (intro voice/stamp/sfx/emit) is not part of
  // the ops' stream; rngBefore IS (speakIntro's one draw).
  calls.length = 0;
  const rngBefore = m.rng.calls;
  // Normalize the ops so the vectors carry the EXACT effective arguments.
  const ops = opsIn.map((op) => (op.op === 'spawn'
    ? { op: 'spawn', who: op.who ?? ownerSide, special: op.special, s: op.s, isSuper: !!op.isSuper, returnWeapon: op.returnWeapon !== false }
    : { op: 'start-round' }));
  for (const op of ops) {
    if (op.op === 'spawn') {
      const owner = m.f[op.who];
      const sp = findSpecial(owner.def.id, op.special);
      m.spawnProjectile(owner, sp.proj, op.s, op.isSuper, op.returnWeapon);
    } else {
      m.startRound();
    }
  }
  const rngAfter = m.rng.calls;
  out({
    id, t: 'proj', p1, p2, seed: 4242, ownerSide,
    setup: { f0: seedOf(setup.f0), f1: seedOf(setup.f1) },
    ops, rngBefore, rngAfter,
    post: {
      projectiles: m.projectiles.map(projSnap),
      hidden: [!!m.f[0].hidden, !!m.f[1].hidden],
      calls,
    },
  });
}

const S = { x: 0, y: 0, z: 0, facing: 1, hidden: false };

// 1. spear, strength 1, returnWeapon (default true) — the canonical spawn;
//    seeded hidden=true proves the :566 write, seeded y=0.5 proves the
//    owner.y term (natsuko scale = 1.9050/1.78).
scenario('spawn.spear.normal', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.5, z: 0.1, facing: 1, hidden: true }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 1 }]);

// 2/3. strength tiers 0 and 2 — pick(P.speed, s) discriminates the index
//   (11/60 vs 17/60 on the same seed state).
scenario('spawn.spear.strength0', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.0, z: 0.0, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 0 }]);
scenario('spawn.spear.strength2', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.0, z: 0.0, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 2 }]);

// 4. facing left — x = owner.x - 0.6, vx = -(speed/60).
scenario('spawn.spear.facing-left', 0, 'natsuko', 'rensei',
  { f0: { x: 1.0, y: 0.0, z: 0.0, facing: -1 }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 1 }]);

// 5. ground+low (haruki bowater) — y is 0.35 REGARDLESS of the seeded
//    owner.y 1.7 (discriminates the ground branch); life 120.
scenario('spawn.wave.ground-low', 0, 'haruki', 'rensei',
  { f0: { x: -0.5, y: 1.7, z: -0.2, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'bowater', s: 1 }]);

// 6. arc (tamotsu bartercoin) — vy = 5.5/60, strength 2 (12/60).
scenario('spawn.coin.arc', 0, 'tamotsu', 'rensei',
  { f0: { x: 0.3, y: 0.4, z: 0.25, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'bartercoin', s: 2 }]);

// 7. count 3 + spread (mitsue shuriken) — three projectiles with y offsets
//    (i-1)*0.32, and sfx fires ONCE (outside the loop).
scenario('spawn.shuriken.count3', 0, 'mitsue', 'rensei',
  { f0: { x: -0.8, y: 0.6, z: 0.05, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'shuriken', s: 1 }]);

// 8. super (katsuo tide) — isSuper true; scalar speed 9 normalizes to
//    [9,9,9]; ground; super recorded true; life 132; size 1.3; dmg 340.
scenario('spawn.tide.super-ground', 0, 'katsuo', 'rensei',
  { f0: { x: -1.2, y: 0.2, z: 0.3, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'tide', isSuper: true, s: 1 }]);

// 9. returnWeapon false — the seeded hidden=true STAYS true (pairs with 1).
scenario('spawn.return-weapon.false', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.5, z: 0.1, facing: 1, hidden: true }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 1, returnWeapon: false }]);

// 10. two spawn calls — list order preserved (s=1 then s=2, different vx),
//     sfx twice, rng still 1->1.
scenario('spawn.two-calls', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.0, z: 0.0, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 1 }, { op: 'spawn', special: 'spearthrow', s: 2 }]);

// 11. effect carrier (mitsue metsubishi, blind) — effect itself is not in
//     projSnap; this pins the record-visible fields on an effect path.
scenario('spawn.powder.effect', 0, 'mitsue', 'rensei',
  { f0: { x: 0.0, y: 0.55, z: -0.15, facing: 1 }, f1: S },
  [{ op: 'spawn', special: 'metsubishi', s: 0 }]);

// 12. startRound clears the list (:55) — and the fighter reset never
//     touches hidden, so with returnWeapon FALSE the seeded hidden=true
//     SURVIVES the round start (both facts pinned in one vector).
scenario('spawn.start-round-clears', 0, 'natsuko', 'rensei',
  { f0: { x: -1.0, y: 0.0, z: 0.0, facing: 1, hidden: true }, f1: S },
  [{ op: 'spawn', special: 'spearthrow', s: 1, returnWeapon: false }, { op: 'start-round' }]);
