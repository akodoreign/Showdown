// Pre-rendered 3D fighter atlases on billboard planes.
import * as THREE from 'three';
import { AtlasMotion } from './atlas-motion.js';

const loader = new THREE.TextureLoader();

async function applyAtlasFit(dir, texture, fit) {
  const patch = await loader.loadAsync(`${dir}/${fit.page}`);
  try {
    const source = texture.image, canvas = document.createElement('canvas');
    canvas.width = source.width; canvas.height = source.height;
    if (patch.image.width !== canvas.width || patch.image.height !== canvas.height)
      throw new Error(`${dir}/${fit.page}: fit dimensions do not match the atlas page`);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error(`${dir}/${fit.page}: could not composite fit patch`);
    ctx.drawImage(source, 0, 0);
    for (const [x, y, w, h] of fit.rects) {
      ctx.clearRect(x, y, w, h);
      ctx.drawImage(patch.image, x, y, w, h, x, y, w, h);
    }
    texture.image = canvas;
    texture.needsUpdate = true;
  } finally {
    patch.dispose();
  }
}

export async function loadSheet(id, preview = false) {
  let dir = `assets/sprites3d/${id}`;
  let response = await fetch(`${dir}/meta.json`);
  if (preview && response.status === 404) {
    // An original idle render can be shown in select before the complete combat atlas exists.
    dir += '/partial';
    response = await fetch(`${dir}/meta.json`);
  }
  if (!response.ok) throw new Error(`${dir}/meta.json: ${response.status}`);
  const meta = await response.json(), tex = {};
  const frames = Object.entries(meta.frames).filter(([name]) =>
    !preview || ['idle', 'idle2', meta.selectConfirm ?? 'victory'].includes(name) || name.startsWith('idle~'));
  const used = new Set(frames.map(([, frame]) => frame[0]));
  const loadPages = (files, fits) => Promise.all((files ?? []).map(async (file, i) => {
    if (!used.has(i)) return null;
    const t = await loader.loadAsync(`${dir}/${file}`);
    t.name = t.image.src;
    if (fits?.[i]) await applyAtlasFit(dir, t, fits[i]);
    t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4;
    return t;
  }));
  const [pages, bases] = await Promise.all([
    loadPages(meta.pages, meta.hemFit), loadPages(preview ? [] : meta.basePages, meta.baseFit),
  ]);
  for (const [name, [pg, x, y, w, h, ox, oy]] of frames) {
    const [PW, PH] = meta.pageSize[pg];
    const view = src => { const t = src.clone(); t.repeat.set(w / PW, h / PH); t.offset.set(x / PW, 1 - (y + h) / PH); return t; };
    tex[name] = { t: view(pages[pg]), b: bases[pg] ? view(bases[pg]) : null, crop: [ox, oy, w, h] };
  }
  return { meta, tex, dispose() {
    for (const { t, b } of Object.values(tex)) { t.dispose(); b?.dispose(); }
    for (const t of [...pages, ...bases]) t?.dispose();
  } };
}

const pad2 = (i) => String(i).padStart(2, '0');
const GARMENT_GLSL = `
uniform vec4 uOffRep; uniform vec4 uCrop; uniform float uSize;
uniform sampler2D uBase; uniform float uHasBase; uniform float uGarmentStage;
float dh(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float dn(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(dh(i), dh(i + vec2(1, 0)), f.x), mix(dh(i + vec2(0, 1)), dh(i + vec2(1, 1)), f.x), f.y); }
bool removed(float stage, vec2 atlasUv) {
  if (stage < 0.5) return false;
  if (stage > 2.5) return true;
  vec2 uv = (atlasUv - uOffRep.xy) / uOffRep.zw;
  vec2 p = (uCrop.xy + vec2(uv.x, 1.0 - uv.y) * uCrop.zw) / uSize;
  return p.y + (p.x - 0.42) * 0.6 + 0.055 * dn(p * 41.0) > (stage < 1.5 ? 0.78 : 0.57);
}`;
const GARMENT_FRAG = `#include <map_fragment>
  if (uHasBase > 0.5 && removed(uGarmentStage, vMapUv))
    diffuseColor = vec4(diffuse, opacity) * texture2D(uBase, vMapUv);`;
