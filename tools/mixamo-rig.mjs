#!/usr/bin/env node
// Canonical Mixamo rig pass for the 15 roster fighter bodies (art/True3d/<id>/<id>_base.glb).
//
//   node tools/mixamo-rig.mjs            convert every roster body in place, then validate
//   node tools/mixamo-rig.mjs natsuko    convert only the named fighters
//   node tools/mixamo-rig.mjs --check    no writes: every body must already be canonical
//
// The pass is idempotent: converting a converted body reproduces it byte for byte.
// What it does (each step is validated on the written bytes):
//   * names: every joint becomes its literal Mixamo name, `mixamorig:<Name>`;
//   * hierarchy: the full 65-joint Mixamo skeleton. The three Mixamo leaf bones that the
//     exporter omitted (HeadTop_End, LeftToe_End, RightToe_End) are appended as unweighted
//     children of Head / LeftToeBase / RightToeBase, placed on the body surface by a ray cast
//     along the parent's rest axis (Head: local +Y to the crown; ToeBase: the horizontal
//     Foot->ToeBase direction to the toe tip). Existing joint indices are unchanged;
//   * rest orientation: unchanged and uniform. Every joint keeps an identity local rotation
//     (world-aligned rest frames) because the native motion records in
//     js/anim/local-motions-pack store absolute local quaternions in exactly these frames;
//   * inverse binds: recomputed for all 65 joints in float64 from the node TRS;
//   * skin weights: influences below 1e-3 (incl. 1e-12 slot padding) dropped, renormalized,
//     sorted heaviest first, unused slots zeroed (joint 0, weight 0) as the glTF spec asks.
//     Cross-limb "bleed" removal was measured and rejected: the bind meshes join arm and
//     torso skin, so cutting those blends tears the joining triangles (see the rig report);
//   * shading: smooth NORMALs (angle-weighted, welded across UV seams) are added;
//   * container: rebuilt with 4-byte-aligned bufferViews carrying their targets and no
//     unused objects. POSITION, TEXCOORD_0, indices and the embedded PNG are copied unchanged,
//     so the standing height, UV layout and texture (the art) are untouched.
// Receipts follow the bytes: roster-receipt.json and <id>/mesh-receipt.json get the new
// sha256 (previous value kept as previous_glb_sha256), and art/True3d JSON sidecars that
// were bound to the old body sha256 (hair fits, decal placements) are rebound, since the
// geometry they were fitted to is identical.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ART = path.join(ROOT, 'art', 'True3d');
const PREFIX = 'mixamorig:';
const TOOL = 'tools/mixamo-rig.mjs';
const PRUNE = 1e-3;

// ---------------------------------------------------------------- Mixamo skeleton
const DIGITS = ['Thumb', 'Index', 'Middle', 'Ring', 'Pinky'];
const PARENT = { Hips: null, Spine: 'Hips', Spine1: 'Spine', Spine2: 'Spine1', Neck: 'Spine2', Head: 'Neck', HeadTop_End: 'Head' };
for (const s of ['Left', 'Right']) {
  Object.assign(PARENT, { [s + 'Shoulder']: 'Spine2', [s + 'Arm']: s + 'Shoulder', [s + 'ForeArm']: s + 'Arm', [s + 'Hand']: s + 'ForeArm' });
  for (const d of DIGITS) for (let k = 1; k <= 4; k++) PARENT[`${s}Hand${d}${k}`] = k === 1 ? s + 'Hand' : `${s}Hand${d}${k - 1}`;
  Object.assign(PARENT, { [s + 'UpLeg']: 'Hips', [s + 'Leg']: s + 'UpLeg', [s + 'Foot']: s + 'Leg', [s + 'ToeBase']: s + 'Foot', [s + 'Toe_End']: s + 'ToeBase' });
}
const END_BONES = ['HeadTop_End', 'LeftToe_End', 'RightToe_End'];
const MIXAMO = Object.keys(PARENT);
if (MIXAMO.length !== 65) throw new Error('Mixamo table must list 65 joints');
export const bare = name => String(name).replace(/^mixamorig\d*[:_]?/, '');

