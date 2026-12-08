// probe_motion.mjs — U3b oracle probe: native motion records sampled by three.js.
//
// For a spread of js/anim/local-motions-pack records (every other manifest clip,
// rotating through its cast), applies the bindNativeMotion math
// (js/anim/native-motion.js:7-45 — Hips.position root-travel consumption x rig
// scale, upper-body filter) and samples every channel with three's own
// AnimationClip.parse + track.createInterpolant().evaluate(t) after the
// sample()-clamp (MathUtils.clamp(seconds, 0, duration)).
//
// The rig scale is a probe input (the real one comes from the roster-scaled
// model — U4). Each vector records, per sample time, an FNV-1a 32 hash over the
// f32 bit patterns of every channel's result buffer (channel order = clip
// order); the first vector also carries the raw values for diagnosis.
//
// Run:  node rust/tools/probe_motion.mjs > rust/crates/anim/tests/motion-vectors.jsonl
// Gate: rust/crates/anim/tests/motion_parity.rs

import { readFileSync } from 'node:fs';

const ROOT = new URL('../../', import.meta.url);
const THREE = await import(new URL('vendor/three.module.js', ROOT).href);
const PACK = new URL('js/anim/local-motions-pack/', ROOT);
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n');

const f32 = new Float32Array(1);
const u32 = new Uint32Array(f32.buffer);
function hashBuffers(bufs) {
  let h = 0x811c9dc5;
  for (const b of bufs) for (let i = 0; i < b.length; i++) {
    f32[0] = b[i];
    const bits = u32[0];
    for (let k = 0; k < 4; k++) h = Math.imul((h ^ ((bits >>> (8 * k)) & 0xff)) >>> 0, 16777619) >>> 0;
  }
  return h;
}

// mulberry32 — deterministic sample times.
function rng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6D2B79F5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const UPPER = /^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))/;
const manifest = JSON.parse(readFileSync(new URL('manifest.json', PACK), 'utf8'));

let n = 0;
for (let i = 0; i < manifest.length; i += 2) {
  const entry = manifest[i];
  const cast = entry.previewActors;
  const fighter = cast[(i >> 1) % cast.length];
  const record = JSON.parse(readFileSync(new URL(`${entry.folder}/${fighter}.json`, PACK), 'utf8'));
  const scale = 0.9 + (i % 7) * 0.03;
  const travel = i % 4 !== 2;
  const upperBody = i % 5 === 0 && fighter !== 'yasurugi';
  // bindNativeMotion (native-motion.js:12-22), rig lookups replaced by `scale`.
  const clip = THREE.AnimationClip.parse(record.clip);
  const hips = clip.tracks.find((t) => t.name === 'Hips.position');
  for (let k = 0; k < hips.times.length; k++) {
    for (let axis = 0; axis < 3; axis++) {
      const consume = (!travel && axis !== 1) ? record.rootTravel[k][axis] : 0;
      hips.values[k * 3 + axis] = (hips.values[k * 3 + axis] - consume) * scale;
    }
  }
  if (upperBody) clip.tracks = clip.tracks.filter((t) => UPPER.test(t.name));
  const interps = clip.tracks.map((t) => t.createInterpolant());
  // Sample times: out-of-range, both ends, exact keys, key midpoints, random.
  const kt = Array.from(hips.times);
  const key = (j) => kt[Math.min(j, kt.length - 1)];
  const times = [-0.25, 0, clip.duration, clip.duration + 1, key(1), key(2), key(kt.length - 1), key(kt.length >> 1),
    (key(3) + key(4)) / 2, (key(10) + key(11)) / 2];
  if (times.some((x) => typeof x !== 'number' || Number.isNaN(x))) throw new Error(`bad sample time in ${entry.folder}`);
  const r = rng(1000 + i);
  for (let k = 0; k < 14; k++) times.push(r() * clip.duration);
  const hashes = [];
  let values = null;
  if (n === 0) values = [];
  for (const s of times) {
    const t = THREE.MathUtils.clamp(s, 0, clip.duration);
    // evaluate() returns the interpolant's own result buffer: snapshot it.
    const bufs = interps.map((ip) => Float32Array.from(ip.evaluate(t)));
    hashes.push(hashBuffers(bufs));
    if (values) values.push(bufs.map((b) => Array.from(b)));
  }
  out({ id: `motion.${entry.folder}.${fighter}`, folder: entry.folder, fighter, scale, travel, upperBody,
    duration: clip.duration, channels: clip.tracks.map((t) => t.name), times, hashes, ...(values ? { values } : {}) });
  n++;
}

// Synthetic slerpFlat edge cases the baked clips never hit: opposite-hemisphere
// keys (dot < 0 -> dir = -1), identical keys, a tiny step (sqrSin <= EPSILON
// -> normalized lerp), plus a vector track. Raw values recorded.
{
  const q = (ax, ay, az, ang) => { const n = Math.hypot(ax, ay, az), s = Math.sin(ang / 2); return [ax / n * s, ay / n * s, az / n * s, Math.cos(ang / 2)]; };
  const qa = q(1, 2, 3, 0.4), qb = q(-2, 1, 0.5, 2.9), qbNeg = qb.map((x) => -x), qTiny = q(1, 2, 3, 0.4 + 1e-9);
  const qtimes = [0, 0.5, 1, 1.5, 2];
  const qvalues = [...qa, ...qbNeg, ...qb, ...qb, ...qTiny];
  const vtimes = [0, 0.25, 1.75];
  const vvalues = [0.1, -2, 3.5, 1e-3, 7.25, -0.5, -4, 0, 2];
  const tracks = [
    new THREE.QuaternionKeyframeTrack('Spine.quaternion', qtimes, qvalues),
    new THREE.VectorKeyframeTrack('Hips.position', vtimes, vvalues),
  ];
  const times = [-1, 0, 0.1, 0.25, 0.49, 0.5, 0.75, 1, 1.2, 1.5, 1.6, 1.99, 2, 3];
  const ips = tracks.map((t) => t.createInterpolant());
  const values = times.map((t) => ips.map((ip) => Array.from(Float32Array.from(ip.evaluate(t)))));
  out({ id: 'synthetic.slerp', synthetic: true,
    tracks: tracks.map((t) => ({ name: t.name, type: t.ValueTypeName, times: Array.from(t.times), values: Array.from(t.values) })),
    times, values });
}