const DAMAGE_GLSL = `${GARMENT_GLSL}
uniform float uDmg; uniform vec2 uTexel; uniform float uHue;
vec3 hueTurn(vec3 c, float a) {          // YIQ hue rotation
  float Y = dot(c, vec3(0.299, 0.587, 0.114)), I = dot(c, vec3(0.596, -0.274, -0.322)), Q = dot(c, vec3(0.211, -0.523, 0.312));
  float ca = cos(a), sa = sin(a); float I2 = I * ca - Q * sa, Q2 = I * sa + Q * ca;
  return vec3(Y + 0.956 * I2 + 0.621 * Q2, Y - 0.272 * I2 - 0.647 * Q2, Y - 1.106 * I2 + 1.703 * Q2);
}
`;
const DAMAGE_FRAG = `${GARMENT_FRAG}
  // alternate palette: clothes, armor and hair turn; skin tones and greys stay
  if (abs(uHue) > 0.001) {
    vec3 c = diffuseColor.rgb;
    float mx = max(c.r, max(c.g, c.b)), mn = min(c.r, min(c.g, c.b)), sat = (mx - mn) / (mx + 1e-4);
    vec4 K = vec4(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    vec4 pp = mix(vec4(c.bg, K.wz), vec4(c.gb, K.xy), step(c.b, c.g));
    vec4 qq = mix(vec4(pp.xyw, c.r), vec4(c.r, pp.yzx), step(pp.x, c.r));
    float h = abs(qq.z + (qq.w - qq.y) / (6.0 * (qq.x - min(qq.w, qq.y)) + 1e-10));
    float skin = step(0.015, h) * step(h, 0.115) * step(0.15, sat) * step(sat, 0.62) * step(0.42, mx);
    float amt = smoothstep(0.08, 0.22, sat) * (1.0 - skin);
    diffuseColor.rgb = mix(c, clamp(hueTurn(c, uHue), 0.0, 1.0), amt);
  }
  if (uDmg > 0.01 && uHasBase < 0.5) {
    // where in the fighter's frame this pixel is (stable across the atlas), for noise that belongs to the body
    vec2 local = (vMapUv - uOffRep.xy) / uOffRep.zw;
    vec2 fp = uCrop.xy + vec2(local.x, 1.0 - local.y) * uCrop.zw;
    float n = dn(fp / 16.0) * 0.6 + dn(fp / 6.0) * 0.4;
    // torn clothes: the silhouette's edge is eaten away, deeper as damage builds
    float r = 3.0 + 14.0 * uDmg;
    vec2 tx = uTexel * r;
    float aMin = min(min(texture2D(map, vMapUv + vec2(tx.x, 0.0)).a, texture2D(map, vMapUv - vec2(tx.x, 0.0)).a),
                     min(texture2D(map, vMapUv + vec2(0.0, tx.y)).a, texture2D(map, vMapUv - vec2(0.0, tx.y)).a));
    if (aMin < 0.5 && n < uDmg * 0.85) discard;
    // torn holes inside the clothes show the lowest layer: cream cloth wraps (sarashi), with a dark torn fringe.
    // never on the head (the top of the figure)
    float fy = fp.y / uSize;
    float hole = dn(fp / 13.0 + 4.2) * 0.7 + dn(fp / 5.0 + 1.3) * 0.3;
    float th = uDmg * 0.62 - 0.12;
    if (fy > 0.47 && aMin > 0.5 && hole < th) {
      float band = 0.86 + 0.14 * smoothstep(0.2, 0.8, abs(sin((fp.y + fp.x * 0.35) * 0.34)));
      vec3 wrap = vec3(0.93, 0.89, 0.80) * band * (0.9 + 0.1 * dn(fp / 3.0));
      diffuseColor.rgb = mix(vec3(0.16, 0.11, 0.09), wrap, smoothstep(th - 0.0, th - 0.06, hole));
    }
    // grime
    diffuseColor.rgb *= 1.0 - uDmg * 0.32 * smoothstep(0.35, 0.85, dn(fp / 28.0 + 3.1));
    // cuts: thin red slashes that appear as damage builds
    float cut = smoothstep(0.93, 1.0, abs(sin((fp.x * 0.55 + fp.y) * 0.11 + dn(fp / 38.0) * 5.0)));
    cut *= step(dn(fp / 46.0 + 9.7), uDmg * 0.75) * step(0.5, diffuseColor.a);
    diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.55, 0.04, 0.04), cut * 0.85);
  }`;