// ---------------------------------------------------------------- small f64 linear algebra
const I4 = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
function compose(n) { // column-major, glTF TRS
  if (n.matrix) return n.matrix.slice();
  const [x, y, z, w] = n.rotation ?? [0, 0, 0, 1], [sx, sy, sz] = n.scale ?? [1, 1, 1], t = n.translation ?? [0, 0, 0];
  const x2 = x + x, y2 = y + y, z2 = z + z, xx = x * x2, xy = x * y2, xz = x * z2, yy = y * y2, yz = y * z2, zz = z * z2, wx = w * x2, wy = w * y2, wz = w * z2;
  return [(1 - (yy + zz)) * sx, (xy + wz) * sx, (xz - wy) * sx, 0, (xy - wz) * sy, (1 - (xx + zz)) * sy, (yz + wx) * sy, 0,
    (xz + wy) * sz, (yz - wx) * sz, (1 - (xx + yy)) * sz, 0, t[0], t[1], t[2], 1];
}
function mul(a, b) {
  const o = new Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s;
  }
  return o;
}
function invert(m) {
  const [a00, a01, a02, a03, a10, a11, a12, a13, a20, a21, a22, a23, a30, a31, a32, a33] = m;
  const b00 = a00 * a11 - a01 * a10, b01 = a00 * a12 - a02 * a10, b02 = a00 * a13 - a03 * a10, b03 = a01 * a12 - a02 * a11,
    b04 = a01 * a13 - a03 * a11, b05 = a02 * a13 - a03 * a12, b06 = a20 * a31 - a21 * a30, b07 = a20 * a32 - a22 * a30,
    b08 = a20 * a33 - a23 * a30, b09 = a21 * a32 - a22 * a31, b10 = a21 * a33 - a23 * a31, b11 = a22 * a33 - a23 * a32;
  const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
  if (!det) throw new Error('singular matrix');
  const d = 1 / det;
  return [(a11 * b11 - a12 * b10 + a13 * b09) * d, (a02 * b10 - a01 * b11 - a03 * b09) * d, (a31 * b05 - a32 * b04 + a33 * b03) * d, (a22 * b04 - a21 * b05 - a23 * b03) * d,
    (a12 * b08 - a10 * b11 - a13 * b07) * d, (a00 * b11 - a02 * b08 + a03 * b07) * d, (a32 * b02 - a30 * b05 - a33 * b01) * d, (a20 * b05 - a22 * b02 + a23 * b01) * d,
    (a10 * b10 - a11 * b08 + a13 * b06) * d, (a01 * b08 - a00 * b10 - a03 * b06) * d, (a30 * b04 - a31 * b02 + a33 * b00) * d, (a21 * b02 - a20 * b04 - a23 * b00) * d,
    (a11 * b07 - a10 * b09 - a12 * b06) * d, (a00 * b09 - a01 * b07 + a02 * b06) * d, (a31 * b01 - a30 * b03 - a32 * b00) * d, (a20 * b03 - a21 * b01 + a22 * b00) * d];
}
const xform = (m, p) => [0, 1, 2].map(r => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
const dirOf = (m, v) => [0, 1, 2].map(r => m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2]);
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = a => { const l = Math.hypot(...a); return l ? a.map(v => v / l) : a; };

