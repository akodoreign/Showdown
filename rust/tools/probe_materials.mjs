// probe_materials.mjs — U1-P7 material/sound-name parity vectors.
//
// Imports the REAL js/audio.js helpers (attackMaterial / impactSound /
// guardSound / releaseSound — audio.js:21-56), which are pure functions of
// move/projectile/weapon data (no rng, no state, no browser API at import),
// and records (inputs, output) vectors for the Rust port in sound.rs:
//   attack_material_projectile, impact_sound, guard_sound, release_sound.
//
// These four are the P7 hit-group foundational helpers: `hit`/`clash` call
// attackMaterial/impactSound/guardSound, `spawnProjectile`/`updateProjectiles`
// call attackMaterial(projectile)/releaseSound. The move branch of
// attackMaterial + swingSound already ship (P5a, gated via runMove); this gate
// covers the deferred projectile branch + the impact/guard/release tables.
//
// Regenerate after any change to js/audio.js:
//   node rust/tools/probe_materials.mjs > rust/crates/sim/tests/materials-vectors.jsonl
//
// Vector shape (one flat JSON object per line):
//   {id, fn:'attackMaterialProj', kind, out}
//   {id, fn:'impactSound', material, heavy, armored, out}   // out null == JS undefined
//   {id, fn:'guardSound', material, disarmed, weapon, out}
//   {id, fn:'releaseSound', kind, out}

const ROOT = new URL('../../', import.meta.url);
const u = (p) => new URL(p, ROOT).href;
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n');

const { attackMaterial, impactSound, guardSound, releaseSound } = await import(u('js/audio.js'));

// A projectile's material is a pure function of its kind; the move branch never
// runs when a projectile is present, so the fighter/move args are dummies.
const DF = { disarmed: false, def: { weapon: 'katana' } };
const DM = { breath: null, kick: false, guard: 'mid', name: 'x', heavy: false, super: false };

const vectors = [];

// --- attackMaterial: PROJECTILE branch (audio.js:22-28) ---
// Every kind the RELEASES/projectile space uses, plus unmapped kinds (-> element).
const projKinds = [
  'arrow', 'spear', 'tanto', 'shuriken', 'crescent',
  'coin', 'net', 'pouch', 'powder',
  'fire', 'void', 'wave', 'tide', 'blood', 'raven', 'quake', 'notes',
  'bolt', 'xyz', // unmapped -> element
];
for (const kind of projKinds) {
  vectors.push({ id: `matproj.${kind}`, fn: 'attackMaterialProj', kind, out: attackMaterial(DF, DM, { kind }) });
}

// --- impactSound (audio.js:42-47) ---
// All 7 materials attackMaterial can produce x heavy x armored, plus an unmapped
// material to pin the IMPACTS[key] === undefined -> null path (armored still -> armorHit).
const impMaterials = ['edge', 'body', 'spear', 'wood', 'club', 'arrow', 'element', 'unknown'];
for (const material of impMaterials) {
  for (const heavy of [false, true]) {
    for (const armored of [false, true]) {
      const r = impactSound(material, heavy, armored);
      vectors.push({ id: `imp.${material}.${heavy}.${armored}`, fn: 'impactSound', material, heavy, armored, out: r ?? null });
    }
  }
}

// --- guardSound (audio.js:49-54) ---
// material x disarmed x weapon, covering every branch: body/disarmed/fists ->
// blockSoft, element -> impactDust, wood/bo/yumi -> woodGuard, else block.
const gdnMaterials = ['edge', 'body', 'spear', 'wood', 'club', 'arrow', 'element'];
const gdnWeapons = ['fists', 'bo', 'yumi', 'katana'];
for (const material of gdnMaterials) {
  for (const disarmed of [false, true]) {
    for (const weapon of gdnWeapons) {
      const defender = { disarmed, def: { weapon } };
      vectors.push({ id: `gdn.${material}.${disarmed}.${weapon}`, fn: 'guardSound', material, disarmed, weapon, out: guardSound(material, defender) });
    }
  }
}

// --- releaseSound (audio.js:5-10, 56) ---
// Every RELEASES key + an unmapped kind (-> 'throw' fallback).
const relKinds = [
  'arrow', 'spear', 'tanto', 'shuriken', 'fire', 'void', 'wave', 'tide', 'blood',
  'raven', 'coin', 'notes', 'crescent', 'quake', 'pouch', 'net', 'powder',
  'unknown', // -> 'throw'
];
for (const kind of relKinds) {
  vectors.push({ id: `rel.${kind}`, fn: 'releaseSound', kind, out: releaseSound(kind) });
}

for (const v of vectors) out(v);
process.stderr.write(`${vectors.length} material vectors\n`);