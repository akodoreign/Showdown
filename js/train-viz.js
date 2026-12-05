// train-viz.js — training dojo hitbox/hurtbox overlay.
// Draws the game's real collision boxes (fighter.isActive/hitbox + fighter.hurtbox) as
// wireframe rectangles on the fight plane, so the dojo shows exactly what overlap() sees.
import * as THREE from 'three';

const HURT = 0x39d7ff, HIT = 0xff3355;

export class TrainViz {
  constructor(scene) {
    this.lines = [];
    this.group = new THREE.Group();
    this.group.name = 'train-viz';
    scene.add(this.group);
    for (let i = 0; i < 4; i++) {
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(15), 3));
      const mat = new THREE.LineBasicMaterial({ color: i % 2 ? HIT : HURT, depthTest: false, transparent: true, opacity: 0.95, toneMapped: false });
      const line = new THREE.Line(geo, mat);
      line.visible = false;
      line.renderOrder = 999;
      line.frustumCulled = false;
      this.group.add(line);
      this.lines.push(line);
    }
  }
  setBox(line, b, z) {
    if (!b) { line.visible = false; return; }
    const p = line.geometry.attributes.position;
    const pts = [[b.x0, b.y0], [b.x1, b.y0], [b.x1, b.y1], [b.x0, b.y1], [b.x0, b.y0]];
    for (let i = 0; i < 5; i++) p.setXYZ(i, pts[i][0], pts[i][1], z);
    p.needsUpdate = true;
    line.visible = true;
  }
  update(match) {
    const T = match?.train;
    if (!T?.boxes || match.phase !== 'fight') return this.clear();
    match.f.forEach((f, i) => {
      const z = (f.z ?? 0) + 0.02;
      this.setBox(this.lines[i * 2], f.hurtbox(), z);
      this.setBox(this.lines[i * 2 + 1], f.isActive() ? f.hitbox(0) : null, z);
    });
  }
  clear() { for (const l of this.lines) l.visible = false; }
}
