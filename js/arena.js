// Arenas: Hunyuan3D dioramas (generated from SDXL concepts) staged with sky, fog, light and ambient particles.
import * as THREE from 'three';
import { GLTFLoader } from '../vendor/jsm/loaders/GLTFLoader.js';
import { makeBackdrop } from './backdrop.js';

// painted 2.5D stages are the default; ?stage=3d shows the Hunyuan3D dioramas instead
const stageOptions = new URLSearchParams(location.search);
export const STAGE_MODE = stageOptions.get('stage') === '3d' ? '3d' : 'paint';
const useLayers = stageOptions.get('parallax') !== 'depth';

export const ARENAS = [
  { id: 'kaiu_wall', name: 'The Kaiu Wall', sub: 'Crab battlements at dusk', yaw: 90, sky: ['#2a1f3a', '#c4643a'], fog: '#5a3a3a', light: '#ffc89a', amb: 'embers', dark: true, music: 'kaiu_wall' },
  { id: 'kakita_garden', name: 'Kakita Dueling Garden', sub: 'Crane sand and sakura', yaw: 0, sky: ['#7ab0e0', '#ffe3ec'], fog: '#f0d8e4', light: '#fff4ee', amb: 'petals', music: 'kakita_garden' },
  { id: 'dragon_monastery', name: 'Mountain Monastery', sub: 'Dragon terrace above the clouds', yaw: 0, sky: ['#3a6a9a', '#d8e8f0'], fog: '#c8d8e0', light: '#ffffff', amb: 'mist', music: 'dragon_monastery' },
  { id: 'lion_ford', name: 'The Ford Camp', sub: 'Lion war camp on the river', yaw: 0, sky: ['#5a8ac8', '#f8d890'], fog: '#e8d8a8', light: '#fff0cc', amb: 'dust', music: 'lion_ford' },
  { id: 'phoenix_temple', name: 'Temple of the Sacred Flame', sub: 'Phoenix courtyard', yaw: 0, sky: ['#3a1020', '#ff7a30'], fog: '#6a2a20', light: '#ffb070', amb: 'embers', dark: true, music: 'phoenix_temple' },
  { id: 'scorpion_rooftops', name: 'Rooftops of Ryoko Owari', sub: 'Scorpion city by lantern light', yaw: 90, sky: ['#0a0a1e', '#3a1a3a'], fog: '#1a1028', light: '#ff9a7a', amb: 'lanterns', night: true, music: 'scorpion_rooftops' },
  { id: 'unicorn_steppe', name: 'Steppe Camp', sub: 'Unicorn horse lines', yaw: 0, sky: ['#4a8ad0', '#f0e8c0'], fog: '#d8d0a8', light: '#fff8e0', amb: 'grass', music: 'unicorn_steppe' },
  { id: 'river_bridge', name: 'Herb-Village Bridge', sub: 'A wave-woman\'s river', yaw: 0, sky: ['#2a4a3a', '#a8d0a0'], fog: '#90b090', light: '#f0ffe0', amb: 'fireflies', music: 'river_bridge' },
  { id: 'squid_shrine', name: 'The White Squid Shrine', sub: 'Pirate cove islet', yaw: 0, sky: ['#1a3a5a', '#8ac0d8'], fog: '#6a90a8', light: '#e0f0ff', amb: 'spray', music: 'squid_shrine' },
  { id: 'plains_of_thunder', name: 'Plains of Thunder', sub: 'Tainted ruins where the roads end', yaw: 0, sky: ['#120a1a', '#4a2a5a'], fog: '#2a1a30', light: '#c8a0ff', amb: 'jade', night: true, music: 'plains_of_thunder' },
];
export const ARENA_BY_ID = Object.fromEntries(ARENAS.map(a => [a.id, a]));

const PLATFORM = 8.0;     // half-size of the diorama in meters
const gltf = new GLTFLoader();

function skyDome(top, bottom) {
  const geo = new THREE.SphereGeometry(400, 32, 16);
  const mat = new THREE.ShaderMaterial({
    side: THREE.BackSide, depthWrite: false,
    uniforms: { top: { value: new THREE.Color(top) }, bottom: { value: new THREE.Color(bottom) } },
    vertexShader: 'varying vec3 vP; void main(){ vP = normalize(position); gl_Position = projectionMatrix*modelViewMatrix*vec4(position,1.0); }',
    fragmentShader: 'uniform vec3 top; uniform vec3 bottom; varying vec3 vP; void main(){ float h = smoothstep(-0.15, 0.6, vP.y); gl_FragColor = vec4(mix(bottom, top, h), 1.0); }',
  });
  const m = new THREE.Mesh(geo, mat); m.renderOrder = -10; return m;
}