// ---------------------------------------------------------------- GLB container
const COMPS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const CTOR = { 5120: Int8Array, 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array };
export function readGlb(buf) {
  if (buf.readUInt32LE(0) !== 0x46546c67 || buf.readUInt32LE(4) !== 2) throw new Error('not a glTF 2.0 GLB');
  let o = 12, json, bin;
  while (o < buf.length) {
    const len = buf.readUInt32LE(o), type = buf.readUInt32LE(o + 4), body = buf.subarray(o + 8, o + 8 + len);
    if (type === 0x4e4f534a) json = JSON.parse(body.toString('utf8'));
    else if (type === 0x004e4942) bin = body;
    o += 8 + len;
  }
  if (!json || !bin) throw new Error('GLB needs JSON and BIN chunks');
  return { g: json, bin };
}
export function accessor(g, bin, i) {
  const a = g.accessors[i], v = g.bufferViews[a.bufferView], n = COMPS[a.type], C = CTOR[a.componentType];
  if (a.sparse) throw new Error('sparse accessors unsupported');
  if (v.byteStride && v.byteStride !== n * C.BYTES_PER_ELEMENT) throw new Error('interleaved accessors unsupported');
  const start = (v.byteOffset ?? 0) + (a.byteOffset ?? 0), bytes = a.count * n * C.BYTES_PER_ELEMENT;
  const copy = new Uint8Array(bytes); copy.set(bin.subarray(start, start + bytes));
  return new C(copy.buffer);
}
function writeGlb(g, parts) {
  const chunks = [];
  let offset = 0;
  g.bufferViews = [];
  for (const p of parts) {
    const pad = (4 - (offset % 4)) % 4;
    if (pad) { chunks.push(Buffer.alloc(pad)); offset += pad; }
    const bytes = Buffer.from(p.bytes.buffer, p.bytes.byteOffset, p.bytes.byteLength);
    g.bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length, ...(p.target && { target: p.target }) });
    chunks.push(bytes); offset += bytes.length;
  }
  const tail = (4 - (offset % 4)) % 4;
  if (tail) { chunks.push(Buffer.alloc(tail)); offset += tail; }
  g.buffers = [{ byteLength: offset }];
  let json = Buffer.from(JSON.stringify(g), 'utf8');
  if (json.length % 4) json = Buffer.concat([json, Buffer.alloc(4 - (json.length % 4), 0x20)]);
  const bin = Buffer.concat(chunks);
  const head = Buffer.alloc(12), jh = Buffer.alloc(8), bh = Buffer.alloc(8);
  head.writeUInt32LE(0x46546c67, 0); head.writeUInt32LE(2, 4); head.writeUInt32LE(12 + 8 + json.length + 8 + bin.length, 8);
  jh.writeUInt32LE(json.length, 0); jh.writeUInt32LE(0x4e4f534a, 4);
  bh.writeUInt32LE(bin.length, 0); bh.writeUInt32LE(0x004e4942, 4);
  return Buffer.concat([head, jh, json, bh, bin]);
}

// ---------------------------------------------------------------- mesh helpers
function rayHits(P, I, tris, origin, dir) { // Moller-Trumbore, both faces, t > 0
  const hits = [];
  for (const t of tris) {
    const a = [P[3 * I[3 * t]], P[3 * I[3 * t] + 1], P[3 * I[3 * t] + 2]];
    const b = [P[3 * I[3 * t + 1]], P[3 * I[3 * t + 1] + 1], P[3 * I[3 * t + 1] + 2]];
    const c = [P[3 * I[3 * t + 2]], P[3 * I[3 * t + 2] + 1], P[3 * I[3 * t + 2] + 2]];
    const e1 = sub(b, a), e2 = sub(c, a), p = cross(dir, e2), det = dot(e1, p);
    if (Math.abs(det) < 1e-14) continue;
    const s = sub(origin, a), u = dot(s, p) / det; if (u < 0 || u > 1) continue;
    const q = cross(s, e1), v = dot(dir, q) / det; if (v < 0 || u + v > 1) continue;
    const d = dot(e2, q) / det; if (d > 0) hits.push(d);
  }
  return hits;
}
// Angle-weighted smooth normals, welded across vertices that share a position (UV seams).
function smoothNormals(P, I) {
  const n = P.length / 3, key = new Map(), weld = new Int32Array(n);
  for (let i = 0; i < n; i++) {
    const k = `${P[3 * i]},${P[3 * i + 1]},${P[3 * i + 2]}`;
    if (!key.has(k)) key.set(k, i); weld[i] = key.get(k);
  }
  const acc = new Float64Array(n * 3);
  for (let t = 0; t < I.length; t += 3) {
    const ids = [I[t], I[t + 1], I[t + 2]], v = ids.map(i => [P[3 * i], P[3 * i + 1], P[3 * i + 2]]);
    const fn = norm(cross(sub(v[1], v[0]), sub(v[2], v[0])));
    if (!fn.some(Boolean)) continue;
    for (let k = 0; k < 3; k++) {
      const e1 = norm(sub(v[(k + 1) % 3], v[k])), e2 = norm(sub(v[(k + 2) % 3], v[k]));
      const angle = Math.acos(Math.max(-1, Math.min(1, dot(e1, e2))));
      const w = weld[ids[k]];
      for (let a = 0; a < 3; a++) acc[3 * w + a] += fn[a] * angle;
    }
  }
  const N = new Float32Array(n * 3);
  let fallback = 0;
  for (let i = 0; i < n; i++) {
    const w = weld[i]; let v = norm([acc[3 * w], acc[3 * w + 1], acc[3 * w + 2]]);
    if (!v.some(Boolean)) { v = [0, 1, 0]; fallback++; }
    N.set(v, 3 * i);
  }
  return { N, welded: n - key.size, fallback };
}

