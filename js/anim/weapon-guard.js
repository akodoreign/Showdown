// Keeps a held weapon out of the floor and out of its wielder's own torso and legs.
// Works on the pose vector: when the retargeted weapon line dips under the floor or passes through a body capsule,
// nearby weapon angles (wa / wy) are tried and the pose is re-solved, so both hands stay on the weapon.
import * as THREE from 'three';
import { weaponRotation } from '../fighter-pose.js';

const Y = new THREE.Vector3(0, 1, 0);
const FLOOR = .02;
const HILT = .17;                       // the first 17 cm either side of the grip belong to the hands and hilt
// [from, to, radius at 1.78 m]
const BODY = [['pelvis', 'chest', .15], ['chest', 'neck', .14], ['neck', 'head', .1],
  ['thighR', 'shinR', .075], ['shinR', 'footR', .055], ['thighL', 'shinL', .075], ['shinL', 'footL', .055]];
// candidate corrections, smallest first
const TRIES = [];
for (const wy of [0, 25, -25, 50, -50]) for (const wa of [0, 8, -8, 16, -16, 25, -25, 35, -35, 48, -48, 62, -62]) {
  if (wa || wy) TRIES.push([wa, wy]);
}
TRIES.sort((a, b) => Math.abs(a[0]) + Math.abs(a[1]) * .6 - Math.abs(b[0]) - Math.abs(b[1]) * .6);

const seg = new THREE.Vector3(), rel = new THREE.Vector3(), pt = new THREE.Vector3(), w = new THREE.Vector3();
const hc = new THREE.Vector3();
// centre of the head ball: above the head joint along the neck line
function headCentre(head, neck, k) { return hc.copy(head).sub(neck).normalize().multiplyScalar(.09 * k).add(head); }
function distance(p, a, b) {
  seg.subVectors(b, a); rel.subVectors(p, a);
  const t = THREE.MathUtils.clamp(rel.dot(seg) / Math.max(1e-6, seg.lengthSq()), 0, 1);
  return rel.addScaledVector(seg, -t).length();
}

export class WeaponGuard {
  constructor(item, height, build = 1) {
    const box = new THREE.Box3().setFromObject(item.source);
    this.k = height / 1.78;
    this.girth = Math.max(.9, build);
    this.samples = [];
    for (let t = HILT; t < box.max.y; t += .07) this.samples.push(t);
    this.samples.push(box.max.y);
    for (let t = -HILT; t > box.min.y; t -= .07) this.samples.push(t);
    if (box.min.y < -HILT) this.samples.push(box.min.y);
    this.last = [0, 0];
  }

  cost(pose, p, side, world) {
    const g = pose.grip[side], dir = Y.clone().applyQuaternion(weaponRotation(p));
    let floor = 0, body = 0;
    for (const t of this.samples) {
      pt.copy(g).addScaledVector(dir, t);
      const y = w.copy(pt).applyMatrix4(world).y;
      if (y < FLOOR) floor += FLOOR - y;
      for (const [a, b, r] of BODY) {
        const radius = r * this.k * (a === 'pelvis' || a === 'chest' ? this.girth : 1);
        const d = distance(pt, pose.bones[a].pos, pose.bones[b].pos);
        if (d < radius) body += radius - d;
      }
      const dh = pt.distanceTo(headCentre(pose.bones.head.pos, pose.bones.neck.pos, this.k));
      if (dh < .13 * this.k) body += .13 * this.k - dh;
    }
    return floor * 3 + body;
  }

  // run(p) -> retargeted pose. Returns {p, pose} with the least-changed clear weapon angle (or the best found).
  solve(p, run, side, world) {
    const pose = run(p);
    let best = { p, pose, c: this.cost(pose, p, side, world) };
    if (best.c < 1e-4) { this.last = [0, 0]; return best; }
    // try last frame's correction first (keeps the fix steady from frame to frame)
    const order = this.last[0] || this.last[1] ? [this.last, ...TRIES] : TRIES;
    for (const [da, dy] of order) {
      const q = { ...p, wa: p.wa + da, wy: p.wy + dy };
      const qp = run(q);
      const c = this.cost(qp, q, side, world);
      if (c < 1e-4) { this.last = [da, dy]; return { p: q, pose: qp, c }; }
      if (c < best.c * .7) best = { p: q, pose: qp, c, d: [da, dy] };
    }
    this.last = best.d ?? [0, 0];
    return best;
  }
}

// Final safety on the rendered mesh (after arm smoothing): rotate a weapon or saya about its grip by the smallest angle
// that keeps it above the floor and, when `body` is set, outside the wielder's torso / leg capsules.
const q0 = new THREE.Quaternion(), q1 = new THREE.Quaternion(), ax = new THREE.Vector3(), up = new THREE.Vector3();
const inv = new THREE.Matrix4(), d0 = new THREE.Vector3(), o = new THREE.Vector3();
const ANGLES = [6, 12, 20, 30, 42, 56, 72].map(THREE.MathUtils.degToRad);

export class MeshGuard {
  constructor(source, height, build = 1, hilt = HILT) {
    const box = new THREE.Box3().setFromObject(source);
    this.k = height / 1.78; this.girth = Math.max(.9, build);
    this.ts = [];
    for (let t = hilt; t < box.max.y; t += .07) this.ts.push(t);
    this.ts.push(box.max.y);
    for (let t = -hilt; t > box.min.y; t -= .07) this.ts.push(t);
    if (box.min.y < -hilt) this.ts.push(box.min.y);
  }

  cost(pos, quat, bones, world, body) {
    const dir = d0.copy(Y).applyQuaternion(quat);
    let c = 0;
    for (const t of this.ts) {
      pt.copy(pos).addScaledVector(dir, t);
      const y = w.copy(pt).applyMatrix4(world).y;
      if (y < FLOOR) c += (FLOOR - y) * 3;
      if (!body) continue;
      for (const [a, b, r] of BODY) {
        const radius = r * this.k * (a === 'pelvis' || a === 'chest' ? this.girth : 1);
        const d = distance(pt, bones[a].position, bones[b].position);
        if (d < radius) c += radius - d;
      }
      const dh = pt.distanceTo(headCentre(bones.head.position, bones.neck.position, this.k));
      if (dh < .13 * this.k) c += .13 * this.k - dh;
    }
    return c;
  }

  clear(mesh, bones, world, body) {
    const c0 = this.cost(mesh.position, mesh.quaternion, bones, world, body);
    if (c0 < 1e-4) return false;
    // world up and the weapon line in the mesh's parent (model) space
    inv.copy(world).invert();
    up.set(0, 1, 0).transformDirection(inv);
    o.copy(Y).applyQuaternion(mesh.quaternion);
    const a1 = new THREE.Vector3().crossVectors(o, up), a3 = new THREE.Vector3().crossVectors(o, a1);
    const axes = [a1, up.clone(), a3].filter(v => v.lengthSq() > 1e-6).map(v => v.normalize());
    q0.copy(mesh.quaternion);
    let best = null, bestC = c0;
    for (const angle of ANGLES) {
      for (const axis of axes) for (const s of [1, -1]) {
        q1.setFromAxisAngle(ax.copy(axis), s * angle).multiply(q0);
        const c = this.cost(mesh.position, q1, bones, world, body);
        if (c < bestC - 1e-5) { bestC = c; best = q1.clone(); }
      }
      if (best && bestC < 1e-4) break;
    }
    if (best) mesh.quaternion.copy(best);
    return !!best;
  }
}
