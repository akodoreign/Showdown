// Menu showcase: the user's live 3D fighters (LiveFighter + their outfit system, unchanged) posed on the title screen,
// in character select and on the VS screen. A light stand-in game drives each fighter's state; the showcase owns the
// camera while no match runs. Loaded fighters are cached (a few at a time) so moving the select cursor is quick.
import * as THREE from 'three';
import { Fighter } from './fighter.js';
import { LiveFighter, loadFighters, selectOutfit } from './live-fighter.js';

const KEEP = 6;   // cached fighter asset sets
// per screen: camera distance (fighter size), where the fighters stand (screen x, -1..1), vertical lens shift
// (+ lifts the fighters, - drops them; the view is shifted, never zoomed)
const FRAME = {
  title:  { dist: 5.6, ndc: 0.64, shift: -0.15 },
  select: { dist: 8.0, ndc: 0.6, shift: 0.26 },
  vs:     { dist: 4.6, ndc: 0.5, shift: -0.08 },
  ending: { dist: 4.2, ndc: 0.42, shift: -0.06 },
};

export class Showcase {
  constructor(scene, camera) {
    this.scene = scene; this.camera = camera;
    this.cache = new Map();          // key -> {promise, visuals, used}
    this.slots = [null, null];       // {lf, f, key, token}
    this.tokens = [0, 0];
    this.game = { f: [{ x: -100, def: { id: '' } }, { x: 100, def: { id: '' } }], projectiles: [], time: 0, fx: { dust() {}, aura() {} }, audio: { sfx() {}, voice() {} } };
    this.mode = null;
  }
  get active() { return !!this.mode; }
  key(def) { return def.id + '|' + selectOutfit(def.id, def.costume ?? 'default'); }
  load(def) {
    const key = this.key(def);
    let c = this.cache.get(key);
    if (!c) {
      c = { promise: loadFighters([{ ...def, costume: selectOutfit(def.id, def.costume ?? 'default') }]).then(v => { c.visuals = v; return v; }), used: 0 };
      this.cache.set(key, c);
    }
    c.used = performance.now();
    return c.promise;
  }
  trim() {
    const inUse = new Set(this.slots.filter(Boolean).map(s => s.key));
    const old = [...this.cache.entries()].filter(([k, c]) => !inUse.has(k) && c.visuals).sort((a, b) => a[1].used - b[1].used);
    while (this.cache.size > KEEP && old.length) { const [k, c] = old.shift(); c.visuals.dispose(); this.cache.delete(k); }
  }
  // put fighter `def` in slot i (0 left, 1 right); views: an already loaded asset set (VS screen) or null to load
  async set(i, def, { state = 'idle', views = null } = {}) {
    const token = ++this.tokens[i];
    if (!def) { this.clear(i); return; }
    let view = views;
    const key = views ? 'match:' + def.id : this.key(def);
    const cur = this.slots[i];
    if (cur && cur.key === key && cur.f.def.palette === def.palette) { this.pose(i, state); return; }
    if (!view) {
      try { view = (await this.load(def))?.views[0]; } catch { view = null; }
      if (token !== this.tokens[i]) return;
    }
    this.clear(i);
    if (!view || !this.mode) return;
    const f = new Fighter(def, i + 1, this.game);
    const lf = new LiveFighter(f, this.scene, view);
    this.slots[i] = { lf, f, key };
    this.game.f[i] = f;
    this.pose(i, state);
    this.layout();
    this.trim();
    this.onChange?.();
  }
  pose(i, state) { const s = this.slots[i]; if (s) { s.f.state = state; s.f.sf = 0; } }
  clear(i) {
    const s = this.slots[i]; if (!s) return;
    s.lf.dispose(); this.slots[i] = null; this.game.f[i] = { x: i ? 100 : -100, def: { id: '' } }; this.onChange?.();   // a far stand-in, never null (live-fighter reads the opponent)
  }
  clearAll() { this.tokens = this.tokens.map(t => t + 1); this.clear(0); this.clear(1); }
  disposeCache() { this.clearAll(); for (const c of this.cache.values()) c.visuals?.dispose(); this.cache.clear(); }
  start(mode) {
    this.mode = mode; this.layout();
    if (!this.lights) {
      const key = new THREE.DirectionalLight(0xfff4e8, 1.3); key.position.set(1.5, 3, 6);
      const fill = new THREE.HemisphereLight(0xdfe6ff, 0x3a2a30, 0.7);
      this.lights = new THREE.Group(); this.lights.add(key, key.target, fill);
    }
    if (mode === 'select') this.scene.add(this.lights); else this.scene.remove(this.lights);
  }
  stop() { this.mode = null; this.clearAll(); this.camera.clearViewOffset(); if (this.lights) this.scene.remove(this.lights); }
  setTarget(t) { this.target = t; this.layout(); }
  has(i) { return !!this.slots[i]; }

  // fighters stand where the screen wants them: under the select panels, either side of the title menu, VS halves
  layout() {
    const F = FRAME[this.mode] ?? FRAME.title;
    const cam = this.camera, t = Math.tan(THREE.MathUtils.degToRad(cam.fov / 2));
    let dist = F.dist, ndcX = [-F.ndc, F.ndc];
    this.shift = F.shift;
    // character select: the page tells us where each fighter should stand (a screen box above the info text), and
    // the camera distance and lens shift are solved so a ~1.8 m fighter fills it head to feet
    const T = this.mode === 'select' && this.target;
    if (T) {
      const H = innerHeight, W = innerWidth, frac = Math.max(0.2, (T.bottom - T.top) / H);
      dist = 1.8 / (frac * 2 * t);
      const feet = 1 - 2 * T.bottom / H, aim = 0.95;
      this.shift = (feet - (0 - aim) / (dist * t)) / 2;
      ndcX = T.cx.map(x => 2 * x / W - 1);
    }
    const half = t * dist * cam.aspect;
    this.slots.forEach((s, i) => {
      if (!s) return;
      const solo = this.mode === 'ending';
      s.f.x = solo ? -F.ndc * half : ndcX[i] * half; s.f.y = 0; s.f.facing = i ? -1 : 1;
    });
    // a far stand-in opponent keeps pole-weapon guards relaxed (live-fighter reads game.f[other])
    for (let i = 0; i < 2; i++) if (!this.game.f[i]) this.game.f[i] = { x: (i ? 100 : -100), def: { id: '' } };
    this.dist = dist;
  }
  update(dt, t) {
    if (!this.mode) return;
    this.game.time = t;
    for (const s of this.slots) {
      if (!s) continue;
      s.f.sf++;
      s.f.frame = s.f.pickFrame();
      s.lf.update(t);
    }
    // the camera: level, the fighters' feet low in the frame (lens shift keeps them full size)
    const cam = this.camera, aim = 0.95;
    cam.position.set(0, aim, this.dist ?? 7.4); cam.lookAt(0, aim, 0);
    if (cam.aspect !== this.aspect) { this.aspect = cam.aspect; this.layout(); }
    const shift = this.shift ?? (FRAME[this.mode] ?? FRAME.title).shift;
    const v = cam.view, asp = cam.aspect;
    if (!v || !v.enabled || Math.abs(v.offsetY - shift) > 1e-4 || Math.abs(v.fullWidth - asp) > 1e-4) cam.setViewOffset(asp, 1, 0, shift, asp, 1);
  }
}