// ---------------------------------------------------------------- the conversion
export function convert(buf) {
  const { g, bin } = readGlb(buf);
  if (g.meshes?.length !== 1 || g.skins?.length !== 1 || g.meshes[0].primitives.length !== 1) throw new Error('expected one skinned mesh');
  const meshNode = g.nodes.findIndex(n => n.mesh === 0);
  if (meshNode < 0 || g.nodes[meshNode].skin !== 0) throw new Error('mesh node must carry skin 0');
  const mn = g.nodes[meshNode];
  if (mn.matrix || mn.translation || mn.rotation || mn.scale) throw new Error('mesh node must sit at the origin');
  if (g.animations?.length) throw new Error('animations unsupported');
  const prim = g.meshes[0].primitives[0], skin = g.skins[0];
  for (const n of g.nodes) if (n.name !== undefined && n !== mn) n.name = bare(n.name);
  // Hierarchy.
  const parentOf = []; g.nodes.forEach((n, i) => (n.children ?? []).forEach(c => { parentOf[c] = i; }));
  const byName = new Map();
  for (const j of skin.joints) {
    const name = g.nodes[j].name;
    if (!(name in PARENT)) throw new Error('non-Mixamo joint ' + name);
    if (byName.has(name)) throw new Error('duplicate joint ' + name);
    byName.set(name, j);
  }
  for (const name of MIXAMO) if (!END_BONES.includes(name) && !byName.has(name)) throw new Error('missing Mixamo joint ' + name);
  // Vertex data.
  const I = accessor(g, bin, prim.indices), P = accessor(g, bin, prim.attributes.POSITION), UV = accessor(g, bin, prim.attributes.TEXCOORD_0);
  const J = accessor(g, bin, prim.attributes.JOINTS_0), W = accessor(g, bin, prim.attributes.WEIGHTS_0);
  if (!(W instanceof Float32Array)) throw new Error('WEIGHTS_0 must be float');
  if (!(I instanceof Uint32Array) && !(I instanceof Uint16Array)) throw new Error('indices must be u16/u32');
  const jointName = skin.joints.map(j => g.nodes[j].name);
  // Skin weights.
  const stats = { touched: 0, pruned: 0, prunedMass: 0, prunedMax: 0, resorted: 0, zeroed: 0 };
  for (let v = 0; v < W.length / 4; v++) {
    const slots = [0, 1, 2, 3].map(k => ({ j: J[4 * v + k], w: W[4 * v + k] }));
    const live = slots.filter(s => s.w > 0);
    if (!live.length) throw new Error('unweighted vertex ' + v);
    const dom = live.reduce((a, b) => (b.w > a.w ? b : a));
    const keep = [];
    for (const s of live) {
      if (s !== dom && s.w < PRUNE) { stats.pruned++; stats.prunedMass += s.w; stats.prunedMax = Math.max(stats.prunedMax, s.w); continue; }
      keep.push(s);
    }
    keep.sort((a, b) => b.w - a.w || a.j - b.j);
    const zeroJunk = slots.some(s => !(s.w > 0) && s.j !== 0);
    const sorted = live.length === keep.length && live.every((s, k) => s === keep[k]);
    if (keep.length === live.length && sorted && !zeroJunk && slots.slice(0, keep.length).every((s, k) => s === keep[k])) continue;
    stats.touched++;
    if (keep.length === live.length && !sorted) stats.resorted++;
    if (zeroJunk) stats.zeroed++;
    let total = 0; for (const s of keep) total += s.w;
    const out = keep.map(s => ({ j: s.j, w: Math.fround(s.w / total) }));
    let rest = 0; for (let k = 1; k < out.length; k++) rest += out[k].w;
    out[0].w = Math.fround(1 - rest);
    for (let k = 0; k < 4; k++) { J[4 * v + k] = out[k]?.j ?? 0; W[4 * v + k] = out[k]?.w ?? 0; }
  }
  // World matrices of the joints present.
  const worldOf = i => { let m = I4(); for (let k = i; k !== undefined; k = parentOf[k]) m = mul(compose(g.nodes[k]), m); return m; };
  const weightOn = (v, names) => { let s = 0; for (let k = 0; k < 4; k++) if (names.has(jointName[J[4 * v + k]])) s += W[4 * v + k]; return s; };
  const trianglesOf = names => {
    const tris = []; for (let t = 0; t < I.length / 3; t++) if ([0, 1, 2].every(k => weightOn(I[3 * t + k], names) > .5)) tris.push(t); return tris;
  };
  const verticesOf = names => { const out = []; for (let v = 0; v < P.length / 3; v++) if (weightOn(v, names) > .5) out.push([P[3 * v], P[3 * v + 1], P[3 * v + 2]]); return out; };
  const ends = {};
  const surface = (origin, dir, names) => {
    const hits = rayHits(P, I, trianglesOf(names), origin, dir);
    if (hits.length) return { t: Math.max(...hits), how: 'ray' };
    const vs = verticesOf(names); if (!vs.length) throw new Error('no vertices for ' + [...names]);
    return { t: Math.max(...vs.map(p => dot(sub(p, origin), dir))), how: 'vertex-extent' };
  };
  const placeEnd = (end, parentName, dir, names) => {
    const pw = worldOf(byName.get(parentName)), origin = xform(pw, [0, 0, 0]);
    const { t, how } = surface(origin, dir, names);
    const tip = origin.map((o, a) => o + dir[a] * t);
    const local = xform(invert(pw), tip);
    const round = x => +x.toFixed(9);
    ends[end] = { parent: parentName, how, length: +t.toFixed(5), world: tip.map(x => +x.toFixed(5)), translation: local.map(round) };
    let index = byName.get(end);
    if (index === undefined) {
      index = g.nodes.length; g.nodes.push({ name: end });
      const p = g.nodes[byName.get(parentName)]; (p.children ??= []).push(index);
      skin.joints.push(index); byName.set(end, index); parentOf[index] = byName.get(parentName);
    }
    const node = g.nodes[index];
    if (node.matrix || node.scale) throw new Error('end bone must be TRS without scale');
    node.translation = local.map(round); delete node.rotation;
  };
  {
    const hw = worldOf(byName.get('Head'));
    placeEnd('HeadTop_End', 'Head', norm(dirOf(hw, [0, 1, 0])), new Set(['Head']));
    for (const s of ['Left', 'Right']) {
      const foot = xform(worldOf(byName.get(s + 'Foot')), [0, 0, 0]), toe = xform(worldOf(byName.get(s + 'ToeBase')), [0, 0, 0]);
      const d = sub(toe, foot); d[1] = 0;
      placeEnd(s + 'Toe_End', s + 'ToeBase', norm(d), new Set([s + 'Foot', s + 'ToeBase']));
    }
  }
  // Mixamo hierarchy check, then names.
  for (const [name, j] of byName) {
    const want = PARENT[name], got = parentOf[j] === undefined ? null : g.nodes[parentOf[j]].name;
    if (want !== got) throw new Error(`${name} parent ${got}, Mixamo expects ${want}`);
    const r = g.nodes[j].rotation;
    if (r && (Math.abs(r[0]) + Math.abs(r[1]) + Math.abs(r[2]) > 1e-12)) throw new Error(name + ' rest rotation is not identity');
    delete g.nodes[j].rotation;
    if (g.nodes[j].scale) throw new Error(name + ' carries scale');
  }
  if (skin.joints.length !== 65) throw new Error('expected 65 joints');
  const ibm = new Float32Array(65 * 16);
  skin.joints.forEach((j, k) => ibm.set(invert(worldOf(j)).map(Math.fround), 16 * k));
  for (const j of skin.joints) g.nodes[j].name = PREFIX + g.nodes[j].name;
  skin.skeleton = byName.get('Hips');
  // Normals.
  const { N, welded, fallback } = smoothNormals(P, I);
  // Rebuild accessors / views / buffer.
  const image = g.images?.[0];
  if (g.images?.length !== 1 || image.bufferView === undefined) throw new Error('expected one embedded image');
  const iv = g.bufferViews[image.bufferView], imageBytes = new Uint8Array(bin.subarray(iv.byteOffset ?? 0, (iv.byteOffset ?? 0) + iv.byteLength));
  const bounds = (arr, n) => { const mn = Array(n).fill(Infinity), mx = Array(n).fill(-Infinity); for (let i = 0; i < arr.length; i++) { const a = i % n; mn[a] = Math.min(mn[a], arr[i]); mx[a] = Math.max(mx[a], arr[i]); } return { min: mn, max: mx }; };
  const ct = a => ({ Float32Array: 5126, Uint16Array: 5123, Uint32Array: 5125, Uint8Array: 5121 })[a.constructor.name];
  const parts = [
    { bytes: I, target: 34963, acc: { componentType: ct(I), type: 'SCALAR', count: I.length, ...bounds(I, 1) } },
    { bytes: P, target: 34962, acc: { componentType: 5126, type: 'VEC3', count: P.length / 3, ...bounds(P, 3) } },
    { bytes: N, target: 34962, acc: { componentType: 5126, type: 'VEC3', count: N.length / 3 } },
    { bytes: UV, target: 34962, acc: { componentType: 5126, type: 'VEC2', count: UV.length / 2 } },
    { bytes: J, target: 34962, acc: { componentType: ct(J), type: 'VEC4', count: J.length / 4 } },
    { bytes: W, target: 34962, acc: { componentType: 5126, type: 'VEC4', count: W.length / 4 } },
    { bytes: ibm, acc: { componentType: 5126, type: 'MAT4', count: 65 } },
    { bytes: imageBytes },
  ];
  g.accessors = parts.slice(0, 7).map((p, k) => ({ bufferView: k, ...p.acc }));
  prim.indices = 0;
  prim.attributes = { POSITION: 1, NORMAL: 2, TEXCOORD_0: 3, JOINTS_0: 4, WEIGHTS_0: 5 };
  skin.inverseBindMatrices = 6;
  image.bufferView = 7;
  g.asset = { version: '2.0', generator: `Rokugan Showdown ${TOOL} (from trimesh export)`, extras: { rig: 'mixamo-65' } };
  const ordered = {};
  for (const k of ['asset', 'scene', 'scenes', 'nodes', 'meshes', 'skins', 'materials', 'textures', 'samplers', 'images', 'accessors', 'bufferViews', 'buffers'])
    if (g[k] !== undefined) ordered[k] = g[k];
  for (const k of Object.keys(g)) if (!(k in ordered)) throw new Error('unexpected top-level key ' + k);
  const out = writeGlb(ordered, parts);
  return { out, report: { weights: stats, normals: { welded, fallback }, ends, joints: skin.joints.map(j => g.nodes[j].name) } };
}

