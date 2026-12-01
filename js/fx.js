// Effects: GPU point particles, slash arcs, hit sparks, projectile visuals, pillars, auras, dragon.
import * as THREE from 'three';

const softTex = (() => {
  const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d');
  const gr = g.createRadialGradient(32, 32, 0, 32, 32, 32);
  gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(0.35, 'rgba(255,255,255,0.7)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = gr; g.fillRect(0, 0, 64, 64); return new THREE.CanvasTexture(c);
})();
// impact star: a hot core with eight tapering spikes (hits); streak: a long bright blade-cut line
const starTex = (() => {
  const c = document.createElement('canvas'); c.width = c.height = 128; const g = c.getContext('2d');
  g.translate(64, 64);
  for (let k = 0; k < 8; k++) {
    const len = k % 2 ? 40 : 62, w = k % 2 ? 4 : 7;
    const gr = g.createLinearGradient(0, 0, len, 0); gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.beginPath(); g.moveTo(0, -w); g.lineTo(len, 0); g.lineTo(0, w); g.fill(); g.rotate(Math.PI / 4);
  }
  const gr = g.createRadialGradient(0, 0, 0, 0, 0, 30); gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(0.4, 'rgba(255,255,255,0.6)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = gr; g.fillRect(-32, -32, 64, 64);
  return new THREE.CanvasTexture(c);
})();
const streakTex = (() => {
  const c = document.createElement('canvas'); c.width = 256; c.height = 32; const g = c.getContext('2d');
  const h = g.createLinearGradient(0, 0, 256, 0);
  h.addColorStop(0, 'rgba(255,255,255,0)'); h.addColorStop(0.45, 'rgba(255,255,255,1)'); h.addColorStop(0.55, 'rgba(255,255,255,1)'); h.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = h; g.fillRect(0, 0, 256, 32);
  g.globalCompositeOperation = 'destination-in';
  const v = g.createLinearGradient(0, 0, 0, 32); v.addColorStop(0, 'rgba(0,0,0,0)'); v.addColorStop(0.5, 'rgba(0,0,0,1)'); v.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = v; g.fillRect(0, 0, 256, 32);
  return new THREE.CanvasTexture(c);
})();
// a sweeping blade trail: an arc whose head runs ahead (prog) and whose tail fades behind it
function trailGeo(r0, r1, a0, a1, seg = 48) {
  const pos = [], t = [], idx = [];
  for (let i = 0; i <= seg; i++) {
    const k = i / seg, a = a0 + (a1 - a0) * k;
    pos.push(Math.cos(a) * r0, Math.sin(a) * r0, 0, Math.cos(a) * r1, Math.sin(a) * r1, 0);
    t.push(k, 0, k, 1);
    if (i < seg) { const j = i * 2; idx.push(j, j + 1, j + 2, j + 1, j + 3, j + 2); }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('tr', new THREE.Float32BufferAttribute(t, 2)); g.setIndex(idx); return g;
}
const trailMat = (color) => new THREE.ShaderMaterial({
  uniforms: { color: { value: new THREE.Color().setHex(color, THREE.LinearSRGBColorSpace) }, prog: { value: 0 }, fade: { value: 1 } },
  transparent: true, depthWrite: false, depthTest: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide,
  vertexShader: `attribute vec2 tr; varying vec2 vT; void main(){ vT = tr; gl_Position = projectionMatrix*modelViewMatrix*vec4(position,1.0); }`,
  fragmentShader: `uniform vec3 color; uniform float prog; uniform float fade; varying vec2 vT;
    void main(){
      float d = prog - vT.x; if (d < 0.0) discard;
      float tail = exp(-d * 4.0);
      float edge = smoothstep(0.0, 0.25, vT.y) * (0.35 + 0.65 * smoothstep(0.55, 1.0, vT.y));
      float a = tail * edge * fade;
      vec3 c = mix(color, vec3(1.0), smoothstep(0.75, 1.0, vT.y) * tail);
      gl_FragColor = vec4(c * a * 1.3, a); }`,
});

function glyphTex(ch, color = '#fff', font = '48px serif') {
  const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d');
  g.fillStyle = color; g.font = font; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(ch, 32, 34);
  return new THREE.CanvasTexture(c);
}

class Pool {
  constructor(scene, n, additive, floor = false) {
    this.n = n; this.i = 0; this.floor = floor; this.c = new THREE.Color();
    this.pos = new Float32Array(n * 3); this.col = new Float32Array(n * 3); this.size = new Float32Array(n); this.alpha = new Float32Array(n);
    this.vel = new Float32Array(n * 3); this.life = new Float32Array(n); this.max = new Float32Array(n); this.grav = new Float32Array(n); this.s0 = new Float32Array(n); this.grow = new Float32Array(n);
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(this.pos, 3));
    geo.setAttribute('color', new THREE.BufferAttribute(this.col, 3));
    geo.setAttribute('size', new THREE.BufferAttribute(this.size, 1));
    geo.setAttribute('alpha', new THREE.BufferAttribute(this.alpha, 1));
    const mat = new THREE.ShaderMaterial({
      uniforms: { map: { value: softTex }, scale: { value: 600 } }, transparent: true, depthWrite: false,
      blending: additive ? THREE.AdditiveBlending : THREE.NormalBlending, vertexColors: true,
      vertexShader: `attribute float size; attribute float alpha; varying vec3 vC; varying float vA; uniform float scale;
        void main(){ vC = color; vA = alpha; vec4 mv = modelViewMatrix*vec4(position,1.0); gl_PointSize = size*scale/-mv.z; gl_Position = projectionMatrix*mv; }`,
      fragmentShader: `uniform sampler2D map; varying vec3 vC; varying float vA;
        void main(){ vec4 t = texture2D(map, gl_PointCoord); gl_FragColor = vec4(vC, t.a*vA); if (gl_FragColor.a < 0.01) discard; }`,
    });
    this.points = new THREE.Points(geo, mat); this.points.frustumCulled = false; this.points.renderOrder = 5;
    scene.add(this.points);
  }
  emit(x, y, z, vx, vy, vz, color, size, life, grav = 0, grow = 0) {
    const i = this.i = (this.i + 1) % this.n, j = i * 3;
    this.pos[j] = x; this.pos[j + 1] = y; this.pos[j + 2] = z;
    this.vel[j] = vx; this.vel[j + 1] = vy; this.vel[j + 2] = vz;
    const c = this.c.setHex(color, THREE.LinearSRGBColorSpace); this.col[j] = c.r;   // raw: the shader writes it as is this.col[j + 1] = c.g; this.col[j + 2] = c.b;
    this.size[i] = this.s0[i] = size; this.life[i] = this.max[i] = life; this.grav[i] = grav; this.grow[i] = grow; this.alpha[i] = 1;
  }
  update(dt) {
    for (let i = 0; i < this.n; i++) {
      if (this.life[i] <= 0) { this.alpha[i] = 0; continue; }
      this.life[i] -= dt; const j = i * 3;
      this.vel[j + 1] += this.grav[i] * dt;
      this.pos[j] += this.vel[j] * dt; this.pos[j + 1] += this.vel[j + 1] * dt; this.pos[j + 2] += this.vel[j + 2] * dt;
      if (this.floor && this.grav[i] < -5 && this.pos[j + 1] < 0.02) {   // heavy drops land and stay a moment
        this.pos[j + 1] = 0.02; this.vel[j] = this.vel[j + 1] = this.vel[j + 2] = 0; this.grav[i] = 0;
        this.life[i] = Math.max(this.life[i], 1.2); this.max[i] = Math.max(this.max[i], this.life[i]); this.grow[i] = 0.3;
      }
      const k = Math.max(0, this.life[i] / this.max[i]);
      this.alpha[i] = Math.min(1, k * 1.6); this.size[i] = this.s0[i] * (1 + this.grow[i] * (1 - k));
    }
    const g = this.points.geometry;
    g.attributes.position.needsUpdate = g.attributes.color.needsUpdate = g.attributes.size.needsUpdate = g.attributes.alpha.needsUpdate = true;
  }
}

export class FX {
  constructor(scene) {
    this.scene = scene;
    this.add = new Pool(scene, 3000, true);
    this.norm = new Pool(scene, 2400, false, true);
    this.objs = [];       // timed meshes {mesh, t, max, update}
    this.arcGeo = new THREE.RingGeometry(0.9, 1.25, 40, 1, -Math.PI * 0.45, Math.PI * 0.9);
  }
  timed(mesh, life, update) { this.scene.add(mesh); this.objs.push({ mesh, t: 0, life, update }); return mesh; }
  update(dt) {
    this.add.update(dt); this.norm.update(dt);
    for (let i = this.objs.length - 1; i >= 0; i--) {
      const o = this.objs[i]; o.t += dt;
      o.update?.(o, o.t / o.life);
      if (o.t >= o.life) { this.scene.remove(o.mesh); this.objs.splice(i, 1); o.mesh.traverse?.(c => { if (c.material && c.material !== o.keep) c.material.dispose?.(); }); }
    }
  }
  // ---------- primitives
  sparks(x, y, color = 0xfff0b0, n = 24, speed = 6) {
    for (let k = 0; k < n; k++) {
      const a = Math.random() * Math.PI * 2, s = speed * (0.4 + Math.random());
      this.add.emit(x, y, 0.3, Math.cos(a) * s, Math.sin(a) * s, (Math.random() - 0.5) * 2, k % 3 ? color : 0xffffff, 0.16 + Math.random() * 0.14, 0.22 + Math.random() * 0.3, -8);
    }
    this.add.emit(x, y, 0.3, 0, 0, 0, 0xffffff, 1.8, 0.12, 0, 1.5);
  }
  // Samurai Shodown spray: a fast gout along the cut, heavier drops that land and pool, a fine red mist
  blood(x, y, dir, n = 26) {
    for (let k = 0; k < n; k++) {
      const s = 2.5 + Math.random() * 6.5, up = Math.random() * 1.3 - 0.15;
      const col = k % 4 === 0 ? 0x4a0006 : k % 2 ? 0xb0101a : 0x80060e;
      this.norm.emit(x + (Math.random() - 0.5) * 0.1, y + (Math.random() - 0.5) * 0.15, 0.25, dir * s * (0.45 + Math.random() * 0.8), up * s, (Math.random() - 0.5) * 2,
        col, 0.1 + Math.random() * 0.16, 0.6 + Math.random() * 0.5, -20);
    }
    for (let k = 0; k < n / 4; k++) this.norm.emit(x, y, 0.28, dir * (0.5 + Math.random() * 1.5), Math.random() * 0.8, 0, 0x8a0a12, 0.18 + Math.random() * 0.16, 0.3 + Math.random() * 0.2, -1, 1.2);
  }
  // the moment of contact: a star flash, a white cut line across the body, a fan of hot sparks
  impact(x, y, dir, { color = 0xfff0b0, heavy = false, block = false, cut = true } = {}) {
    const size = block ? 1.3 : heavy ? 2.6 : 1.6, rot = Math.random() * Math.PI;
    const star = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: starTex, color: block ? 0xbfe4ff : 0xffffff, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, depthTest: false, rotation: rot }));
    star.position.set(x, y, 0.6); star.renderOrder = 8;
    this.timed(star, heavy ? 0.26 : 0.18, (o, k) => { const s = size * (0.7 + k * 0.6); o.mesh.scale.set(s, s, 1); o.mesh.material.opacity = 1 - k * k; });
    const glow = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: softTex, color, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, depthTest: false }));
    glow.position.set(x, y, 0.55); glow.renderOrder = 7;
    this.timed(glow, 0.25, (o, k) => { const s = size * 1.4 * (0.6 + k); o.mesh.scale.set(s, s, 1); o.mesh.material.opacity = 0.8 * (1 - k); });
    if (cut && !block) {          // the blade's line across the target
      const len = heavy ? 3.4 : 2.2, a = (dir > 0 ? -1 : 1) * (0.35 + Math.random() * 0.4);
      const mk = (color) => new THREE.Mesh(this.unitPlane ??= new THREE.PlaneGeometry(1, 1), new THREE.MeshBasicMaterial({ fog: false, map: streakTex, color, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, depthTest: false, side: THREE.DoubleSide }));
      const m = mk(0xffffff); m.position.set(x, y, 0.65); m.rotation.z = a; m.renderOrder = 9;
      this.timed(m, heavy ? 0.32 : 0.22, (o, k) => { o.mesh.scale.set(len * Math.min(1, 0.25 + k * 5), (heavy ? 0.16 : 0.1) * (1 - k * 0.8), 1); o.mesh.material.opacity = 1 - k * k; });
      const red = mk(0xff2a20); red.position.set(x, y, 0.62); red.rotation.z = a; red.renderOrder = 8;
      this.timed(red, heavy ? 0.4 : 0.26, (o, k) => { o.mesh.scale.set(len * 0.9 * Math.min(1, 0.2 + k * 4), (heavy ? 0.3 : 0.18) * (1 - k), 1); o.mesh.material.opacity = 0.7 * (1 - k); });
    }
    const n = block ? 22 : heavy ? 46 : 26;
    for (let k = 0; k < n; k++) {
      const a = (Math.random() - 0.5) * (block ? 2.6 : 1.8) + (dir > 0 ? 0 : Math.PI), s = (block ? 5 : 7) * (0.5 + Math.random());
      this.add.emit(x, y, 0.4, Math.cos(a) * s, Math.sin(a) * s + 1, (Math.random() - 0.5) * 2, k % 3 ? color : 0xffffff, 0.14 + Math.random() * 0.12, 0.18 + Math.random() * 0.25, -10);
    }
  }
  dust(x, y, dir) {
    for (let k = 0; k < 10; k++) this.norm.emit(x + (Math.random() - 0.5) * 0.4, y + 0.05, 0.2, dir * Math.random() * 2 + (Math.random() - 0.5), Math.random() * 1.2, (Math.random() - 0.5), 0xc8b8a0, 0.3, 0.5, -1, 1.2);
  }
  aura(f, color, n = 30) {
    for (let k = 0; k < n; k++) {
      const a = Math.random() * Math.PI * 2;
      this.add.emit(f.x + Math.cos(a) * 0.5, f.y + Math.random() * 1.8, 0.2 + Math.sin(a) * 0.3, 0, 1.5 + Math.random() * 2, 0, color, 0.18, 0.6 + Math.random() * 0.4);
    }
  }
  rageFlame(f) {
    this.add.emit(f.x + (Math.random() - 0.5) * 0.7, f.y + Math.random() * 1.6, 0.1, (Math.random() - 0.5) * 0.4, 1.6 + Math.random() * 1.5, 0, Math.random() < 0.5 ? 0xff3a10 : 0xffa020, 0.22, 0.45, 0, 0.8);
  }
  slash(f, color = 0xffffff, big = false, low = false, angle = 0) {
    this.trailGeo ??= trailGeo(0.55, 1.25, Math.PI * 0.62, -Math.PI * 0.42);
    const m = new THREE.Mesh(this.trailGeo, trailMat(color));
    const s = (big ? 1.3 : 1.0) * (f.def.scale ?? 1) * (f.weapon.reach / 1.45 * 0.75 + 0.35);
    m.scale.set(s * f.facing, s * (low ? 0.34 : 1), 1);       // a low cut sweeps flat along the ground, never into it
    m.position.set(f.x + f.facing * 0.2, f.y + (low ? 0.6 : 1.0), 0.45);
    m.rotation.z = angle;
    m.renderOrder = 6;
    const life = big ? 0.26 : 0.18;
    return this.timed(m, life, (o, k) => { const u = o.mesh.material.uniforms; u.prog.value = Math.min(1.6, k * 2.4); u.fade.value = k < 0.6 ? 1 : (1 - k) / 0.4; });
  }
  ring(x, y, color, r = 1.5, life = 0.4) {
    const m = new THREE.Mesh(new THREE.RingGeometry(0.8, 1, 48), new THREE.MeshBasicMaterial({ fog: false, color, transparent: true, blending: THREE.AdditiveBlending, side: THREE.DoubleSide, depthWrite: false }));
    m.position.set(x, y, 0.5);
    return this.timed(m, life, (o, k) => { const s = 0.2 + k * r; o.mesh.scale.set(s, s, 1); o.mesh.material.opacity = 1 - k; });
  }
  quake(x, color) {
    for (let k = 0; k < 40; k++) this.norm.emit(x + (Math.random() - 0.5) * 2.5, 0.1, 0.2, (Math.random() - 0.5) * 6, 3 + Math.random() * 5, (Math.random() - 0.5) * 2, color ?? 0x9a8a70, 0.14, 0.7, -20);
    this.ring(x, 0.1, 0xffe0b0, 3, 0.35);
  }
  breath(f, b) {
    const hx = f.x + f.facing * 0.35, hy = f.y + 1.45 * (f.def.scale ?? 1);
    for (let k = 0; k < 10; k++) {
      const s = 6 + Math.random() * 6;
      this.add.emit(hx, hy, 0.3, f.facing * s, (Math.random() - 0.5) * 2.2, (Math.random() - 0.5), Math.random() < 0.4 ? 0xffe070 : b.color, 0.3, b.range / s, 1, 2.5);
    }
    if (b.dragon && !this._dragonT) this.dragon(f);
  }
  dragon(f) {
    // a flying ink-dragon made of segments sweeping across the stage
    this._dragonT = true;
    const g = new THREE.Group(); const segs = [];
    const mat = new THREE.MeshBasicMaterial({ fog: false, color: 0x2a70e0, transparent: true, opacity: 0.9 });
    for (let i = 0; i < 18; i++) { const s = new THREE.Mesh(new THREE.SphereGeometry(0.38 - i * 0.015, 10, 8), mat); g.add(s); segs.push(s); }
    const head = new THREE.Mesh(new THREE.ConeGeometry(0.42, 1.1, 8), new THREE.MeshBasicMaterial({ fog: false, color: 0x3a90ff }));
    head.rotation.z = -Math.PI / 2 * f.facing; g.add(head);
    const x0 = f.x, dir = f.facing;
    this.timed(g, 1.4, (o, k) => {
      for (let i = 0; i < segs.length; i++) {
        const t = k * 1.4 - i * 0.03;
        segs[i].position.set(x0 + dir * (t * 9), 1.4 + Math.sin(t * 9) * 0.7, 0.3 + Math.cos(t * 7) * 0.3);
      }
      head.position.copy(segs[0].position).add(new THREE.Vector3(dir * 0.6, 0, 0));
      mat.opacity = k > 0.8 ? (1 - k) * 4.5 : 0.9;
      if (k >= 0.99) this._dragonT = false;
    });
  }
  notes(f) {
    for (let k = 0; k < 8; k++) {
      const m = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: glyphTex(k % 2 ? '♪' : '♫', '#ffe066'), transparent: true, depthWrite: false }));
      m.scale.set(0.5, 0.5, 1); const a = k / 8 * Math.PI * 2;
      m.position.set(f.x, f.y + 1.2, 0.4);
      this.timed(m, 1.2, (o, t) => { o.mesh.position.set(f.x + Math.cos(a) * t * 1.8, f.y + 1.2 + Math.sin(a) * t * 1.8 + t, 0.4); o.mesh.material.opacity = 1 - t; });
    }
  }

  // ---------- projectile visuals
  projectileMesh(kind, color, size) {
    const g = new THREE.Group();
    const add = (geo, c, opts = {}) => { const m = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ fog: false, color: c, transparent: true, ...opts })); g.add(m); return m; };
    // a coloured aura (normal blend: it stays its colour on white sand and snow) around a small additive hot core
    const glow = (c, s) => {
      const sp = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: softTex, color: c, transparent: true, depthWrite: false, opacity: 0.6 })); sp.scale.set(s, s, 1); g.add(sp);
      const core = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: softTex, color: c, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false })); core.scale.set(s * 0.4, s * 0.4, 1); g.add(core);
      return sp;
    };
    switch (kind) {
      case 'spear': add(new THREE.CylinderGeometry(0.02, 0.02, 2.0, 6), 0x4a1a12).rotation.z = Math.PI / 2;
        add(new THREE.ConeGeometry(0.05, 0.35, 6), 0xdfe6ee).rotation.z = -Math.PI / 2; g.children[1].position.x = 1.15; glow(0xaad8ff, 0.8).position.x = 1.1; break;
      case 'tanto': case 'arrow': {
        add(new THREE.CylinderGeometry(0.012, 0.012, kind === 'arrow' ? 0.9 : 0.4, 5), kind === 'arrow' ? 0x8a6a3a : 0x222222).rotation.z = Math.PI / 2;
        const tip = add(new THREE.ConeGeometry(0.03, 0.14, 5), 0xe8eef4); tip.rotation.z = -Math.PI / 2; tip.position.x = kind === 'arrow' ? 0.5 : 0.25;
        glow(0xffffff, 0.5); break;
      }
      case 'shuriken': { const s = add(new THREE.CylinderGeometry(0.12, 0.12, 0.01, 4), 0xcfd4da); s.rotation.x = Math.PI / 2; glow(0xffffff, 0.35); g.userData.spin = 30; break; }
      case 'coin': { const s = add(new THREE.CylinderGeometry(0.09, 0.09, 0.02, 14), 0xffd34a); s.rotation.x = Math.PI / 2; glow(0xffe680, 0.6); g.userData.spin = 18; break; }
      case 'fire': glow(0xff4a10, size * 3.2); glow(0xffd060, size * 1.6); add(new THREE.SphereGeometry(size * 0.45, 12, 8), 0xfff0b0); g.userData.trail = 0xff6a1a; break;
      case 'void': glow(color, size * 3); add(new THREE.SphereGeometry(size * 0.4, 14, 10), 0xffffff);
        for (let i = 0; i < 3; i++) { const r = add(new THREE.TorusGeometry(size * (0.6 + i * 0.25), 0.03, 6, 32), color, { blending: THREE.AdditiveBlending }); r.rotation.y = i; }
        g.userData.spin = 6; g.userData.trail = color; break;
      case 'wave': case 'quake': case 'tide': {
        const m = add(new THREE.SphereGeometry(size, 16, 8, 0, Math.PI * 2, 0, Math.PI / 2), color, { opacity: 0.5, depthWrite: false });
        m.scale.set(1.0, kind === 'tide' ? 1.6 : 1.0, 0.6); g.userData.trail = color; g.userData.ground = true;
        const lip = add(new THREE.RingGeometry(size * 0.86, size * 1.02, 32, 1, 0, Math.PI), 0xffffff, { opacity: 0.85, blending: THREE.AdditiveBlending, side: THREE.DoubleSide, depthWrite: false });
        lip.scale.set(1.0, kind === 'tide' ? 1.6 : 1.0, 1); lip.position.z = 0.36 * size;   // a foam lip along the crest
        break;
      }
      case 'crescent': { const m = add(new THREE.RingGeometry(size * 0.6, size, 32, 1, -Math.PI / 2, Math.PI), color, { blending: THREE.AdditiveBlending, side: THREE.DoubleSide }); glow(color, size * 2); break; }
      case 'powder': glow(color, size * 3); g.userData.trail = color; g.userData.cloud = true; break;
      case 'net': { const m = add(new THREE.PlaneGeometry(size * 1.3, size * 1.3, 4, 4), color, { wireframe: true, side: THREE.DoubleSide }); m.rotation.y = Math.PI / 2; g.userData.spin = 4; break; }
      case 'raven': {
        add(new THREE.ConeGeometry(0.12, 0.5, 6), 0x18203a).rotation.z = -Math.PI / 2;
        const w1 = add(new THREE.PlaneGeometry(0.25, 0.7), 0x2a3a6a, { side: THREE.DoubleSide }); w1.position.set(-0.05, 0, 0.3); w1.rotation.x = Math.PI / 2;
        const w2 = w1.clone(); w2.position.z = -0.3; g.add(w2); g.userData.flap = [w1, w2]; glow(0x4a6aff, 1.0); break;
      }
      case 'blood': glow(0xc0101a, size * 2.4); add(new THREE.SphereGeometry(size * 0.4, 10, 8), 0x5a0008); g.userData.trail = 0x9a0a10; break;
      case 'pouch': add(new THREE.SphereGeometry(0.12, 8, 6), 0x7a5a30); glow(color, 0.5); break;
      case 'notes': for (let i = 0; i < 4; i++) { const s = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: glyphTex(i % 2 ? '♪' : '♫', '#ffe066'), transparent: true })); s.scale.set(0.6, 0.6, 1); s.position.set(0, (i - 1.5) * 0.45, 0); g.add(s); } glow(0xffe066, 2.2); g.userData.spin = 0; break;
      default: glow(color, size * 2);
    }
    g.renderOrder = 6;
    this.scene.add(g);
    return g;
  }
  // every projectile reads at fight distance: a pulsing halo in its colour and a motion streak behind it; ground
  // waves get a spraying crest, quakes throw rocks (see projTrail)
  dressProjectile(g, kind, color = 0xffffff, size = 0.3) {
    const thin = ['spear', 'tanto', 'arrow', 'shuriken'].includes(kind);
    const hc = thin ? 0xcfe6ff : color;
    const halo = new THREE.Sprite(new THREE.SpriteMaterial({ fog: false, map: softTex, color: hc, transparent: true, depthWrite: false, opacity: thin ? 0.35 : 0.45 }));
    const hs = thin ? 0.6 : Math.min(1.2, Math.max(0.6, size * 2));
    halo.scale.set(hs, hs, 1); halo.renderOrder = 5; g.add(halo);
    const len = thin ? 1.6 : 1.2 + size * 1.6;
    const streak = new THREE.Mesh(this.unitPlane ??= new THREE.PlaneGeometry(1, 1), new THREE.MeshBasicMaterial({ fog: false, map: streakTex, color: hc, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, side: THREE.DoubleSide, opacity: 0.75 }));
    streak.scale.set(len, thin ? 0.12 : Math.max(0.18, size * 0.7), 1); streak.position.x = -len * 0.42; streak.renderOrder = 5;
    if (!['wave', 'quake', 'tide', 'net', 'powder', 'notes'].includes(kind)) g.add(streak);
    g.userData.halo = halo; g.userData.streak = streak; g.userData.hs = hs; g.userData.kind = kind;
  }
  projTrail(p) {
    const u = p.mesh.userData;
    if (u.halo) u.halo.scale.setScalar(u.hs * (1 + 0.15 * Math.sin(performance.now() / 45)));
    const back = -Math.sign(p.vx);
    if (u.kind === 'wave' || u.kind === 'tide') for (let k = 0; k < 4; k++) {      // the crest sprays up and back
      const h = Math.random() * p.size * (u.kind === 'tide' ? 2.2 : 1.6);
      this.add.emit(p.x + (Math.random() - 0.3) * p.size, h, 0.35, back * (1 + Math.random() * 2), 2 + Math.random() * 3, (Math.random() - 0.5), k % 2 ? 0xffffff : p.color, 0.18 + Math.random() * 0.18, 0.45, -9);
    }
    if (u.kind === 'quake') for (let k = 0; k < 3; k++) {
      this.norm.emit(p.x + (Math.random() - 0.5) * p.size, 0.05, 0.3, (Math.random() - 0.5) * 3, 3 + Math.random() * 4, (Math.random() - 0.5), k % 2 ? 0x5a4a3a : 0x9a7a5a, 0.1 + Math.random() * 0.12, 0.7, -22);
      if (k === 0) this.norm.emit(p.x, 0.1, 0.3, back * 0.6, 0.6, 0, 0xb8a890, 0.5, 0.6, 0, 1.5);
    }
    if (u.kind === 'powder') this.norm.emit(p.x, p.y, 0.3, (Math.random() - 0.5) * 2, (Math.random() - 0.5) * 2, 0, p.color, 0.8, 0.7, 0, 1.4);
    if (u.spin) p.mesh.rotation.z += u.spin / 60 * (p.vx > 0 ? -1 : 1);
    if (u.flap) { const a = Math.sin(performance.now() / 60) * 0.8; u.flap[0].rotation.y = a; u.flap[1].rotation.y = -a; }
    if (u.trail) this.add.emit(p.x - Math.sign(p.vx) * 0.2, p.y + (Math.random() - 0.5) * 0.3, 0.3, -p.vx * 8, (Math.random()) * 1.5, 0, u.trail, p.size * (u.ground ? 1.4 : 0.9), 0.35, 0, 0.6);
    if (u.cloud) this.norm.emit(p.x, p.y, 0.3, (Math.random() - 0.5), (Math.random() - 0.5), 0, p.color, 0.6, 0.6, 0, 1.2);
  }
  pillarMesh(x, kind, color) {
    const g = new THREE.Group();
    if (kind === 'jade') {
      for (let i = 0; i < 5; i++) {
        const c = new THREE.Mesh(new THREE.OctahedronGeometry(0.25, 0), new THREE.MeshBasicMaterial({ fog: false, color, transparent: true, opacity: 0.85 }));
        c.scale.set(0.8, 3 + Math.random() * 2, 0.8); c.position.set((Math.random() - 0.5) * 0.6, 0, (Math.random() - 0.5) * 0.4); g.add(c);
      }
    } else {
      for (let i = 0; i < 7; i++) {
        const c = new THREE.Mesh(new THREE.ConeGeometry(0.14, 1.6 + Math.random(), 5), new THREE.MeshBasicMaterial({ fog: false, color, transparent: true, opacity: 0.85 }));
        c.position.set((Math.random() - 0.5) * 0.8, 0, (Math.random() - 0.5) * 0.4); g.add(c);
      }
    }
    g.position.set(x, -2, 0.1);
    return this.timed(g, 0.9, (o, k) => {
      const up = k < 0.25 ? k / 0.25 : k > 0.75 ? (1 - k) / 0.25 : 1;
      o.mesh.position.y = -2.2 + up * 2.2;
      o.mesh.children.forEach(c => { c.material.opacity = 0.85 * up; });
    });
  }
  warn(x, color) {
    const m = new THREE.Mesh(new THREE.RingGeometry(0.2, 0.55, 24), new THREE.MeshBasicMaterial({ fog: false, color, transparent: true, side: THREE.DoubleSide, blending: THREE.AdditiveBlending, depthWrite: false }));
    m.rotation.x = -Math.PI / 2; m.position.set(x, 0.04, 0.1);
    return this.timed(m, 0.4, (o, k) => { o.mesh.material.opacity = 0.5 + 0.5 * Math.sin(k * 30); });
  }
  dropWeapon(x, kind) {
    const m = new THREE.Mesh(new THREE.BoxGeometry(0.05, kind === 'yari' ? 2 : 1.1, 0.02), new THREE.MeshBasicMaterial({ fog: false, color: 0xd8dee6 }));
    m.position.set(x, 0.5, 0.2); m.rotation.z = 0.2;
    this.scene.add(m); return m;
  }
}