let clothProbe;
function newlyTorn(fr, size, before, after) {
  const grid = 40, [ox, oy, w, h] = fr.crop;
  if (!clothProbe) {
    const c = document.createElement('canvas'); c.width = c.height = grid;
    clothProbe = c.getContext('2d', { willReadFrequently: true });
  }
  const sample = t => {
    const im = t.image;
    clothProbe.clearRect(0, 0, grid, grid);
    clothProbe.drawImage(im, Math.round(t.offset.x * im.width), Math.round((1-t.offset.y-t.repeat.y)*im.height),
      w, h, 0, 0, grid, grid);
    return clothProbe.getImageData(0, 0, grid, grid).data;
  };
  const outfit = sample(fr.t), base = sample(fr.b), points = [];
  const edge = [Infinity, .78, .57, -Infinity];
  for (let y = 0; y < grid; y++) for (let x = 0; x < grid; x++) {
    const i = (y*grid+x)*4;
    if (outfit[i+3] < 192 || (base[i+3] > 128 && Math.max(Math.abs(outfit[i]-base[i]),
      Math.abs(outfit[i+1]-base[i+1]), Math.abs(outfit[i+2]-base[i+2])) < 45)) continue;
    const px = (x+.5)*w/grid, py = (y+.5)*h/grid;
    const seam = (oy+py)/size + ((ox+px)/size-.42)*.6;
    // Choose centers away from the noisy edge; the GPU clips the whole piece to the exact tear.
    if (seam > edge[after] && seam+.055 <= edge[before]) points.push([px,py]);
  }
  return points;
}

