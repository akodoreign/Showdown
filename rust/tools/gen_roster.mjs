// gen_roster.mjs — U1-P1 data generator. Emits rust/crates/sim/src/data.rs from
// the JS source modules so there is ZERO hand transcription of game numbers.
//
//   node rust/tools/gen_roster.mjs        (run from the repo root)
//
// Parity rule (ADR-007 / rust-anything-cli-parity): floats are emitted from
// JS Number.prototype.toString() — the shortest string that round-trips to the
// same f64 — and Rust's str::parse::<f64>() is correctly rounded, so every
// generated literal parses back to the identical f64 the JS sim holds. Re-run
// this generator after ANY change to js/roster.js, js/fighter.js, js/evasion.js
// or js/body-scale.js so the oracle stays current (skill: generator-beside-gate).
//
// Imports the real modules under Node. fighter.js -> audio.js is pure (no
// top-level browser calls); we still stub localStorage/addEventListener as
// cheap insurance, mirroring record-sim.mjs.
import { writeFileSync } from 'node:fs';

const localStorageStub = { getItem: () => null, setItem() {} };
Object.defineProperty(globalThis, 'localStorage', { value: localStorageStub, configurable: true });
globalThis.addEventListener = () => {};

const { WEAPONS, ROSTER } = await import('../../js/roster.js');
const { NORMALS, GRAV, STAGE_HALF, STAGE_DEPTH, MELEE_DEPTH } = await import('../../js/fighter.js');
const { EVADE } = await import('../../js/evasion.js');
const { standingHeight } = await import('../../js/body-scale.js');

// game.js constants. GRASP_* are exported but game.js pulls in THREE, so they
// (and the module-private TAUNT_TICKS) are mirrored here — verify against
// js/game.js:15,19,20 if this ever drifts.
const TAUNT_TICKS = 60;
const GRASP_HOLD_TICKS = 45;
const GRASP_BREAK_TICKS = 10;

// --- formatters --------------------------------------------------------------
const fail = (m) => { throw new Error('gen_roster: ' + m); };

function fmtF64(n) {
  if (typeof n !== 'number' || !Number.isFinite(n)) fail(`not a finite number: ${n}`);
  if (Object.is(n, -0)) return '0.0f64';
  let s = n.toString();               // shortest round-trip
  if (!/[.eE]/.test(s)) s += '.0';    // integer -> valid f64 literal
  return s + 'f64';
}
function fmtStr(s) {
  if (typeof s !== 'string') fail(`not a string: ${s}`);
  return '"' + s.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"';
}
function fmtU32(n) {
  if (!Number.isInteger(n) || n < 0 || n > 0xffffffff) fail(`not a u32: ${n}`);
  return n + 'u32';
}
function fmtBool(b) { return b ? 'true' : 'false'; }
// dist/speed: scalar -> [v,v,v]; 3-array -> as-is. pick(v,s)=v[min(s,len-1)]
// yields v for the [v,v,v] form, matching the JS scalar branch exactly.
function fmtVec3(v, what) {
  let arr;
  if (Array.isArray(v)) {
    if (v.length !== 3) fail(`${what} array must be length 3, got ${v.length}: ${JSON.stringify(v)}`);
    arr = v;
  } else if (typeof v === 'number') {
    arr = [v, v, v];
  } else fail(`${what} is neither number nor array: ${JSON.stringify(v)}`);
  return '[' + arr.map(fmtF64).join(', ') + ']';
}
function fmtVec2(a, what) {
  if (!Array.isArray(a) || a.length !== 2) fail(`${what} must be a 2-array: ${JSON.stringify(a)}`);
  return '[' + a.map(fmtF64).join(', ') + ']';
}
function fmtStr2(a, what) {
  if (!Array.isArray(a) || a.length !== 2) fail(`${what} must be a 2-array: ${JSON.stringify(a)}`);
  return '[' + a.map(fmtStr).join(', ') + ']';
}
const optF64 = (v) => (v !== undefined ? `Some(${fmtF64(v)})` : 'None');
const optStr = (v) => (v !== undefined ? `Some(${fmtStr(v)})` : 'None');
const optBool = (v) => (v !== undefined ? `Some(${fmtBool(v)})` : 'None');
const optU32 = (v) => (v !== undefined ? `Some(${fmtU32(v)})` : 'None');

