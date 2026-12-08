// probe_rig.mjs — U3c sanity probe: fighter rigs as three's GLTFLoader sees them.
//
// For every roster fighter (art/True3d/roster-receipt.json) plus a synthetic
// 65-bone `mixamorig:` rig, loads the base GLB with three's GLTFLoader in Node,
// runs live-fighter's sizeBindPose (js/live-fighter.js:685-703, copied below)
// and records what the Rust rig must agree with, within tolerance (ADR-012:
// three is a design reference, not a bit-exact oracle): bone names and
// hierarchy, rest and sized bone world positions, sized inverse binds, the
// scale factor, bind-pose bounds, and a few sampled vertices.
//
// GLB directory override (for regenerating against new art):
//   node rust/tools/probe_rig.mjs [glbDir]        or  RIG_GLB_DIR=<dir>
// <glbDir> holds <id>/<id>_base.glb like art/True3d. Each vector records the
// GLB path it was made from (repo-relative when inside the repo) and the
// file's byte length + FNV-1a hash, so the gate reads the same file and
// reports a stale vector clearly.
//
// Also writes the synthetic fixture rust/crates/scene/tests/synthetic-mixamo65.glb.
//
// Run:  node rust/tools/probe_rig.mjs > rust/crates/scene/tests/rig-vectors.jsonl
// Gate: rust/crates/scene/tests/rig_parity.rs

import { registerHooks } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = new URL('../../', import.meta.url);
const ROOT_DIR = fileURLToPath(ROOT);
registerHooks({ resolve(spec, ctx, next) {
  if (spec === 'three') return { url: new URL('vendor/three.module.js', ROOT).href, shortCircuit: true };
  return next(spec, ctx);
} });
globalThis.self = globalThis;
const THREE = await import(new URL('vendor/three.module.js', ROOT).href);
const { GLTFLoader } = await import(new URL('vendor/jsm/loaders/GLTFLoader.js', ROOT).href);
const { standingHeight } = await import(new URL('js/body-scale.js', ROOT).href);

const out = (o) => process.stdout.write(JSON.stringify(o) + '\n');
const f = (x) => { if (!Number.isFinite(x)) throw new Error(`non-finite value ${x}`); return Math.fround(x); };
const v3 = (v) => [f(v.x), f(v.y), f(v.z)];
const fnv = (bytes) => {
  let h = 0x811c9dc5;
  for (const b of bytes) h = Math.imul((h ^ b) >>> 0, 16777619) >>> 0;
  return h;
};
const canonical = (name) => { const m = /^mixamorig\d*:?(.+)$/.exec(name); return m ? m[1] : name; };

// --- live-fighter sizeBindPose, verbatim (js/live-fighter.js:685-703) -------
function sizeBindPose(body, height) {
  const mesh = body.getObjectByName('Body_Base');
  const geometry = mesh.geometry;
  geometry.boundingBox = new THREE.Box3().setFromBufferAttribute(geometry.attributes.position);
  const factor = height / (geometry.boundingBox.max.y - geometry.boundingBox.min.y);
  geometry.scale(factor, factor, factor);
  for (const offsets of geometry.morphAttributes.position ?? []) {
    for (let i = 0; i < offsets.count; i++) {
      offsets.setXYZ(i, offsets.getX(i) * factor, offsets.getY(i) * factor, offsets.getZ(i) * factor);
    }
    offsets.needsUpdate = true;
  }
  geometry.boundingBox.setFromBufferAttribute(geometry.attributes.position);
  for (const bone of mesh.skeleton.bones) bone.position.multiplyScalar(factor);
  body.updateMatrixWorld(true);
  mesh.skeleton.calculateInverses();
  return factor;
}

function parse(bytes) {
  const ab = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'noTex', loadTexture: () => Promise.resolve(null) }));
  return new Promise((ok, err) => loader.parse(ab, '', ok, err));
}

function relPath(abs) {
  const rel = path.relative(ROOT_DIR, abs);
  return (rel.startsWith('..') || path.isAbsolute(rel) ? abs : rel).split(path.sep).join('/');
}

