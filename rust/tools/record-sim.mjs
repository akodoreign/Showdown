// record-sim.mjs — headless sim recording harness for the rust-anything parity workflow.
//
// Promoted from the validated probe (rust/research/record-harness.md §5): runs the real
// js/game.js Match with the real sim modules under Node — no browser, no assets, no
// server. Determinism contract: same argv ⇒ byte-identical stdout (JSONL), every run.
//
// CLI:
//   node rust/tools/record-sim.mjs --p1 <id> --p2 <id> --seed <0..4294967295>
//        [--cpu 1,2|1|2|0] [--difficulty 1..5] [--rounds 1..9] [--timer 0..999]
//        [--frames 1..20000] [--arena <id>] [--training | --training rage] [--script <path>]
//
//   --p1/--p2   fighter ids from js/roster.js (unknown ⇒ {kind:'error'} line + exit 2)
//   --cpu       AI-controlled sides; default both (attract-style baseline)
//   --training  bare flag = training mode; `--training rage` = the rage-burn variant
//               (js/game.js:110/:119)
//   --arena     echoed in the header only. Arena is render-side ctx; the headless sim
//               ignores it (js/game.js:720 guard). Kept for CLI-contract parity.
//   --script    scripted human input — lands with U1 (clean error until then).
//
// Output (stdout, JSONL): one {kind:'header'}, one {kind:'frame',f,...} per sim frame,
// one {kind:'final',...}. The frame schema is FROZEN: the Rust U1 port and any diff
// tooling depend on exact field names and order. Errors: a single {kind:'error'} line
// on stdout + exit code 2; unexpected crashes go to stderr + exit 1 (the kit rejects
// those — they mean a stub surface or the sim changed).
import { registerHooks } from 'node:module';

const ROOT = new URL('../../', import.meta.url); // repo root — absolute URLs keep this cwd-independent
const u = (p) => new URL(p, ROOT).href;
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n');