// --- literal emitters --------------------------------------------------------
function effectRust(e) {
  return `Effect { poison: ${optF64(e.poison)}, blind: ${optF64(e.blind)}, stun: ${optF64(e.stun)}, text: ${optStr(e.text)}, pull: ${optBool(e.pull)} }`;
}
function debuffRust(d) {
  return `Debuff { atkdown: ${optF64(d.atkdown)} }`;
}
function buffRust(b) {
  return `Buff { kind: ${fmtStr(b.kind)}, dur: ${fmtF64(b.dur)}, mag: ${optF64(b.mag)}, stacks: ${optF64(b.stacks)} }`;
}
function projRust(p) {
  const f = [
    `kind: ${fmtStr(p.kind)}`,
    `speed: ${fmtVec3(p.speed, 'proj.speed')}`,
    `dmg: ${fmtF64(p.dmg)}`,
    `hits: ${optF64(p.hits)}`,
    `life: ${fmtF64(p.life)}`,
    `size: ${fmtF64(p.size)}`,
    `color: ${fmtU32(p.color)}`,
    `ground: ${fmtBool(!!p.ground)}`,
    `low: ${fmtBool(!!p.low)}`,
    `arc: ${fmtBool(!!p.arc)}`,
    `count: ${optF64(p.count)}`,
    `spread: ${optF64(p.spread)}`,
    `effect: ${p.effect !== undefined ? `Some(${effectRust(p.effect)})` : 'None'}`,
  ];
  return `Proj { ${f.join(', ')} }`;
}
// Special: required fields always; optional fields only when present; then
// struct-update with EMPTY_SPECIAL for the rest (compact + const-friendly).
function specialRust(sp) {
  if (typeof sp !== 'object' || sp === null) fail('special is not an object');
  const f = [];
  f.push(`id: ${fmtStr(sp.id)}`);
  f.push(`name: ${fmtStr(sp.name)}`);
  f.push(`input: ${optStr(sp.input)}`);
  f.push(`btn: ${optStr(sp.btn)}`);
  f.push(`mv_type: ${fmtStr(sp.type)}`);
  f.push(`anim: ${fmtStr(sp.anim)}`);
  f.push(`startup: ${fmtF64(sp.startup)}`);
  f.push(`recovery: ${fmtF64(sp.recovery)}`);
  for (const [rust, js] of [
    ['active', 'active'], ['dmg', 'dmg'], ['hits', 'hits'], ['vy', 'vy'], ['vx', 'vx'],
    ['invuln', 'invuln'], ['range', 'range'], ['window', 'window'], ['stun', 'stun'],
    ['push', 'push'], ['heal', 'heal'], ['amount', 'amount'], ['regen', 'regen'],
    ['delay', 'delay'], ['self_dmg', 'selfDmg'], ['drain', 'drain'],
  ]) if (sp[js] !== undefined) f.push(`${rust}: ${optF64(sp[js])}`);
  for (const [rust, js] of [['text', 'text'], ['to', 'to'], ['counter_anim', 'counterAnim'], ['kind', 'kind']])
    if (sp[js] !== undefined) f.push(`${rust}: ${optStr(sp[js])}`);
  for (const [rust, js] of [
    ['return_weapon', 'returnWeapon'], ['uses_focus', 'usesFocus'], ['armor', 'armor'],
    ['guard_break', 'guardBreak'], ['through', 'through'], ['unblockable', 'unblockable'], ['dragon', 'dragon'],
  ]) if (sp[js] !== undefined) f.push(`${rust}: ${optBool(sp[js])}`);
  if (sp.color !== undefined) f.push(`color: ${optU32(sp.color)}`);
  if (sp.dist !== undefined) f.push(`dist: Some(${fmtVec3(sp.dist, 'dist')})`);
  if (sp.proj !== undefined) f.push(`proj: Some(${projRust(sp.proj)})`);
  if (sp.buff !== undefined) f.push(`buff: Some(${buffRust(sp.buff)})`);
  if (sp.effect !== undefined) f.push(`effect: Some(${effectRust(sp.effect)})`);
  if (sp.debuff !== undefined) f.push(`debuff: Some(${debuffRust(sp.debuff)})`);
  f.push('..EMPTY_SPECIAL');
  return `Special {\n      ${f.join(',\n      ')}\n    }`;
}
function normalRust(n) {
  const f = [
    `frames: ${fmtStr2(n.frames, 'frames')}`,
    `startup: ${fmtF64(n.startup)}`,
    `active: ${fmtF64(n.active)}`,
    `recovery: ${fmtF64(n.recovery)}`,
    `dmg: ${fmtF64(n.dmg)}`,
    `reach: ${optF64(n.reach)}`,
    `reach_mul: ${optF64(n.reachMul)}`,
    `y: ${fmtVec2(n.y, 'y')}`,
    `guard: ${fmtStr(n.guard)}`,
    `hs: ${optF64(n.hs)}`,
    `bs: ${optF64(n.bs)}`,
    `push: ${optF64(n.push)}`,
    `stop: ${fmtF64(n.stop)}`,
    `kick: ${fmtBool(!!n.kick)}`,
    `heavy: ${fmtBool(!!n.heavy)}`,
    `crouch: ${fmtBool(!!n.crouch)}`,
    `knock: ${fmtBool(!!n.knock)}`,
    `air: ${fmtBool(!!n.air)}`,
    `depth_arc: ${optF64(n.depthArc)}`,
  ];
  return `Normal { ${f.join(', ')} }`;
}
function weaponRust(w) {
  return `Weapon { len: ${fmtF64(w.len)}, reach: ${fmtF64(w.reach)}, grip: ${fmtF64(w.grip)}, two_hand: ${fmtBool(w.twoHand)}, speed: ${fmtF64(w.speed)}, power: ${fmtF64(w.power)}, sheath: ${fmtBool(w.sheath)}, hand: ${optStr(w.hand)} }`;
}
function statsRust(s) {
  return `Stats { hp: ${fmtF64(s.hp)}, walk: ${fmtF64(s.walk)}, power: ${fmtF64(s.power)}, defense: ${fmtF64(s.defense)} }`;
}