// Keep the fighting lane clear: the dioramas have props (trees, lanterns, horses, rocks) standing on or in front of
// the line the fighters use. Anything nearer the camera than LANE_Z and higher than LANE_Y is discarded, so the
// floor in front stays and the backdrop behind the fighters is untouched.
import { STAGE_DEPTH } from './fighter.js';
const LANE_Z = -STAGE_DEPTH - .9, LANE_Y = 0.12;
function clearLane(root) {
  root.traverse(o => {
    if (!o.isMesh || !o.material) return;
    for (const m of [].concat(o.material)) {
      m.onBeforeCompile = (sh) => {
        sh.vertexShader = 'varying vec3 vLaneW;\n' + sh.vertexShader.replace('#include <project_vertex>',
          '#include <project_vertex>\n  vLaneW = (modelMatrix * vec4(transformed, 1.0)).xyz;');
        sh.fragmentShader = 'varying vec3 vLaneW;\n' + sh.fragmentShader.replace('void main() {',
          `void main() {\n  if (vLaneW.z > ${LANE_Z.toFixed(2)} && vLaneW.y > ${LANE_Y.toFixed(2)}) discard;`);
      };
      m.customProgramCacheKey = () => 'lane';
      m.needsUpdate = true;
    }
    o.castShadow = false;      // cut-away props must not throw shadows onto the lane
  });
}

export class Arena {
  constructor(scene) { this.scene = scene; this.group = new THREE.Group(); scene.add(this.group); this.particles = null; }

  async load(def, onProgress) {
    this.clear();
    this.def = def;
    const sc = this.scene;
    sc.userData.fighterNoon = !!(def.night || def.dark);
    this.painted = false;
    if (STAGE_MODE === 'paint') {
      try {
        onProgress?.(0.2);
        this.backdrop = await makeBackdrop(def.id, '#ffffff', useLayers);
        sc.fog = null;
        this.group.add(this.backdrop);
        this.group.add(new THREE.HemisphereLight(def.sky[0], def.fog, 1.0), new THREE.DirectionalLight(def.light, 1.5));
        this.floorY = 0; this.painted = true;
        this.makeParticles(def.amb);
        return;
      } catch (e) { console.warn('painted stage missing, using the 3D diorama', def.id, e); }
    }
    sc.fog = new THREE.Fog(def.fog, 24, 90);
    this.group.add(skyDome(def.sky[0], def.sky[1]));
    const hemi = new THREE.HemisphereLight(def.sky[0], def.fog, def.night ? 0.7 : 1.1);
    const sun = new THREE.DirectionalLight(def.light, def.night ? 1.3 : 2.2);
    sun.position.set(-6, 14, 10); sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    Object.assign(sun.shadow.camera, { left: -12, right: 12, top: 12, bottom: -12, near: 1, far: 50 });
    sun.shadow.bias = -0.0008;
    this.group.add(hemi, sun);
    // distant ground
    const ground = new THREE.Mesh(new THREE.CircleGeometry(200, 48), new THREE.MeshLambertMaterial({ color: new THREE.Color(def.fog).multiplyScalar(0.55) }));
    ground.rotation.x = -Math.PI / 2; ground.position.y = -9; this.group.add(ground);
    this.floorY = 0;
    try {
      const g = await new Promise((res, rej) => gltf.load(`assets/arenas/${def.id}.glb`, res, (e) => onProgress?.(e.loaded / (e.total || 1)), rej));
      const model = g.scene;
      model.traverse(o => {
        if (o.isMesh) {
          o.castShadow = true; o.receiveShadow = true;
          if (o.material) { o.material.side = THREE.FrontSide; o.material.roughness = 0.85; o.material.metalness = 0; }
        }
      });
      const box = new THREE.Box3().setFromObject(model);
      const size = box.getSize(new THREE.Vector3()), c = box.getCenter(new THREE.Vector3());
      const k = (PLATFORM * 2) / Math.max(size.x, size.z);
      const holder = new THREE.Group();
      model.position.sub(c);
      holder.add(model); holder.scale.setScalar(k); holder.rotation.y = THREE.MathUtils.degToRad(def.yaw);
      this.group.add(holder);
      holder.updateMatrixWorld(true);
      // floor: the most common height of flat, upward-facing surfaces along the fighting line (roof slopes,
      // tree tops and prop sides do not count); ties go to the lower surface
      const ray = new THREE.Raycaster(); const hits = []; const nm = new THREE.Matrix3(); const n = new THREE.Vector3();
      for (let x = -5.5; x <= 5.5; x += 0.5) for (let z = -0.6; z <= 0.6; z += 0.3) {
        ray.set(new THREE.Vector3(x, 50, z), new THREE.Vector3(0, -1, 0));
        for (const h of ray.intersectObject(holder, true)) {
          if (!h.face) continue;
          n.copy(h.face.normal).applyMatrix3(nm.getNormalMatrix(h.object.matrixWorld)).normalize();
          if (n.y > 0.92) hits.push(Math.round(h.point.y * 10) / 10);
        }
      }
      const counts = {}; for (const h of hits) counts[h] = (counts[h] || 0) + 1;
      const floor = +Object.entries(counts).sort((a, b) => b[1] - a[1] || a[0] - b[0])[0]?.[0] || 0;
      holder.position.y = -floor;
      this.model = holder;
      clearLane(holder);
    } catch (e) {
      console.warn('arena GLB missing, using a plain stage', e);
      const stage = new THREE.Mesh(new THREE.BoxGeometry(PLATFORM * 2, 1, PLATFORM * 2), new THREE.MeshLambertMaterial({ color: def.fog }));
      stage.position.y = -0.5; stage.receiveShadow = true; this.group.add(stage);
    }
    this.makeParticles(def.amb);
  }