// Error contract: harness-reported problems become one JSON line + exit 2; anything
// else is an unexpected crash (stderr + exit 1) so the kit can reject invalid runs.
// The try/catch at the bottom of the file handles every expected path; the process
// handlers are a backstop for anything asynchronous that slips past it.
function fail(msg) { const e = new Error('HARNESS: ' + msg); e.harnessError = msg; throw e; }
const report = (e) => {
  if (e && e.harnessError) { out({ kind: 'error', error: e.harnessError }); process.exitCode = 2; }
  else { process.stderr.write((e && e.stack ? e.stack : String(e)) + '\n'); process.exitCode = 1; }
};
process.on('uncaughtException', report);
process.on('unhandledRejection', report);
try {

registerHooks({
  resolve(spec, ctx, next) {
    if (spec === 'three') return { url: u('vendor/three.module.js'), shortCircuit: true };
    if (spec.endsWith('live-fighter.js')) return { url: u('rust/tools/stubs/live-fighter.mjs'), shortCircuit: true };
    return next(spec, ctx);
  },
});

// Globals that js/settings.js + js/input.js touch at import/construction time.
Object.defineProperty(globalThis, 'localStorage', { value: { getItem: () => null, setItem() {} }, configurable: true });
globalThis.addEventListener = () => {};

// --- CLI parsing -------------------------------------------------------------
const argv = process.argv.slice(2);
const opt = Object.create(null);
for (let i = 0; i < argv.length; i++) {
  const a = argv[i];
  if (!a.startsWith('--')) fail(`unexpected argument: ${a}`);
  const k = a.slice(2);
  if (k in opt) fail(`duplicate --${k}`);
  const v = argv[i + 1];
  if (v !== undefined && !v.startsWith('--')) { opt[k] = v; i++; } else opt[k] = true;
}
const KNOWN = new Set(['p1', 'p2', 'seed', 'cpu', 'difficulty', 'rounds', 'timer', 'frames', 'arena', 'training', 'script']);
for (const k of Object.keys(opt)) if (!KNOWN.has(k)) fail(`unknown option: --${k}`);
const need = (k) => { const v = opt[k]; if (v === undefined || v === true) fail(`missing value for --${k}`); return v; };
const int = (k, lo, hi, dflt) => {
  if (opt[k] === undefined) return dflt;
  if (opt[k] === true) fail(`--${k} requires a value`);
  const n = Number(opt[k]);
  if (!Number.isInteger(n) || n < lo || n > hi) fail(`--${k} must be an integer in [${lo}, ${hi}]`);
  return n;
};

const seed = Number(need('seed'));
if (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) fail('--seed must be an integer in [0, 4294967295]');
const p1Id = need('p1');
const p2Id = need('p2');
const difficulty = int('difficulty', 1, 5, 4);
const rounds = int('rounds', 1, 9, 2);
const timer = int('timer', 0, 999, 60);
const frames = int('frames', 1, 20000, 1800);

let cpu = { 1: true, 2: true }; // default: both sides AI (attract-style baseline)
if (opt.cpu !== undefined) {
  if (opt.cpu === true) fail('--cpu requires a value');
  cpu = {};
  for (const part of String(opt.cpu).split(',')) {
    if (part !== '0' && part !== '1' && part !== '2') fail('--cpu must be a comma list of 0/1/2');
    if (part !== '0') cpu[Number(part)] = true;
  }
}

let training = false;
if (opt.training !== undefined && opt.training !== false) training = opt.training === true ? true : String(opt.training);
if (opt.script !== undefined) fail('--script (human-input scripting) lands with U1; record0 baselines are CPU-driven');

const arena = opt.arena === undefined || opt.arena === true ? null : String(opt.arena);

// --- Roster + match setup ----------------------------------------------------
const { ROSTER } = await import(u('js/roster.js'));
const f1 = ROSTER.find((r) => r.id === p1Id);
const f2 = ROSTER.find((r) => r.id === p2Id);
if (!f1) fail(`unknown fighter: ${p1Id}`);
if (!f2) fail(`unknown fighter: ${p2Id}`);

const { Match } = await import(u('js/game.js'));
const { settings } = await import(u('js/settings.js'));
settings.shake = true; settings.flash = true; // pin stream-affecting presentation settings (record-harness.md §4)

// --- ctx stubs (record-harness.md §4 — full surface, no-ops) -----------------
const meshStub = () => ({ position: { set() {} }, rotation: { z: 0 }, scale: { x: 1, y: 1, z: 1 }, userData: {} });
const fx = {
  aura() {}, blood() {}, breath() {}, dressProjectile() {}, dust() {}, healNumbers() {},
  impact() {}, notes() {}, pillarMesh() {}, projTrail() {}, quake() {}, rageFlame() {},
  ring() {}, slash() {}, sparks() {}, warn() {},
  norm: { emit() {} },
  projectileMesh: () => meshStub(), dropWeapon: () => meshStub(),
};
const audio = { sfx() {}, voice: () => undefined, duck() {}, playMusic() {} };
const hud = {
  update() {}, announce() {}, callout() {}, comboCount() {}, comboEnd() {}, cutFighter: null,
  cutIn() {}, flash() {}, popup() {}, stamp() {}, victory() {}, victoryOff() {}, show() {}, wipe() {},
};
const scene = { remove() {}, add() {} };
const camera = { position: { set() {} }, lookAt() {}, setViewOffset() {}, clearViewOffset() {}, view: null, aspect: 16 / 9 };
const input = { poll() {}, rumble() {}, pressed: () => false, cur: { 1: {}, 2: {} } };

const events = [];
const m = new Match(
  { p1: f1, p2: f2, cpu, difficulty, rounds, timer, seed, training },
  { scene, camera, fx, audio, hud, input, visuals: { views: [null, null], dispose() {} }, events: (t, d) => events.push({ t, d }), arena: undefined },
);

// --- Frozen frame schema (probe-validated; the Rust U1 port reads exactly this) ---
const snap = (f) => ({
  hp: f.hp, maxHp: f.maxHp, rage: f.rage, rageT: f.rageT,
  x: f.x, y: f.y, z: f.z, vx: f.vx, vy: f.vy, vz: f.vz, facing: f.facing,
  state: f.state, prevState: f.prevState, sf: f.sf, mf: f.mf,
  move: f.move ? f.move.name ?? null : null, moveSpecial: !!f.move?.special, moveSuper: !!f.move?.super,
  stun: f.stun, invuln: f.invuln, buffs: Object.fromEntries(Object.entries(f.buffs).map(([k, b]) => [k, { t: b.t, mag: b.mag }])),
  focus: f.focus, disarmed: f.disarmed, weaponDrop: !!f.weaponDrop, wins: f.wins, combo: f.combo,
  hitCount: f.hitCount, lastHitF: f.lastHitF, flash: f.flash, afterimage: f.afterimage,
  riseTicks: f.riseTicks, riseDown: f.riseDown, airAttackUsed: f.airAttackUsed, countering: f.countering,
  buffer: f.buffer ? f.buffer.btn ?? null : null, frozenEvade: !!f.frozenEvade, hidden: !!f.hidden,
  intent: { x: f.intent?.x ?? 0, up: !!f.intent?.up, down: !!f.intent?.down },
});
const projSnap = (p) => ({ x: p.x, y: p.y, z: p.z, vx: p.vx, vy: p.vy, life: p.life, hitCount: p.hitCount, cd: p.cd, owner: p.owner.side, kind: p.kind, dmg: p.dmg, size: p.size, super: !!p.super, ground: !!p.ground, low: !!p.low, arc: !!p.arc });

out({
  kind: 'header', seed, p1: f1.id, p2: f2.id, cpu: [!!cpu[1], !!cpu[2]], difficulty, rounds, timer,
  training, arena, shake: settings.shake, frames, node: process.version, harness: 'record-sim.mjs@1',
});

let k = 0;
for (; k < frames && !m.over; k++) {
  m.step();
  const frameEvents = events.splice(0);
  out({
    kind: 'frame', f: k, pf: m.pf, phase: m.phase, round: m.round, clock: m.clock,
    hitstop: m.hitstop, freeze: m.freeze, slow: m.slow, shakeT: m.shakeT, shakeMag: m.shakeMag,
    rngCalls: m.rng.calls, over: m.over,
    a: snap(m.f[0]), b: snap(m.f[1]),
    projectiles: m.projectiles.map(projSnap),
    pillars: m.pillars.map((p) => ({ x: p.x, z: p.z, t: p.t, owner: p.owner.side })),
    drops: m.drops.map((d) => ({ x: d.x, z: d.z, t: d.t, f: d.f.side })),
    grasp: m.grasp ? { att: m.grasp.att.side, def: m.grasp.def.side } : null,
    events: frameEvents,
  });
}
out({ kind: 'final', frames: k, over: m.over, winner: m.winner?.def.id ?? null, wins: m.f.map((f) => f.wins), round: m.round, rngCalls: m.rng.calls, hp: m.f.map((f) => f.hp) });
} catch (e) { report(e); }