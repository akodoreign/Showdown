// Painted 2.5D stage backdrop (tools/gen_backdrops.py): one wide painting framed from a reference camera, plus a
// depth map calibrated to the game's floor plane. Every pixel casts a ray from the live camera and finds where it
// meets the painting's depth (a few fixed-point steps), so the painted ground stays locked under the fighters while
// the far scenery scrolls slower: layered 2D-stage parallax from a single image.
import * as THREE from 'three';
import { KAIU_SIEGE } from './kaiu-siege.js';

// keep in sync with REF / K_INV in tools/gen_backdrops.py
export const REF = { x: 0, y: 1.7, z: 9.0, tx: 1.32, top: 0.57, bot: -0.53 };
const K_INV = 2.0;
// Far scenery is folded toward one layer: depth beyond DF metres (in front of the reference camera) keeps only KC of
// its distance. The depth maps are soft and miss thin things (banner poles, masts), so true far parallax tore them
// into stair-steps; a nearly flat far layer scrolls as one piece while the floor near the fighters stays locked.
const DF = 15.0, KC = 0.12;
const tex = new THREE.TextureLoader();

const load = (url, srgb) => new Promise((res, rej) => tex.load(url, (t) => {
  if (srgb) t.colorSpace = THREE.SRGBColorSpace;
  t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping; t.anisotropy = 8; t.generateMipmaps = true;
  res(t);
}, undefined, rej));

// The depth maps are 8-bit: distant scenery sits on a handful of levels, so a smooth slope comes out as terraces and
// the reprojection shifts each terrace by a different amount (stair-stepped poles and roofs). Re-smooth it once at
// load: an edge-preserving blur (neighbours within a few levels only) turns terraces back into ramps while object
// edges stay put; uploaded as half floats so the shader filters the smooth values.
function smoothDepth(img) {
  const w = img.width, h = img.height, cv = document.createElement('canvas');
  cv.width = w; cv.height = h; const g = cv.getContext('2d', { willReadFrequently: true }); g.drawImage(img, 0, 0);
  const px = g.getImageData(0, 0, w, h).data, n = w * h;
  let a = new Float32Array(n), b = new Float32Array(n);
  for (let i = 0; i < n; i++) a[i] = px[i * 4];
  const pass = (src, dst, dx, dy, R) => {
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const i = y * w + x, c = src[i], tol = Math.max(2.5, c * 0.18);
      let s = 0, k = 0;
      for (let r = -R; r <= R; r++) {
        const xx = x + dx * r, yy = y + dy * r;
        if (xx < 0 || yy < 0 || xx >= w || yy >= h) continue;
        const v = src[yy * w + xx];
        if (Math.abs(v - c) <= tol) { s += v; k++; }
      }
      dst[i] = s / k;
    }
  };
  for (let it = 0; it < 2; it++) { pass(a, b, 1, 0, 7); pass(b, a, 0, 1, 7); }
  const half = new Uint16Array(n);
  for (let i = 0; i < n; i++) half[i] = THREE.DataUtils.toHalfFloat(a[i] / 255);
  const t = new THREE.DataTexture(half, w, h, THREE.RedFormat, THREE.HalfFloatType);
  t.flipY = true; t.minFilter = t.magFilter = THREE.LinearFilter; t.generateMipmaps = false;
  t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping; t.needsUpdate = true;
  return t;
}

// front-floor fill per stage: [metres skipped behind the painting's bottom edge, band depth folded]; a painting whose
// bottom rows hold a ledge or a dark reflection starts its band behind them
const APRON = { dragon_monastery: [1.6, 2.4] };