async function probe(id, file, height) {
  const bytes = readFileSync(file);
  const { scene } = await parse(bytes);
  const mesh = scene.getObjectByName('Body_Base');
  if (!mesh?.isSkinnedMesh) throw new Error(`${id}: no skinned Body_Base`);
  const bones = mesh.skeleton.bones;
  const geo = mesh.geometry;
  const pos = geo.attributes.position, sw = geo.attributes.skinWeight, si = geo.attributes.skinIndex;
  scene.updateMatrixWorld(true);
  const restWorld = bones.map((b) => v3(new THREE.Vector3().setFromMatrixPosition(b.matrixWorld)));
  const boundsBefore = new THREE.Box3().setFromBufferAttribute(pos);
  const factor = sizeBindPose(scene, height);
  const bb = geo.boundingBox;
  const n = pos.count;
  const picks = [0, 1, n >> 3, n >> 2, n >> 1, (3 * n) >> 2, n - 2, n - 1];
  const samples = picks.map((v) => ({
    v,
    p: [f(pos.getX(v)), f(pos.getY(v)), f(pos.getZ(v))],
    w: [f(sw.getX(v)), f(sw.getY(v)), f(sw.getZ(v)), f(sw.getW(v))],
    j: [si.getX(v), si.getY(v), si.getZ(v), si.getW(v)],
  }));
  out({
    id, glb: relPath(file), glbBytes: bytes.length, glbFnv: fnv(bytes), height,
    bones: bones.map((b) => ({ name: b.name, canonical: canonical(b.name), parent: b.parent?.isBone ? canonical(b.parent.name) : null })),
    vertexCount: n, indexCount: geo.index ? geo.index.count : n,
    boundsBefore: { min: v3(boundsBefore.min), max: v3(boundsBefore.max) },
    factor, bounds: { min: v3(bb.min), max: v3(bb.max) }, floor: bb.min.y, viewHeight: bb.max.y - bb.min.y,
    restWorld,
    world: bones.map((b) => v3(new THREE.Vector3().setFromMatrixPosition(b.matrixWorld))),
    inverseBind: mesh.skeleton.boneInverses.map((m) => m.elements.map(f)),
    samples,
  });
}