// ---------------------------------------------------------------- validation of written bytes
export function validate(outBuf, srcBuf) {
  const { g, bin } = readGlb(outBuf), fail = m => { throw new Error('validation: ' + m); };
  const skin = g.skins[0], prim = g.meshes[0].primitives[0];
  if (skin.joints.length !== 65) fail('joint count');
  const parentOf = []; g.nodes.forEach((n, i) => (n.children ?? []).forEach(c => { parentOf[c] = i; }));
  const names = skin.joints.map(j => g.nodes[j].name);
  if (new Set(names).size !== 65 || !MIXAMO.every(n => names.includes(PREFIX + n))) fail('Mixamo name set');
  for (const j of skin.joints) {
    const want = PARENT[bare(g.nodes[j].name)], p = parentOf[j];
    if ((p === undefined ? null : bare(g.nodes[p].name)) !== want || (p !== undefined && !g.nodes[p].name.startsWith(PREFIX))) fail('parent of ' + g.nodes[j].name);
    if (g.nodes[j].rotation || g.nodes[j].scale || g.nodes[j].matrix) fail('rest transform of ' + g.nodes[j].name);
  }
  if (bare(g.nodes[skin.skeleton].name) !== 'Hips' || !g.scenes[g.scene].nodes.includes(skin.skeleton)) fail('skeleton root');
  const worldOf = i => { let m = I4(); for (let k = i; k !== undefined; k = parentOf[k]) m = mul(compose(g.nodes[k]), m); return m; };
  const IBM = accessor(g, bin, skin.inverseBindMatrices);
  let ibmErr = 0;
  skin.joints.forEach((j, k) => { const m = mul(Array.from(IBM.subarray(16 * k, 16 * k + 16)), worldOf(j)), id = I4(); for (let e = 0; e < 16; e++) ibmErr = Math.max(ibmErr, Math.abs(m[e] - id[e])); });
  if (ibmErr > 1e-6) fail('IBM x world != I: ' + ibmErr);
  const J = accessor(g, bin, prim.attributes.JOINTS_0), W = accessor(g, bin, prim.attributes.WEIGHTS_0);
  let sumErr = 0, minW = 1;
  const endIdx = new Set(END_BONES.map(n => names.indexOf(PREFIX + n)));
  for (let v = 0; v < W.length / 4; v++) {
    let s = 0;
    for (let k = 0; k < 4; k++) {
      const w = W[4 * v + k], j = J[4 * v + k]; s += w;
      if (j >= 65) fail('joint index range');
      if (w > 0) { if (endIdx.has(j)) fail('end bone weighted'); if (k && w < PRUNE) fail('weight below prune floor at ' + v); minW = Math.min(minW, w); if (k && w > W[4 * v + k - 1]) fail('weights not sorted'); }
      else if (w !== 0 || j !== 0) fail('unused slot not zeroed at ' + v);
    }
    sumErr = Math.max(sumErr, Math.abs(s - 1));
  }
  if (sumErr > 1e-6) fail('weight sum ' + sumErr);
  const N = accessor(g, bin, prim.attributes.NORMAL), P = accessor(g, bin, prim.attributes.POSITION), Ix = accessor(g, bin, prim.indices);
  let nErr = 0; for (let i = 0; i < N.length; i += 3) nErr = Math.max(nErr, Math.abs(Math.hypot(N[i], N[i + 1], N[i + 2]) - 1));
  if (nErr > 1e-5) fail('normal length');
  // Outward check: divergence-style test, normals vs. the closed-surface signed volume.
  let vol = 0; for (let t = 0; t < Ix.length; t += 3) { const a = Ix[t] * 3, b = Ix[t + 1] * 3, c = Ix[t + 2] * 3; vol += dot([P[a], P[a + 1], P[a + 2]], cross([P[b], P[b + 1], P[b + 2]], [P[c], P[c + 1], P[c + 2]])) / 6; }
  if (!(vol > 0)) fail('winding is not outward (signed volume ' + vol + ')');
  const src = srcBuf && readGlb(srcBuf);
  if (src) {
    const sp = src.g.meshes[0].primitives[0];
    const same = (a, b) => Buffer.from(a.buffer).equals(Buffer.from(b.buffer));
    if (!same(accessor(src.g, src.bin, sp.attributes.POSITION), P)) fail('POSITION changed');
    if (!same(accessor(src.g, src.bin, sp.attributes.TEXCOORD_0), accessor(g, bin, prim.attributes.TEXCOORD_0))) fail('TEXCOORD_0 changed');
    if (!same(accessor(src.g, src.bin, sp.indices), Ix)) fail('indices changed');
    const img = (gg, bb) => { const v = gg.bufferViews[gg.images[0].bufferView]; return bb.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength); };
    if (!Buffer.from(img(src.g, src.bin)).equals(Buffer.from(img(g, bin)))) fail('texture changed');
  }
  let lo = Infinity, hi = -Infinity; for (let i = 1; i < P.length; i += 3) { lo = Math.min(lo, P[i]); hi = Math.max(hi, P[i]); }
  return { ibmErr, sumErr, minW, nErr, height: hi - lo, volume: vol };
}