let STAGES = null;     // per-stage frame (each painting's own horizon), written by tools/gen_backdrops.py pick
export async function makeBackdrop(id, tint = '#ffffff', useLayers = true) {
  STAGES ??= fetch('assets/stages/stages.json').then(r => r.json()).catch(() => ({}));
  const fr = (await STAGES)[id] ?? {};
  const frame = new THREE.Vector3(REF.tx, fr.top ?? REF.top, fr.bot ?? REF.bot);
  if (useLayers && fr.layers) {
    try { return await makeLayeredBackdrop(id, tint, frame, fr.layers); }
    catch (e) { console.warn('Layer textures unavailable; using the depth map', id, e); }
  }
  const [map, dmap] = await Promise.all([load(`assets/stages/${id}.webp`, true), load(`assets/stages/${id}_depth.png`, false)]);
  let depth = dmap;
  try { depth = smoothDepth(dmap.image); dmap.dispose(); } catch (e) { console.warn('depth smoothing skipped', e); dmap.minFilter = THREE.LinearFilter; dmap.generateMipmaps = false; }
  const mat = new THREE.ShaderMaterial({
    depthWrite: false, depthTest: false, toneMapped: false,
    uniforms: {
      map: { value: map }, dmap: { value: depth }, invVP: { value: new THREE.Matrix4() },
      C0: { value: new THREE.Vector3(REF.x, REF.y, REF.z) }, frame: { value: frame },
      tint: { value: new THREE.Color(tint) }, flash: { value: 0 }, time: { value: 0 },
      apron: { value: new THREE.Vector2(...(APRON[id] ?? [0, 2.6])) },
    },
    vertexShader: `varying vec2 vNdc;
      void main() { vNdc = position.xy; gl_Position = vec4(position.xy, 0.9999, 1.0); }`,
    fragmentShader: `uniform sampler2D map; uniform sampler2D dmap; uniform mat4 invVP; uniform vec3 C0; uniform vec3 frame;
      uniform vec3 tint; uniform float flash; uniform float time; uniform vec2 apron; varying vec2 vNdc;
      vec2 refUV(vec3 X) {
        float d = max(0.05, C0.z - X.z);
        vec2 t = vec2((X.x - C0.x) / d, (X.y - C0.y) / d);
        return vec2((t.x + frame.x) / (2.0 * frame.x), (t.y - frame.z) / (frame.y - frame.z));
      }
      float depthAt(vec2 uv) {
        float D = ${K_INV.toFixed(1)} / max(textureLod(dmap, clamp(uv, 0.0, 1.0), 0.0).r,   // no mips: explicit LOD inside the march loop
           ${(K_INV / 400).toFixed(4)});
        return D < ${DF.toFixed(1)} ? D : ${DF.toFixed(1)} + (D - ${DF.toFixed(1)}) * ${KC.toFixed(3)};
      }
      void main() {
        vec4 p = invVP * vec4(vNdc, 1.0, 1.0);
        vec3 dir = normalize(p.xyz / p.w - cameraPosition);
        // floor nearer than the painting reaches (the fight camera stands well behind the reference camera): fold the
        // painted front floor band back and forth in world metres, shaded darker toward the camera like a stage
        // apron -- never mirror the whole painting (that put upside-down temples under the fighters)
        float dE = C0.y / max(0.05, -frame.z);              // distance at which the painting's bottom row meets the floor
        if (dir.y < -1e-4) {
          vec3 P = cameraPosition + dir * (-cameraPosition.y / dir.y);
          float over = dE - (C0.z - P.z);                   // metres of floor in front of the painted edge
          if (over > 0.0) {
            float band = apron.y, k = mod(over / band, 2.0);
            float back = band * (k < 1.0 ? k : 2.0 - k);    // ping-pong inside the first 2.6 m of painted floor
            vec2 fu = refUV(vec3(P.x, 0.0, C0.z - dE - apron.x * smoothstep(0.0, 0.8, over) - back - 0.02));
            fu.x = refUV(vec3(P.x, 0.0, C0.z - dE)).x;      // columns stay straight: no V-shaped folds in reflections
            fu.x = 1.0 - abs(1.0 - mod(fu.x, 2.0));
            vec3 c = texture2D(map, clamp(fu, vec2(0.0008), vec2(0.9992))).rgb;
            c *= mix(1.0, 0.42, smoothstep(0.0, 9.0, over)); // the apron darkens toward the viewer
            float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
            c = mix(vec3(l), c, 1.12); c = (c - 0.5) * 1.06 + 0.5; c = max(c, 0.0) * tint;
            c = mix(c, vec3(l * 0.25, l * 0.05, l * 0.04), flash);
            gl_FragColor = vec4(c, 1.0);
            #include <colorspace_fragment>
            return;
          }
        }
        // march the ray near -> far (even steps in 1/distance) until it passes behind the painted surface, then
        // bisect: the first surface hit wins, so floor rays never latch onto the sky behind them
        float dz = min(dir.z, -1e-3);
        float inv0 = 1.0 / max(1.5, C0.z - cameraPosition.z + 0.05), inv1 = 1.0 / ${(DF + (400 - DF) * KC + 2).toFixed(1)};
        float lo = inv0, hi = inv1; vec2 uv = vec2(0.5); bool hit = false;
        for (int i = 0; i < 72; i++) {
          float inv = mix(inv0, inv1, float(i) / 71.0);
          float d = 1.0 / inv;
          uv = refUV(cameraPosition + dir * ((C0.z - d - cameraPosition.z) / dz));
          float D = depthAt(uv);
          if (d >= D) { hi = inv; hit = true; break; }
          lo = inv;
        }
        if (hit) for (int j = 0; j < 8; j++) {
          float inv = 0.5 * (lo + hi), d = 1.0 / inv;
          vec2 u2 = refUV(cameraPosition + dir * ((C0.z - d - cameraPosition.z) / dz));
          float D = depthAt(u2);
          if (d >= D) { hi = inv; uv = u2; } else lo = inv;
        }
        // past the painting's edges (the wider fight camera sees more floor and sides): mirror it, never stretch
        vec2 mu = 1.0 - abs(1.0 - mod(uv, 2.0));
        vec3 c = texture2D(map, clamp(mu, vec2(0.0008), vec2(0.9992))).rgb;
        // above the painting's top: no mirrored roofs -- the top rows' own colour, blurred, as open sky
        if (uv.y > 1.0) {
          // sky extension, no mirroring: the painting's top edge melts (blur grows with height) into the average colour
          // of its top 8%, slightly deepening upward
          float dy = uv.y - 1.0, x = clamp(mu.x, 0.0008, 0.9992);
          vec3 avg = vec3(0.0);
          for (int k = 0; k < 6; k++) avg += textureLod(map, vec2((float(k) + 0.5) / 6.0, 0.96), 6.0).rgb;
          avg /= 6.0;
          vec3 local = textureLod(map, vec2(x, 0.995), mix(0.0, 6.5, smoothstep(0.0, 0.12, dy))).rgb;
          c = mix(local, mix(local, avg, 0.85), smoothstep(0.03, 0.3, dy));
          c *= 1.0 - 0.22 * smoothstep(0.1, 0.6, dy);
        }
        float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
        c = mix(vec3(l), c, 1.12);                       // a little more colour to sit with the cel-shaded sprites
        c = (c - 0.5) * 1.06 + 0.5;
        c = max(c, 0.0) * tint;
        c = mix(c, vec3(l * 0.25, l * 0.05, l * 0.04), flash);   // super / KO: the stage sinks to a dark red silhouette
        gl_FragColor = vec4(c, 1.0);
        #include <colorspace_fragment>
      }`,
  });
  return makeScreenBackdrop(mat);
}

