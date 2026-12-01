// Menus pose the same fighter visuals as a match, with a stand-in game and a menu camera.
import * as THREE from 'three';
import { Fighter } from './fighter.js';
import { createFighterVisual, liveMode, loadFighters, selectOutfit } from './live-fighter.js';

const KEEP = 3;   // the two active previews and one recent pick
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
    this.wanted = [null, null];
    this.game = { f: [{ x: -100, def: { id: '' } }, { x: 100, def: { id: '' } }], projectiles: [], time: 0, fx: { dust() {}, aura() {} }, audio: { sfx() {}, voice() {} } };
    this.mode = null;
  }
  get active() { return !!this.mode; }
  key(def) { return def.id + '|' + selectOutfit(def.id, def.costume ?? 'default'); }
  load(def) {
    const key = this.key(def);
    let c = this.cache.get(key);
    if (!c) {
      c = { promise: loadFighters([def], undefined, true).then(v => { c.visuals = v; return v; }), used: 0 };
      this.cache.set(key, c);
    }
    c.used = performance.now();
    return c.promise;
  }
  trim() {
    const inUse = new Set(this.wanted);
    const old = [...this.cache.entries()].filter(([k, c]) => !inUse.has(k) && c.visuals).sort((a, b) => a[1].used - b[1].used);
    while (this.cache.size > KEEP && old.length) { const [k, c] = old.shift(); c.visuals.dispose(); this.cache.delete(k); }
  }
  // put fighter `def` in slot i (0 left, 1 right); views: an already loaded asset set (VS screen) or null to load
  async set(i, def, { state = 'idle', views = null, debounce = false } = {}) {
    if (!def) { this.clear(i); return; }
    let view = views;
    const key = views ? 'match:' + def.id : this.key(def);
    const cur = this.slots[i];
    if (cur && cur.key === key && cur.f.def.palette === def.palette) { this.pose(i, state); this.onChange?.(); return; }
    this.clear(i);
    this.wanted[i] = key;
    const token = this.tokens[i];
    if (!view) {
      if (debounce) {
        await new Promise(resolve => setTimeout(resolve, 90));
        if (token !== this.tokens[i]) return;
      }
      const request = this.load(def);
      try { view = (await request).views[0]; }
      catch (error) {
        if (this.cache.get(key)?.promise === request) this.cache.delete(key);
        console.warn('Could not load fighter preview:', def.id, error);
        if (token === this.tokens[i]) this.onError?.(i);
        return;
      }
      if (token !== this.tokens[i]) { this.trim(); return; }
    }
    if (!view || !this.mode) return;
    const f = new Fighter(def, i + 1, this.game);
    const lf = createFighterVisual(f, this.scene, view);
    // Include the weapon and victory pose; a fighter's face must stay inside its panel when confirmed.
    let height = 1.8, halfWidth = .45;
    if (view.sheet) {
      const { meta, tex } = view.sheet, scale = lf.W / meta.size;
      const ax = meta.anchor[0] * meta.size, ay = meta.anchor[1] * meta.size;
      for (const [k, frame] of Object.entries(tex)) {
        if (!(k.startsWith('idle~') || ['idle','idle2','victory'].includes(k))) continue;
        const [x,y,w] = frame.crop;
        height = Math.max(height, (ay - y) * scale);
        halfWidth = Math.max(halfWidth, (ax - x) * scale, (x + w - ax) * scale);
      }
    }
    this.slots[i] = { lf, f, key, height, halfWidth };
    this.game.f[i] = f;
    this.pose(i, state);
    this.layout();
    this.trim();
    this.onChange?.();
  }
  pose(i, state) {
    const s = this.slots[i]; if (!s) return;
    s.f.state = this.mode === 'select' && state === 'win' && s.lf.sheet?.meta.selectConfirm === 'idle' ? 'idle' : state;
    s.f.sf = 0;
  }
  clear(i) {
    this.tokens[i]++;
    this.wanted[i] = null;
    const s = this.slots[i]; if (!s) return;
    s.lf.dispose(); this.slots[i] = null; this.game.f[i] = { x: i ? 100 : -100, def: { id: '' } }; this.onChange?.();   // a far stand-in, never null (live-fighter reads the opponent)
  }
  clearAll() { this.clear(0); this.clear(1); }
  disposeCache() { this.clearAll(); for (const c of this.cache.values()) c.promise.then(v => v.dispose(), () => {}); this.cache.clear(); }
  start(mode) {
    if (mode !== this.mode) this.clearAll();
    this.mode = mode; this.layout();
    if (!liveMode) return;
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
      const H = innerHeight, W = innerWidth, frac = Math.max(0.06, (T.bottom - T.top) / H);
      const height = Math.max(1.8, ...this.slots.map(s => s?.height ?? 0));
      const halfWidth = Math.max(.45, ...this.slots.map(s => s?.halfWidth ?? 0));
      dist = 1.04 * Math.max(height / (frac * 2 * t), halfWidth * H / (Math.max(1, T.width) * t));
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