// ---------------------------------------------------------------- receipts
const sha256 = b => crypto.createHash('sha256').update(b).digest('hex');
function rewriteJson(file, mutate) {
  const text = fs.readFileSync(file, 'utf8'), eol = text.includes('\r\n') ? '\r\n' : '\n';
  const indent = /\n( +)\S/.exec(text)?.[1] ?? '  ', trailing = /\r?\n$/.test(text) ? eol : '';
  const ser = o => JSON.stringify(o, null, indent).replace(/\n/g, eol) + trailing;
  const data = JSON.parse(text);
  if (ser(data) !== text) throw new Error('refusing to reserialize non-canonical JSON ' + file);
  mutate(data);
  const next = ser(data);
  if (next !== text) fs.writeFileSync(file, next);
  return next !== text;
}
function jsonFiles(dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) jsonFiles(p, out); else if (e.name.endsWith('.json')) out.push(p);
  }
  return out;
}

// ---------------------------------------------------------------- CLI
async function main() {
  const args = process.argv.slice(2), check = args.includes('--check'), ids = args.filter(a => !a.startsWith('--'));
  const rosterFile = path.join(ART, 'roster-receipt.json');
  const roster = JSON.parse(fs.readFileSync(rosterFile, 'utf8'));
  const fighters = roster.fighters.filter(f => !ids.length || ids.includes(f.id));
  if (ids.length && fighters.length !== ids.length) throw new Error('unknown fighter in ' + ids.join(','));
  const changed = new Map(), touched = new Set();
  let failures = 0;
  for (const f of fighters) {
    const file = path.join(ART, f.file), src = fs.readFileSync(file);
    try {
      const { out, report } = convert(src);
      const again = convert(out).out;
      if (!again.equals(out)) throw new Error('conversion is not idempotent');
      const v = validate(out, src);
      const status = out.equals(src) ? 'canonical' : check ? 'NOT CANONICAL' : 'converted';
      if (check && status !== 'canonical') failures++;
      const w = report.weights, e = report.ends;
      console.log(`${f.id.padEnd(9)} ${status.padEnd(13)} sha ${sha256(out).slice(0, 12)} height ${v.height.toFixed(5)} ibmErr ${v.ibmErr.toExponential(1)} sumErr ${v.sumErr.toExponential(1)}` +
        ` | weights: ${w.touched} verts, pruned -${w.pruned} (max ${w.prunedMax.toExponential(1)}), resorted ${w.resorted}, zeroed ${w.zeroed}` +
        ` | ends: HeadTop ${e.HeadTop_End.length}m(${e.HeadTop_End.how}) LToe ${e.LeftToe_End.length}m(${e.LeftToe_End.how}) RToe ${e.RightToe_End.length}m(${e.RightToe_End.how})`);
      if (!check && !out.equals(src)) {
        fs.writeFileSync(file, out); touched.add(file);
        changed.set(f.id, { old: sha256(src), next: sha256(out), report });
      }
    } catch (err) { failures++; console.error(`${f.id}: ${err.message}`); }
  }
  // Receipts and sidecars (receipts must agree with the bytes on disk, also in --check).
  for (const f of fighters) {
    const now = sha256(fs.readFileSync(path.join(ART, f.file)));
    const meshReceipt = path.join(ART, f.id, 'mesh-receipt.json');
    if (check) {
      const m = fs.existsSync(meshReceipt) && JSON.parse(fs.readFileSync(meshReceipt, 'utf8'));
      if (f.glb_sha256 !== now || (m && m.glb_sha256 !== now)) { failures++; console.error(`${f.id}: receipt sha256 does not match ${f.file}`); }
      continue;
    }
    const c = changed.get(f.id); if (!c) continue;
    if (fs.existsSync(meshReceipt) && rewriteJson(meshReceipt, m => {
      m.previous_glb_sha256 ??= m.glb_sha256;
      m.glb_sha256 = c.next;
      m.bones = c.report.joints;
      m.rig_pass = `${TOOL}: Mixamo 65-joint skeleton with literal mixamorig: names; HeadTop_End/LeftToe_End/RightToe_End added on the body surface; identity rest rotations kept; inverse binds recomputed; weights below ${PRUNE} pruned, renormalized, sorted, unused slots zeroed; smooth welded normals added. POSITION, TEXCOORD_0, indices and texture unchanged.`;
    })) touched.add(meshReceipt);
  }
  if (!check && changed.size) {
    if (rewriteJson(rosterFile, r => { for (const f of r.fighters) { const c = changed.get(f.id); if (!c) continue; if (f.glb_sha256 !== c.next) { f.previous_glb_sha256 ??= f.glb_sha256; f.glb_sha256 = c.next; } if (f.armor?.bone) f.armor.bone = PREFIX + bare(f.armor.bone); } })) touched.add(rosterFile);
    // Rebind sidecars fitted to the unchanged geometry of the previous body bytes.
    for (const file of jsonFiles(ART)) {
      if (file === rosterFile || file.endsWith('mesh-receipt.json')) continue;
      let text = fs.readFileSync(file, 'utf8'), next = text;
      for (const { old, next: sha } of changed.values()) next = next.split(old).join(sha);
      if (next !== text) { fs.writeFileSync(file, next); touched.add(file); }
    }
  }
  if (touched.size) console.log(`wrote ${touched.size} files:\n  ` + [...touched].map(p => path.relative(ROOT, p).replaceAll('\\', '/')).sort().join('\n  '));
  if (failures) { console.error(`${failures} failure(s)`); process.exit(1); }
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