// --- synthetic 65-bone mixamorig rig ----------------------------------------
// A Mixamo-style export: Body_Base skinned mesh + an `Armature` node rotated
// -90 deg about X with scale 0.01 (Z-up centimetre bones), `mixamorig:` names,
// some rotated / scaled bones, joints listed children-first (reverse order),
// an unnamed node and a socket node whose name collides with a bone.
function buildSynthetic() {
  const B = [['Hips', null, [0, 0, 100]], ['Spine', 'Hips', [0, 0, 10]], ['Spine1', 'Spine', [0, 0, 12]],
    ['Spine2', 'Spine1', [0, 0, 12]], ['Neck', 'Spine2', [0, 0, 15]], ['Head', 'Neck', [0, 0, 9]],
    ['HeadTop_End', 'Head', [0, 0, 20]]];
  for (const [s, sx] of [['Left', 1], ['Right', -1]]) {
    B.push([`${s}Shoulder`, 'Spine2', [sx * 6, 0, 12]], [`${s}Arm`, `${s}Shoulder`, [sx * 12, 0, 0]],
      [`${s}ForeArm`, `${s}Arm`, [sx * 26, 0, 0]], [`${s}Hand`, `${s}ForeArm`, [sx * 24, 0, 0]]);
    ['Thumb', 'Index', 'Middle', 'Ring', 'Pinky'].forEach((fg, k) => {
      for (let i = 1; i <= 4; i++) B.push([`${s}Hand${fg}${i}`, i === 1 ? `${s}Hand` : `${s}Hand${fg}${i - 1}`, i === 1 ? [sx * 4, 3 - 1.5 * k, 0] : [sx * 2.5, 0, 0]]);
    });
  }
  for (const [s, sx] of [['Left', 1], ['Right', -1]]) {
    B.push([`${s}UpLeg`, 'Hips', [sx * 9, 0, -5]], [`${s}Leg`, `${s}UpLeg`, [0, 0, -42]], [`${s}Foot`, `${s}Leg`, [0, 0, -40]],
      [`${s}ToeBase`, `${s}Foot`, [0, 8, -8]], [`${s}Toe_End`, `${s}ToeBase`, [0, 6, 0]]);
  }
  if (B.length !== 65) throw new Error(`synthetic bone count ${B.length}`);
  const q = (ax, ang) => { const n = Math.hypot(...ax), s = Math.sin(ang / 2); return [ax[0] / n * s, ax[1] / n * s, ax[2] / n * s, Math.cos(ang / 2)]; };
  const rot = { LeftArm: q([0, 1, 0.3], 0.4), RightArm: q([0, -1, 0.3], 0.4), Head: q([1, 0, 0], -0.2), LeftFoot: q([0, 0, 1], 0.15), Spine1: q([1, 0.2, 0], 0.1) };
  const scl = { Head: [1.1, 1.1, 1.1], LeftHand: [1, 0.9, 1.2] };
  // Node layout: 0 Body_Base, 1 Armature, 2 unnamed group, 3 socket, 4.. bones.
  const nodes = [{ name: 'Body_Base', mesh: 0, skin: 0 },
    { name: 'Armature', rotation: q([1, 0, 0], -Math.PI / 2), scale: [0.01, 0.01, 0.01], children: [2] },
    { translation: [0, 0, 0], children: [4] }, { name: 'mixamorig:LeftHand', translation: [3, 0, 0] }];
  const idx = Object.fromEntries(B.map(([n], i) => [n, 4 + i]));
  B.forEach(([n, , t]) => nodes.push({ name: `mixamorig:${n}`, translation: t, ...(rot[n] ? { rotation: rot[n] } : {}), ...(scl[n] ? { scale: scl[n] } : {}) }));
  B.forEach(([n, p]) => { if (p) (nodes[idx[p]].children ??= []).push(idx[n]); });
  nodes[idx.LeftHand].children.push(3);
  // Rest world matrices via three, to place vertices and author inverse binds.
  const objs = nodes.map((nd) => {
    const o = new THREE.Object3D();
    if (nd.translation) o.position.fromArray(nd.translation);
    if (nd.rotation) o.quaternion.fromArray(nd.rotation);
    if (nd.scale) o.scale.fromArray(nd.scale);
    return o;
  });
  nodes.forEach((nd, i) => (nd.children ?? []).forEach((c) => objs[i].add(objs[c])));
  objs[0].updateMatrixWorld(true); objs[1].updateMatrixWorld(true);
  const joints = B.map(([n]) => idx[n]).reverse(); // children before parents on purpose
  const jointOf = Object.fromEntries(joints.map((node, j) => [node, j]));
  const P = [], N = [], UV = [], J = [], W = [], I = [];
  const offs = [[0.02, 0, 0], [-0.02, 0.01, 0], [0, -0.01, 0.02], [0, 0.015, -0.02]];
  B.forEach(([n, p], b) => {
    const at = new THREE.Vector3().setFromMatrixPosition(objs[idx[n]].matrixWorld);
    const base = P.length / 3;
    offs.forEach((o, k) => {
      P.push(at.x + o[0], at.y + o[1], at.z + o[2]);
      N.push(o[0] + 0.1, o[1] - 0.2 * k, o[2] + 0.3);
      UV.push((b % 8) / 8 + k * 0.01, Math.floor(b / 8) / 9);
      J.push(jointOf[idx[n]], p ? jointOf[idx[p]] : 0, 0, 0);
      const w = b === 7 && k === 0 ? [0, 0, 0, 0] : k === 1 ? [2, 1, 0, 0] : p ? [0.7, 0.3, 0, 0] : [1, 0, 0, 0];
      W.push(...w);
    });
    I.push(base, base + 1, base + 2, base, base + 2, base + 3);
  });
  const ibm = new Float32Array(joints.length * 16);
  joints.forEach((node, j) => ibm.set(objs[node].matrixWorld.clone().invert().elements, j * 16));
  // Pack the BIN chunk.
  const views = [], parts = []; let off = 0;
  const add = (typed) => { const b = new Uint8Array(typed.buffer, typed.byteOffset, typed.byteLength); views.push({ buffer: 0, byteOffset: off, byteLength: b.length }); parts.push(b); off += b.length; const pad = (4 - (off % 4)) % 4; if (pad) { parts.push(new Uint8Array(pad)); off += pad; } return views.length - 1; };
  const pos32 = new Float32Array(P);
  const mins = [0, 1, 2].map((a) => Math.min(...pos32.filter((_, i) => i % 3 === a)));
  const maxs = [0, 1, 2].map((a) => Math.max(...pos32.filter((_, i) => i % 3 === a)));
  const nv = P.length / 3;
  const accessors = [
    { bufferView: add(new Uint32Array(I)), componentType: 5125, count: I.length, type: 'SCALAR' },
    { bufferView: add(pos32), componentType: 5126, count: nv, type: 'VEC3', min: mins, max: maxs },
    { bufferView: add(new Float32Array(N)), componentType: 5126, count: nv, type: 'VEC3' },
    { bufferView: add(new Float32Array(UV)), componentType: 5126, count: nv, type: 'VEC2' },
    { bufferView: add(new Uint16Array(J)), componentType: 5123, count: nv, type: 'VEC4' },
    { bufferView: add(new Float32Array(W)), componentType: 5126, count: nv, type: 'VEC4' },
    { bufferView: add(ibm), componentType: 5126, count: joints.length, type: 'MAT4' },
  ];
  const json = { asset: { version: '2.0', generator: 'probe_rig.mjs synthetic' }, scene: 0, scenes: [{ nodes: [0, 1] }], nodes,
    meshes: [{ name: 'Body_Base', primitives: [{ attributes: { POSITION: 1, NORMAL: 2, TEXCOORD_0: 3, JOINTS_0: 4, WEIGHTS_0: 5 }, indices: 0, mode: 4 }] }],
    skins: [{ name: 'mixamorig', joints, inverseBindMatrices: 6, skeleton: idx.Hips }],
    accessors, bufferViews: views, buffers: [{ byteLength: off }] };
  let js = Buffer.from(JSON.stringify(json));
  js = Buffer.concat([js, Buffer.alloc((4 - (js.length % 4)) % 4, 0x20)]);
  const bin = Buffer.concat(parts.map((p) => Buffer.from(p)));
  const header = Buffer.alloc(12); const ch = (n, t) => { const b = Buffer.alloc(8); b.writeUInt32LE(n, 0); b.writeUInt32LE(t, 4); return b; };
  const total = 12 + 8 + js.length + 8 + bin.length;
  header.writeUInt32LE(0x46546c67, 0); header.writeUInt32LE(2, 4); header.writeUInt32LE(total, 8);
  return Buffer.concat([header, ch(js.length, 0x4e4f534a), js, ch(bin.length, 0x004e4942), bin]);
}

// --- run ---------------------------------------------------------------------
const glbDir = path.resolve(process.argv[2] ?? process.env.RIG_GLB_DIR ?? path.join(ROOT_DIR, 'art/True3d'));
const roster = JSON.parse(readFileSync(new URL('art/True3d/roster-receipt.json', ROOT), 'utf8'));
for (const { id } of roster.fighters) {
  if (!(id in standingHeight)) throw new Error(`no standing height for ${id}`);
  await probe(id, path.join(glbDir, id, `${id}_base.glb`), standingHeight[id]);
}
const synthFile = fileURLToPath(new URL('rust/crates/scene/tests/synthetic-mixamo65.glb', ROOT));
writeFileSync(synthFile, buildSynthetic());
await probe('synthetic-mixamo65', synthFile, 1.75);