async function makeLayeredBackdrop(id, tint, frame, layers) {
  const [middle, far] = await Promise.all([
    load(`assets/stages/${id}_middle.webp`, true), load(`assets/stages/${id}_far.webp`, true),
  ]);
  const kaiu = id === 'kaiu_wall';
  const preserveNightColors = kaiu || id === 'scorpion_rooftops';
  const projectFloor = layers.projectFloor !== false;
  const mat = new THREE.ShaderMaterial({
    depthWrite: false, depthTest: false, toneMapped: false,
    uniforms: {
      middle: { value: middle }, far: { value: far }, invVP: { value: new THREE.Matrix4() },
      frame: { value: frame }, aspect: { value: 16 / 9 }, artAspect: { value: middle.image.width / middle.image.height },
      tint: { value: new THREE.Color(tint) }, flash: { value: 0 }, time: { value: 0 },
      composition: { value: new THREE.Vector4(layers.center, layers.floor, layers.middleFollow, layers.farFollow) },
    },
    vertexShader: `varying vec2 vNdc;
      void main() { vNdc = position.xy; gl_Position = vec4(position.xy, 0.9999, 1.0); }`,
    fragmentShader: `uniform sampler2D middle; uniform sampler2D far; uniform mat4 invVP;
      uniform vec3 frame; uniform vec4 composition; uniform float aspect; uniform float artAspect;
      uniform vec3 tint; uniform float flash; uniform float time;
      varying vec2 vNdc;
      ${kaiu ? KAIU_SIEGE : ''}

      void main() {
        // Keep the painted gate and canopy level through combat pans and zooms. Overscan both layers.
        float halfY = min(0.43, 0.37 * artAspect / aspect);
        float halfX = halfY * aspect / artAspect;
        float available = (0.495 - halfX) / composition.z;
        float scroll = clamp(cameraPosition.x * halfY / (4.094 * artAspect), -available, available);
        vec2 uv = vec2(0.5 + vNdc.x * halfX, composition.x + vNdc.y * halfY);
        vec4 solid = texture2D(middle, uv + vec2(scroll * composition.z, 0.0));
        vec2 farUV = uv + vec2(scroll * composition.w, 0.0);
        vec3 distanceColor = texture2D(far, farUV).rgb;
        ${kaiu ? 'distanceColor += siegeLighting(farUV, time);' : ''}
        vec3 color = mix(distanceColor, solid.rgb, solid.a);

        // Reproject soft terrain only. The authored stone and roof tiles retain their straight courses as one layer.
        ${projectFloor ? `
        float floorTop = composition.y;
        if (uv.y < floorTop) {
          vec4 p = invVP * vec4(vNdc, 1.0, 1.0);
          vec3 ray = p.xyz / p.w - cameraPosition;
          if (ray.y < -1e-4) {
            vec3 ground = cameraPosition + ray * (-cameraPosition.y / ray.y);
            float dist = ${REF.z.toFixed(1)} - ground.z;
            float front = ${REF.y.toFixed(1)} / -frame.z;
            float over = max(0.0, front - dist);
            float fold = 2.6 * (1.0 - abs(1.0 - mod(over / 2.6, 2.0)));
            float x = 0.5 + ground.x / (2.0 * frame.x * max(front, dist));
            float sampleDist = dist < front ? front + fold : dist;
            float groundV = (-${REF.y.toFixed(1)} / sampleDist - frame.z) / (frame.y - frame.z);
            float y = groundV * (floorTop / 0.435);
            vec2 floorUV = vec2(1.0 - abs(1.0 - mod(x, 2.0)), min(y, floorTop - 0.004));
            vec3 floor = texture2D(middle, clamp(floorUV, vec2(0.001), vec2(0.999))).rgb;
            floor *= mix(1.0, 0.82, smoothstep(0.0, 9.0, over));
            color = mix(color, floor, 1.0 - smoothstep(floorTop * 0.724, floorTop, uv.y));
          }
        }` : ''}

        float lightness = dot(color, vec3(0.2126, 0.7152, 0.0722));
        ${preserveNightColors ? 'color = (mix(vec3(lightness), color, 1.03) + 0.003) * tint;'
          : 'color = max((mix(vec3(lightness), color, 1.12) - 0.5) * 1.06 + 0.5, 0.0) * tint;'}
        color = mix(color, vec3(lightness * 0.25, lightness * 0.05, lightness * 0.05), flash);
        gl_FragColor = vec4(color, 1.0);
        #include <colorspace_fragment>
      }`,
  });
  return makeScreenBackdrop(mat);
}

function makeScreenBackdrop(mat) {
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
  const mesh = new THREE.Mesh(geo, mat);
  mesh.frustumCulled = false; mesh.renderOrder = -100;
  const m4 = new THREE.Matrix4();
  mesh.onBeforeRender = (r, s, cam) => {
    m4.multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse);
    mat.uniforms.invVP.value.copy(m4).invert();
    if (mat.uniforms.aspect) mat.uniforms.aspect.value = cam.aspect;
  };
  mesh.userData.mat = mat;
  return mesh;
}