export class FighterSprite {
  constructor(fighter, scene, sheet) {
    this.f = fighter;
    const def = fighter.def;
    this.group = new THREE.Group();
    scene.add(this.group);
    this.sheet = sheet;
    this.motion = sheet.meta?.render === 'true3d' ? new AtlasMotion() : null;
    const meta = { size: 512, anchor: [0.42, 0.908], metersPerFrame: 3.4133 };
    const W = meta.metersPerFrame * (def.scale ?? 1);
    this.W = W;
    this.meta0 = meta;
    const geo = new THREE.PlaneGeometry(1, 1);
    this.mat = new THREE.MeshBasicMaterial({ map: sheet.tex.idle.t, transparent: true, alphaTest: 0.08, depthWrite: true, side: THREE.DoubleSide });
    // battle damage (user: clothes tearing, armor bits flying off over the two rounds): torn edges, grime and cuts
    this.u = { uBase: { value: null }, uHasBase: { value: 0 }, uHue: { value: [0, 2.35, -2.2, 1.15][def.palette ?? 0] ?? 0 }, uSize: { value: 512 }, uDmg: { value: 0 }, uOffRep: { value: new THREE.Vector4(0, 0, 1, 1) }, uCrop: { value: new THREE.Vector4(0, 0, 512, 512) },
      uTexel: { value: new THREE.Vector2(1 / 4096, 1 / 4096) } };
    this.u.uGarmentStage = { value: 0 };
    this.garmentStage = 0;
    this.usesGarmentLayers = !!sheet.tex.idle.b;
    this.tornBy = new WeakSet();
    this.mat.onBeforeCompile = (sh) => {
      Object.assign(sh.uniforms, this.u);
      sh.fragmentShader = sh.fragmentShader.replace('void main() {', `${DAMAGE_GLSL}\nvoid main() {`)
        .replace('#include <map_fragment>', DAMAGE_FRAG);
    };
    this.mat.customProgramCacheKey = () => 'fighter-damage';
    this.debris = []; this.scene = scene; this.burstAt = 0;
    this.pivot = new THREE.Group();            // at the feet: facing flip, squash and the lying tilt happen here
    this.group.add(this.pivot);
    this.mesh = new THREE.Mesh(geo, this.mat);
    this.mesh.renderOrder = 2;
    this.pivot.add(this.mesh);
    this.place(this.mesh, null);
    this.cur = null; this.trans = null;
    // after-images
    this.ghosts = [];
    for (let i = 0; i < 4; i++) {
      const gm = new THREE.MeshBasicMaterial({ transparent: true, opacity: 0, depthWrite: false, color: def.color, blending: THREE.AdditiveBlending, side: THREE.DoubleSide });
      const u = { uOffRep: { value: new THREE.Vector4() }, uCrop: { value: new THREE.Vector4() },
        uBase: { value: null }, uHasBase: { value: 0 }, uGarmentStage: { value: 0 }, uSize: this.u.uSize };
      if (this.usesGarmentLayers) gm.onBeforeCompile = shader => {
        Object.assign(shader.uniforms, u);
        shader.fragmentShader = GARMENT_GLSL + shader.fragmentShader.replace('#include <map_fragment>', GARMENT_FRAG);
      };
      const g = new THREE.Mesh(geo, gm); g.renderOrder = 1; scene.add(g); this.ghosts.push({ m: g, u, hist: [] });
    }
    this.trail = [];
    // ground shadow
    const sc = document.createElement('canvas'); sc.width = sc.height = 64;
    const sg = sc.getContext('2d'); const gr = sg.createRadialGradient(32, 32, 2, 32, 32, 30);
    gr.addColorStop(0, 'rgba(0,0,0,0.55)'); gr.addColorStop(1, 'rgba(0,0,0,0)'); sg.fillStyle = gr; sg.fillRect(0, 0, 64, 64);
    this.shadow = new THREE.Mesh(new THREE.PlaneGeometry(1.3, 0.5), new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(sc), transparent: true, depthWrite: false }));
    this.shadow.rotation.x = -Math.PI / 2; this.shadow.renderOrder = 1; scene.add(this.shadow);
    this.update(0);
  }
  setTint(c) { this.tint = c; }
  wearDamage(stage = this.garmentStage + 1, strike) {
    if (!this.usesGarmentLayers || stage <= this.garmentStage || this.garmentStage === 3) return;
    if (strike && this.tornBy.has(strike)) return;
    if (strike) this.tornBy.add(strike);
    const previous = this.garmentStage;
    this.garmentStage = Math.min(3, stage);
    this.u.uGarmentStage.value = this.garmentStage;
    this.burst(4, 1.15, previous);
  }
  update(time) {
    const f = this.f;
    // Older sheets fall back to tipping the hit frame; the 3D atlas resolves the whole fall below.
    const lying = f.frame === 'down';
    const key = lying ? 'hit' : f.frame;
    const tx = this.sheet?.tex;
    const fr = tx && (tx[this.resolve(key, time)] || tx[key] || tx.idle || tx['idle~00']);
    if (fr && this.frameEntry !== fr) {
      const first = !this.mat.map?.isTexture || this.mat.map.image !== fr.t.image;
      this.mat.map = fr.t; if (first) this.mat.needsUpdate = true;
      this.place(this.mesh, fr.crop);
      const S = this.sheet.meta?.size ?? 512, c = fr.crop ?? [0, 0, S, S];
      this.u.uOffRep.value.set(fr.t.offset.x, fr.t.offset.y, fr.t.repeat.x, fr.t.repeat.y);
      this.u.uBase.value = fr.b ?? null; this.u.uHasBase.value = fr.b ? 1 : 0;
      this.u.uCrop.value.set(c[0], c[1], c[2], c[3]); this.u.uSize.value = S;
      const img = fr.t.image; if (img?.width) this.u.uTexel.value.set(1 / img.width, 1 / img.height);
    }
    this.frameEntry = fr;
    // damage builds over the whole match (two rounds): the share of total health lost
    const lost = (f.dmgTaken ?? 0) / (f.maxHp * 1.6);
    this.u.uDmg.value = Math.min(0.9, lost);
    this.updateDebris();
    if (this.motion) this.motion.place(this, fr);
    else {
      const tilt = lying ? Math.min(1, (this.lieT = (this.lieT ?? 0) + 0.12)) : (this.lieT = 0);
      this.pivot.rotation.z = f.facing * 1.42 * tilt;
      this.group.position.set(f.x - f.facing * 0.25 * tilt, f.y + 0.16 * tilt, f.side === 1 ? 0.02 : -0.02);
      this.pivot.scale.x = f.facing;
      const m = f.move;
      this.pivot.scale.y = m && f.state === 'attack' && f.mf > m.startup && f.mf < m.startup + 4 ? 1.04 : 1;
      this.shadow.position.set(f.x + 0.08 * f.facing, 0.02, 0.05);
      const s = Math.max(0.35, 1 - f.y * 0.35);
      this.shadow.scale.set(s, s, 1);
    }
    // hit flash / rage tint / invuln flicker
    const flash = f.flash > 0 ? 1 : 0;
    const rage = f.raging ? 0.25 + 0.15 * Math.sin(time * 18) : 0;
    this.mat.color.setRGB(1 + flash * 2, 1 - rage * 0.6 + flash * 2, 1 - rage * 0.7 + flash * 2);
    // The atlas already has directional shading. Lift only the fighter, in linear light.
    this.mat.color.multiplyScalar(1.35);
    if (this.tint) this.mat.color.multiply(this.tint);
    const shimmer = f.state === 'getup' && Math.floor(this.motion ? f.sf / 2 : time * 30) % 2;
    if (this.motion && shimmer) this.mat.color.multiplyScalar(1.13);
    this.mesh.visible = !f.hidden && (!!this.motion || !shimmer);
    // after-images
    const on = f.afterimage > 0;
    let matrix;
    if (this.motion) { this.mesh.updateWorldMatrix(true, false); matrix = this.mesh.matrixWorld.clone(); }
    for (let i = 0; i < this.ghosts.length; i++) {
      const g = this.ghosts[i];
      g.hist.unshift({ x: f.x, y: f.y, fr, stage: this.garmentStage, sx: f.facing, matrix });
      if (g.hist.length > (i + 1) * 3) g.hist.length = (i + 1) * 3;
      const h = g.hist[g.hist.length - 1];
      g.m.visible = on;
      if (on && h) {
        if (h.matrix) h.matrix.decompose(g.m.position, g.m.quaternion, g.m.scale);
        else { this.place(g.m, h.fr.crop, h.sx); g.m.position.x += h.x; g.m.position.y += h.y; }
        g.m.position.z = -0.05 - i * 0.01;
        const { t, b, crop } = h.fr;
        if (g.m.material.map !== t) { g.m.material.map = t; g.m.material.needsUpdate = true; }
        if (b) {
          g.u.uGarmentStage.value = h.stage; g.u.uBase.value = b; g.u.uHasBase.value = 1;
          g.u.uOffRep.value.set(t.offset.x, t.offset.y, t.repeat.x, t.repeat.y);
          g.u.uCrop.value.fromArray(crop);
        }
        g.m.material.opacity = 0.32 - i * 0.07;
      }
    }
  }
  // pieces of the fighter's own art (cloth, armor) torn off by a hit: small cut-outs of the current frame that tumble
  burst(n = 6, power = 1, previous = 0) {
    const fr = this.frameEntry; if (!fr?.t?.image) return;
    const S = this.sheet.meta?.size ?? 512, W = this.W, A = this.sheet.meta?.anchor ?? this.meta0.anchor;
    const [ox, oy, w, h] = fr.crop ?? [0, 0, S, S];
    const PW = fr.t.image.width, PH = fr.t.image.height;
    const points = fr.b ? newlyTorn(fr, S, previous, this.garmentStage) : null;
    for (let i = 0; i < n; i++) {
      if (points && !points.length) break;
      const pw = Math.min(w, 26 + Math.random()*34), ph = Math.min(h, 22 + Math.random()*30);
      const [cx, cy] = points ? points.splice(Math.floor(Math.random()*points.length), 1)[0] :
        [w*(.2+Math.random()*.6), h*(.15+Math.random()*.65)];
      const lx = Math.max(0, Math.min(w-pw, cx-pw/2)), ly = Math.max(0, Math.min(h-ph, cy-ph/2));
      const t = fr.t.clone();
      t.repeat.set(pw / PW, ph / PH);
      t.offset.set(fr.t.offset.x + lx / PW, fr.t.offset.y + (h - ly - ph) / PH);
      const m = new THREE.Mesh(new THREE.PlaneGeometry(pw / S * W, ph / S * W),
        new THREE.MeshBasicMaterial({ map: t, transparent: true, alphaTest: 0.3, side: THREE.DoubleSide, depthWrite: false }));
      if (fr.b) {
        const stage = this.garmentStage;
        m.material.onBeforeCompile = shader => {
          Object.assign(shader.uniforms, { uBase: { value: fr.b }, uSize: { value: S }, uPrevious: { value: previous },
            uGarmentStage: { value: stage }, uCrop: { value: new THREE.Vector4(ox, oy, w, h) },
            uOffRep: { value: new THREE.Vector4(fr.t.offset.x, fr.t.offset.y, fr.t.repeat.x, fr.t.repeat.y) } });
          shader.fragmentShader = GARMENT_GLSL + '\nuniform float uPrevious;\n' + shader.fragmentShader.replace('#include <map_fragment>', `#include <map_fragment>
            if (!removed(uGarmentStage, vMapUv) || removed(uPrevious, vMapUv)) discard;
            vec4 under = texture2D(uBase, vMapUv);
            if (under.a > 0.5 && distance(sampledDiffuseColor.rgb, under.rgb) < 0.12) discard;`);
        };
      }
      const f = this.f;
      if (fr.b) {
        this.mesh.localToWorld(m.position.set((lx + pw/2)/w - .5, .5 - (ly + ph/2)/h, 0));
        m.rotation.z = this.pivot.rotation.z;
      } else {
        m.position.set(f.x + ((ox + lx + pw/2)/S - A[0])*W*f.facing, f.y + (A[1] - (oy + ly + ph/2)/S)*W, 0);
      }
      m.position.z = .15; m.scale.x = f.facing; m.renderOrder = 3;
      this.scene.add(m);
      const dir = -f.facing;
      this.debris.push({ m, vx: dir * (1.5 + Math.random() * 3) * power, vy: (2 + Math.random() * 3.5) * power,
        spin: (Math.random() - 0.5) * 14, life: 1.4 + Math.random() * 0.6 });
    }
  }
  updateDebris() {
    const dt = 1 / 60;
    for (const d of this.debris) {
      d.vy -= 9.8 * dt; d.m.position.x += d.vx * dt; d.m.position.y = Math.max(0.03, d.m.position.y + d.vy * dt);
      if (d.m.position.y <= 0.03) { d.vx *= 0.85; d.vy = Math.abs(d.vy) * 0.25; d.spin *= 0.7; }
      d.m.rotation.z += d.spin * dt; d.life -= dt;
      d.m.material.opacity = Math.min(1, d.life * 2);
      if (d.life <= 0) { this.scene.remove(d.m); d.m.geometry.dispose(); d.m.material.map.dispose(); d.m.material.dispose(); }
    }
    this.debris = this.debris.filter(d => d.life > 0);
  }

  // size + offset a unit plane so a (cropped) frame sits where it belongs relative to the feet anchor
  place(mesh, crop, facing = 1) {
    const m = this.sheet?.meta?.atlas ? this.sheet.meta : this.meta0, W = this.W, A = m.anchor, S = m.size;
    const [ox, oy, w, h] = crop ?? [0, 0, S, S];
    mesh.scale.set((w / S) * W * facing, (h / S) * W, 1);
    mesh.position.set(((ox + w / 2) / S - A[0]) * W * facing, (A[1] - (oy + h / 2) / S) * W, 0);
  }

  // pick the in-between: idle / walk loops, attack phases timed to the move, quick blends between other keys
  resolve(key, time) {
    const f = this.f, m = this.sheet?.meta, tex = this.sheet?.tex;
    if (!m?.atlas || !tex) return key;
    const N = m.nTrans;
    const tr = (a, b, p) => {
      if (a === b || p <= 0) return a;
      if (p >= 1) return b;
      const t = p * N;
      let left = Math.floor(t), right = left + 1;
      // Some recovered transitions have real intermediate poses but not every tick.
      while (left >= 0 && right <= N) {
        const i = right - t <= t - left ? right++ : left--;
        if (i === 0) return a;
        if (i === N) return b;
        const forward = `${a}>${b}~${i}`, reverse = `${b}>${a}~${N - i}`;
        if (tex[forward]) return forward;
        if (tex[reverse]) return reverse;
      }
      return p < 0.5 ? a : b;
    };
    const directed = this.motion?.sample(f, tr, m.nWalk, pose => !!tex[pose], m.nIdle);
    if (directed != null) {
      this.cur = key; this.trans = null;
      return tex[directed] ? directed : key;
    }
    let out = key;
    if ((f.state === 'idle' || f.state === 'intro') && (key === 'idle' || key === 'idle2')) {
      out = `idle~${pad2(Math.floor(((time * 0.75 + f.side * 0.37) % 1) * m.nIdle))}`;
    } else if (f.state === 'walk' && key.startsWith('walk')) {
      let u = (f.sf / 36) % 1; if (f.intent?.x < 0) u = 1 - u;
      out = `walk~${pad2(Math.floor(u * m.nWalk) % m.nWalk)}`;
    } else if (f.state === 'attack' && f.move) {
      const mv = f.move, mf = f.mf;
      const base = !f.grounded ? 'jump' : (key.startsWith('cr_') || String(mv.name ?? '').startsWith('cr')) ? 'crouch' : 'idle';
      const [Wk, Sk] = mv.frames ?? [key, key];
      const strikeAt = mv.startup - Math.min(3, Math.floor(mv.startup / 3));
      const total = mv.total ?? (mv.startup + mv.active + mv.recovery);
      const rec = Math.max(4, Math.floor((total - mv.startup - mv.active) * 0.6));
      if (key === Wk && Wk !== Sk) out = tr(base, Wk, mf / Math.max(1, strikeAt));
      else if (key === Sk && Wk !== Sk && mf <= mv.startup) out = tr(Wk, Sk, (mf - strikeAt) / Math.max(1, mv.startup - strikeAt));
      else if (key === Sk || key === Wk) {
        if (mf <= mv.startup) out = tr(base, key, mf / Math.max(1, mv.startup));
        else if (mf > total - 5 - rec) out = tr(key, base, (mf - (total - 5 - rec)) / rec);
      }
    } else {
      // any other change of key: a quick blend through the rendered in-betweens
      if (key !== this.cur) this.trans = { a: this.cur ?? key, b: key, t0: time };
      const T = this.trans;
      if (T && T.a !== T.b) { const p = (time - T.t0) / 0.12; out = p < 1 ? tr(T.a, T.b, p) : key; }
    }
    this.cur = key;
    return tex[out] ? out : key;
  }

  dispose() {
    const scene = this.scene;
    for (const { m } of this.debris) { scene.remove(m); m.geometry.dispose(); m.material.map.dispose(); m.material.dispose(); }
    scene.remove(this.group); scene.remove(this.shadow);
    this.mesh.geometry.dispose(); this.mat.dispose();
    this.shadow.geometry.dispose(); this.shadow.material.map.dispose(); this.shadow.material.dispose();
    for (const { m } of this.ghosts) { scene.remove(m); m.material.dispose(); }
  }
}