  makeParticles(kind) {
    const n = { petals: 220, embers: 260, mist: 60, dust: 120, lanterns: 80, grass: 120, fireflies: 90, spray: 180, jade: 140 }[kind] || 100;
    const pos = new Float32Array(n * 3), vel = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) { pos[i * 3] = (Math.random() - 0.5) * 30; pos[i * 3 + 1] = Math.random() * 10; pos[i * 3 + 2] = (Math.random() - 0.5) * 16 - 2; }
    const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    const col = { petals: 0xffb8d0, embers: 0xff8a30, mist: 0xffffff, dust: 0xe8d8a8, lanterns: 0xff6a40, grass: 0xd8e890, fireflies: 0xd8ff80, spray: 0xe8f8ff, jade: 0x50ff9a }[kind];
    const c = document.createElement('canvas'); c.width = c.height = 32; const g = c.getContext('2d');
    const gr = g.createRadialGradient(16, 16, 0, 16, 16, 16); gr.addColorStop(0, 'rgba(255,255,255,1)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.fillRect(0, 0, 32, 32);
    const additive = ['embers', 'lanterns', 'fireflies', 'jade'].includes(kind);
    const mat = new THREE.PointsMaterial({ color: col, size: kind === 'mist' ? 3.5 : kind === 'petals' ? 0.16 : 0.12, map: new THREE.CanvasTexture(c), transparent: true,
      opacity: kind === 'mist' ? 0.18 : 0.9, depthWrite: false, blending: additive ? THREE.AdditiveBlending : THREE.NormalBlending });
    this.particles = new THREE.Points(geo, mat); this.pkind = kind; this.pvel = vel;
    this.group.add(this.particles);
  }

  update(dt, t) {
    if (this.backdrop) {
      const u = this.backdrop.userData.mat.uniforms; u.time.value = t;
      u.flash.value += ((this.dimTo ?? 0) - u.flash.value) * Math.min(1, dt * 10);
    }
    if (!this.particles) return;
    const p = this.particles.geometry.attributes.position; const a = p.array; const k = this.pkind;
    for (let i = 0; i < p.count; i++) {
      const j = i * 3;
      if (k === 'petals') { a[j] += (0.6 + Math.sin(t + i)) * dt; a[j + 1] -= 0.5 * dt; a[j + 2] += Math.cos(t * 0.7 + i) * 0.2 * dt; }
      else if (k === 'embers' || k === 'jade') { a[j + 1] += (0.6 + (i % 5) * 0.15) * dt; a[j] += Math.sin(t * 2 + i) * 0.3 * dt; }
      else if (k === 'spray') { a[j] += 1.5 * dt; a[j + 1] += Math.sin(t * 3 + i) * 0.4 * dt; }
      else if (k === 'fireflies' || k === 'lanterns') { a[j] += Math.sin(t * 0.8 + i) * 0.4 * dt; a[j + 1] += Math.cos(t * 0.6 + i * 1.3) * 0.3 * dt; }
      else { a[j] += 0.4 * dt; a[j + 1] += Math.sin(t + i) * 0.05 * dt; }
      if (a[j + 1] > 11) a[j + 1] = 0; if (a[j + 1] < 0) a[j + 1] = 10;
      if (a[j] > 15) a[j] = -15; if (a[j] < -15) a[j] = 15;
    }
    p.needsUpdate = true;
  }

  clear() {
    this.scene.userData.fighterNoon = false;
    if (this.backdrop) {
      this.backdrop.geometry.dispose();
      const { material } = this.backdrop;
      for (const { value } of Object.values(material.uniforms)) {
        if (value?.isTexture) value.dispose();
      }
      material.dispose();
    }
    this.group.clear(); this.particles = null; this.model = null; this.backdrop = null;
  }
}