// --- validation --------------------------------------------------------------
const weaponIds = Object.keys(WEAPONS);
const normalIds = Object.keys(NORMALS);
if (ROSTER.length !== 15) fail(`expected 15 fighters, got ${ROSTER.length}`);
for (const r of ROSTER) {
  if (!Array.isArray(r.specials) || r.specials.length !== 4) fail(`${r.id}: expected 4 specials, got ${r.specials?.length}`);
  if (!Array.isArray(r.quotes) || r.quotes.length !== 3) fail(`${r.id}: expected 3 quotes, got ${r.quotes?.length}`);
  if (!r.super || typeof r.super !== 'object') fail(`${r.id}: missing super`);
  if (!r.stats) fail(`${r.id}: missing stats`);
}

// --- assemble data.rs --------------------------------------------------------
const L = [];
L.push('// @generated by rust/tools/gen_roster.mjs — DO NOT EDIT BY HAND.');
L.push('// Regenerate: node rust/tools/gen_roster.mjs   (after any change to js/roster.js,');
L.push('// js/fighter.js, js/evasion.js, js/body-scale.js). Floats are shortest-round-trip');
L.push('// f64 literals; Rust str::parse reconstitutes them bit-exactly (ADR-007).');
L.push('');
L.push('use crate::model::*;');
L.push('');

// constants
L.push('// --- simulation constants (js/fighter.js:7-10, js/game.js:15,19,20) ---');
L.push(`pub const GRAV: f64 = ${fmtF64(GRAV)};`);
L.push(`pub const STAGE_HALF: f64 = ${fmtF64(STAGE_HALF)};`);
L.push(`pub const STAGE_DEPTH: f64 = ${fmtF64(STAGE_DEPTH)};`);
L.push(`pub const MELEE_DEPTH: f64 = ${fmtF64(MELEE_DEPTH)};`);
L.push(`pub const TAUNT_TICKS: f64 = ${fmtF64(TAUNT_TICKS)};`);
L.push(`pub const GRASP_HOLD_TICKS: f64 = ${fmtF64(GRASP_HOLD_TICKS)};`);
L.push(`pub const GRASP_BREAK_TICKS: f64 = ${fmtF64(GRASP_BREAK_TICKS)};`);
L.push('');

// weapons
L.push('// --- WEAPONS (js/roster.js:5-15) ---');
L.push(`pub static WEAPONS: [(&'static str, Weapon); ${weaponIds.length}] = [`);
for (const id of weaponIds) L.push(`    (${fmtStr(id)}, ${weaponRust(WEAPONS[id])}),`);
L.push('];');
L.push('');
L.push(`pub fn weapon(id: &str) -> &'static Weapon {`);
L.push('    WEAPONS.iter().find(|e| e.0 == id).map(|e| &e.1).unwrap_or_else(|| panic!("unknown weapon: {id}"))');
L.push('}');
L.push('');

// normals
L.push('// --- NORMALS (js/fighter.js:12-29) ---');
L.push(`pub static NORMALS: [(&'static str, Normal); ${normalIds.length}] = [`);
for (const id of normalIds) L.push(`    (${fmtStr(id)}, ${normalRust(NORMALS[id])}),`);
L.push('];');
L.push('');
L.push(`pub fn normal(name: &str) -> &'static Normal {`);
L.push('    NORMALS.iter().find(|e| e.0 == name).map(|e| &e.1).unwrap_or_else(|| panic!("unknown normal: {name}"))');
L.push('}');
L.push('');

// evade
L.push('// --- EVADE (js/evasion.js:3-6) ---');
for (const key of Object.keys(EVADE)) {
  const e = EVADE[key];
  L.push(`pub static EVADE_${key.toUpperCase()}: EvadeDef = EvadeDef { frames: ${fmtF64(e.frames)}, invuln_start: ${fmtF64(e.invulnStart)}, invuln_end: ${fmtF64(e.invulnEnd)}, travel_frames: ${fmtF64(e.travelFrames)}, distance: ${fmtF64(e.distance)} };`);
}
L.push('');
L.push('pub fn evade(state: &str) -> Option<&\'static EvadeDef> {');
L.push('    match state {');
for (const key of Object.keys(EVADE)) L.push(`        ${fmtStr(key)} => Some(&EVADE_${key.toUpperCase()}),`);
L.push('        _ => None,');
L.push('    }');
L.push('}');
L.push('');

// roster
L.push('// --- ROSTER (js/roster.js:18-327) ---');
L.push(`pub static ROSTER: [FighterDef; ${ROSTER.length}] = [`);
for (const r of ROSTER) {
  L.push('    FighterDef {');
  L.push(`        id: ${fmtStr(r.id)},`);
  L.push(`        name: ${fmtStr(r.name)},`);
  L.push(`        weapon: ${fmtStr(r.weapon)},`);
  L.push(`        stats: ${statsRust(r.stats)},`);
  L.push('        specials: [');
  for (const sp of r.specials) L.push(`            ${specialRust(sp)},`);
  L.push('        ],');
  L.push(`        super_move: ${specialRust(r.super)},`);
  L.push(`        quotes: [${r.quotes.map((q) => fmtStr(q)).join(', ')}],`);
  L.push('    },');
}
L.push('];');
L.push('');
L.push(`pub fn fighter_def(id: &str) -> &'static FighterDef {`);
L.push('    ROSTER.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("unknown fighter: {id}"))');
L.push('}');
L.push('');

// standing height / combat scale
L.push('// --- standingHeight + combatScale (js/body-scale.js) ---');
const shIds = Object.keys(standingHeight);
L.push(`pub static STANDING_HEIGHT: [(&'static str, f64); ${shIds.length}] = [`);
for (const id of shIds) L.push(`    (${fmtStr(id)}, ${fmtF64(standingHeight[id])}),`);
L.push('];');
L.push('');
L.push('pub const DEFAULT_STANDING_HEIGHT: f64 = 1.78f64;');
L.push('');
L.push('pub fn standing_height(id: &str) -> f64 {');
L.push('    STANDING_HEIGHT.iter().find(|e| e.0 == id).map(|e| e.1).unwrap_or(DEFAULT_STANDING_HEIGHT)');
L.push('}');
L.push('');
L.push('/// JS: combatScale = id => (standingHeight[id] ?? 1.78) / 1.78');
L.push('pub fn combat_scale(id: &str) -> f64 {');
L.push('    standing_height(id) / DEFAULT_STANDING_HEIGHT');
L.push('}');
L.push('');

const outPath = new URL('../crates/sim/src/data.rs', import.meta.url);
writeFileSync(outPath, L.join('\n') + '\n', 'utf8');

// --- digest (verification aid) ----------------------------------------------
const totalSpecials = ROSTER.reduce((n, r) => n + r.specials.length + 1, 0);
console.log('gen_roster: wrote data.rs');
console.log(`  weapons=${weaponIds.length} normals=${normalIds.length} roster=${ROSTER.length} specials+supers=${totalSpecials}`);
console.log(`  spot: natsuko.hp=${ROSTER[0].stats.hp} yari.reach=${WEAPONS.yari.reach} light.startup=${NORMALS.light.startup} dodge.frames=${EVADE.dodge.frames} yosai.height=${standingHeight.yosai} combat_scale(natsuko)=${(standingHeight.natsuko / 1.78)}`);