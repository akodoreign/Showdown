# renderer-wgpu.md — Three.js r160 → wgpu look parity + GLB/skinning pipeline

Status: RESEARCH COMPLETE 2026-12-05. Every repo fact below was measured this session with targeted
grep/sed/python against the working tree (branch `Qwen-4-test`); `vendor/three.module.js` was never
loaded wholesale. External facts cite primary sources (docs.rs, Khronos, wgpu/three.js repos).
Scope: U4 (renderer) — `js/live-fighter.js`, `js/showcase.js`, `js/fx.js`, `js/arena.js`,
`js/live-skin.js` → wgpu. Prereq: read this file before porting any U4 unit (MAP.md kit rule).

Decision in one line: **one hand-written WGSL "standard material" pipeline that transcribes three
r160's exact fragment math (GGX/SmithCorrelated/Schlick → ACES(exposure 1.05, pre-scaled /0.6) →
sRGB OETF(0.41666 truncation) → fog-in-sRGB), flat-shading on meshes with no NORMAL attribute
(the shipped look), gltf 1.4.1 for asset parsing, custom bone-palette skinning, instanced-quad
particles (WebGPU points are 1 px), and a plain B8G8R8A8Unorm MSAA×4 swapchain with in-shader
encoding** — no post chain, no IBL, no shadow maps outside `?stage=3d`.

---

## 1. Measured fact base (current renderer)

### 1.1 Stack and renderer settings

- Three.js **r160** (`vendor/three.module.js`: `REVISION = '160'`). Game `VERSION = '0.91.2'`
  (`js/main.js:15`).
- `js/main.js:26-31`: `WebGLRenderer({canvas, antialias: true, powerPreference: 'high-performance'})`;
  `setPixelRatio(Math.min(2, devicePixelRatio))`; `shadowMap.enabled = true`,
  `shadowMap.type = PCFSoftShadowMap`; `outputColorSpace = SRGBColorSpace`;
  `toneMapping = ACESFilmicToneMapping`; `toneMappingExposure = 1.05`.
- Camera: `PerspectiveCamera(36 /*vertical fov*/, 16/9, 0.1, 900)` at `(0, 2, 9)` (`js/main.js:32-34`).
- **No post-processing anywhere**: grep for `WebGLRenderTarget|EffectComposer|RenderPass` across
  `js/*.js` → zero hits. Single forward pass straight to canvas; tone mapping + sRGB encode happen
  per-material in-shader (three's `tonemapping_fragment` / `colorspace_fragment` chunks).
- **No IBL**: grep for `PointLight|SpotLight|AmbientLight|RectAreaLight|environment|envMap|PMREM|
  CubeTexture` across `js/` → zero hits. Lighting is HemisphereLight + DirectionalLight only.
- `ColorManagement.enabled = true`, working space `LinearSRGBColorSpace`
  (`vendor/three.module.js:1624+`). `_useLegacyLights = false` is the r160 default
  (`vendor/three.module.js:28543`) and nothing in `js/` overrides it → **no π intensity scaling**
  (the `scaleFactor = Math.PI` branch at `:27733` is legacy-only).

### 1.2 Camera framing (USER-LOCKED, ADR-002 — reproduce exactly, do not "improve")

- `js/game.js:688`: `const VIEW = 2.0;`
- `js/game.js:689`: `tz = (6.3 + Math.max(0, dist - 2.2) * 0.7 + airborne * 0.38) * VIEW
  + Math.abs(a.z - b.z) * 0.42`
- `js/game.js:718-719`: vertical framing via `camera.setViewOffset(asp, 1, 0, -this.lens, asp, 1)`
  (code comment: "setViewOffset sets aspect = fullWidth / fullHeight: keep it"); cleared at `:725`.
- Showcase framing table (`js/showcase.js:9-14`): `title {dist 5.6, ndc 0.64, shift -0.15}`,
  `select {8.0, 0.6, 0.26}`, `vs {4.6, 0.5, -0.08}`, `ending {4.2, 0.42, -0.06}`; applied with the
  same epsilon-guarded `setViewOffset` (`js/showcase.js:151-153`), cleared on stop (`:106`).
- Feet ≈ 82% screen height is a user lock. In wgpu this is an **asymmetric (off-center) projection
  matrix**, not a post-process crop.

### 1.3 Lighting rigs per scene (measured)

| Scene | Lights | Fog | Source |
|---|---|---|---|
| Painted stage (**default**, `STAGE_MODE='paint'`, `js/arena.js:8`) | `HemisphereLight(def.sky[0], def.fog, 1.0)` + `DirectionalLight(def.light, 1.5)` | `null` | `js/arena.js:69-77` |
| 3D diorama (`?stage=3d`) | hemi `0.7` (night) / `1.1`; sun `DirectionalLight(def.light, 1.3/2.2)` at `(-6,14,10)`, `castShadow`, `mapSize 2048²`, ortho shadow cam ∓12, near 1, far 50, `bias = -0.0008` | `Fog(def.fog, 24, 90)` linear | `js/arena.js:82-100` |
| Showcase **select** mode only | `DirectionalLight(0xfff4e8, 1.3)` at `(1.5,3,6)` + `HemisphereLight(0xdfe6ff, 0x3a2a30, 0.7)` | scene's | `js/showcase.js:99-104` |
| Fighter "noon" rig (night/dark stages) | shader-injected replacement of `lights_fragment_begin`: 8 equally spaced directions at 57° elevation, each `RE_Direct` with `noonLight.color = vec3(0.78)`, `irradiance = vec3(0.20 * PI)`, IBL terms zeroed; directions computed CPU-side with `toFixed(6)` | — | `js/fighter-noon.js` |

`sc.userData.fighterNoon = !!(def.night || def.dark)` gates the noon rig (`js/arena.js:66`).

Stage extras (3D mode): sky dome `SphereGeometry(400,32,16)` BackSide ShaderMaterial gradient
`smoothstep(-0.15, 0.6, vP.y)`, `depthWrite:false`, `renderOrder=-10` (`js/arena.js:28-40`);
ground `CircleGeometry(200,48)` `MeshLambertMaterial(color = fog × 0.55)` at `y=-9`.

Painted-stage backdrop (default): full-screen clip-space quad `gl_Position = vec4(position.xy,
0.9999, 1.0)`, `depthWrite:false, depthTest:false, toneMapped:false`, uniforms
`map/dmap/invVP/C0/frame/tint/flash/time/apron` — a depth-map reprojection pass, with a layered
variant from `assets/stages/stages.json` (`js/backdrop.js:60-80`).

### 1.4 Material inventory (literal `new THREE.*Material` counts across `js/`)

- `MeshBasicMaterial` ×12, `MeshLambertMaterial` ×2 (ground disc + stage box), `ShaderMaterial` ×5
  (backdrop, sky dome, FX points, trail, noon-injected), `SpriteMaterial` ×7, `PointsMaterial` ×1.
- `MeshStandardMaterial` / `MeshPhysicalMaterial` ×0 literal — **all PBR materials are created at
  runtime by GLTFLoader** from each GLB's `pbrMetallicRoughness` block.
- Load-time remap (`js/live-fighter.js`, `remap` in the bind path): every material clone gets
  `roughness = Math.max(0.32, roughness ?? 0.7)` and **`metalness = 0`** — comment: "These GLBs
  leave metallicFactor unset (glTF defaults to metal); skin is dielectric." Reproduce this remap;
  it is part of the approved look.
- `toneMapped: false` on backdrop/sky/FX sprite materials → those skip ACES. Per-material flag.
- Cull state varies per material: base-body GLB material `doubleSided: false`; arena GLB materials
  carry `doubleSided` (measured true-ish flag present in `assets/arenas/*.glb` material JSON).

### 1.5 GLB asset facts (parsed JSON chunks — never full-loaded)

- 119 GLBs under `art/True3d/`; per fighter: `<id>_base.glb` + `wardrobe/` + `weapons/` +
  `mesh-receipt.json`. Generator string on base bodies: `https://github.com/mikedh/trimesh`.
- **`extensionsUsed` is absent on every sampled GLB** (natsuko base, Armor_Shoulder_R,
  natsuko_yari, dragon_monastery/kaiu_wall/kakita_garden arenas) → **zero KHR_materials_* /
  KHR_lights / EXT extensions in the current asset set.** No extension-gap risk today.
- Base fighter body (`art/True3d/natsuko/natsuko_base.glb`, 1,286,832 bytes; JSON chunk 9,104):
  1 mesh, 1 skin (**62 joints**, Mixamo-style names `Hips, Spine1, LeftHandPinky1-4, …`),
  1 material, 63 nodes, 1 PNG image, **0 animations**.
  - Primitive attributes: `POSITION` f32 VEC3 ×12,596 · `TEXCOORD_0` f32 VEC2 ×12,596 ·
    `JOINTS_0` **componentType 5123 = UNSIGNED_SHORT (u16)** VEC4 ×12,596 · `WEIGHTS_0` f32 VEC4
    ×12,596 · indices u32 ×60,000 (20,000 tris) · `inverseBindMatrices` f32 MAT4 ×62.
  - **No `NORMAL` attribute.** Verified identical attribute sets on akuro/chihaya/gendo/haruki
    base GLBs.
  - Material: `pbrMetallicRoughness { baseColorTexture (PNG 1024²), baseColorFactor [1,1,1,1],
    roughnessFactor 0.9036, metallicFactor 0.0 }`, `doubleSided: false`.
- Wardrobe/weapons GLBs (`Armor_Shoulder_R.glb`, `natsuko_yari.glb`): `POSITION/NORMAL/TEXCOORD_0`
  — **they DO carry normals** → smooth-shaded; no skin; no extensions.
- Arena GLBs (`assets/arenas/*.glb`): `POSITION/TEXCOORD_0` only (no normals), `pbrMetallicRoughness`
  + `doubleSided`, 1 mesh/1 material/0 skins/0 animations.
- `art/True3d/natsuko/mesh-receipt.json`: `height_m 1.9724`, `runtime_height_m 1.905`, up `+Y`,
  front `+Z`, 20,000 tris, 1024² texture, sha256 recorded. Standing heights frozen in
  `js/body-scale.js` (15 fighters, `combatScale = h/1.78`).

### 1.6 Flat vs smooth shading — RESOLVED (was the open blocker)

Measured chain of evidence:

1. Base fighter bodies and arena GLBs have **no `NORMAL`** attribute (§1.5).
2. `vendor/jsm/loaders/GLTFLoader.js:3342`: `const useFlatShading = geometry.attributes.normal
   === undefined;` → `:3386-3401` clones the material with cache key `'flat-shading:'` and sets
   `cachedMaterial.flatShading = true`. GLTFLoader contains **zero** `computeVertexNormals` calls.
3. No file in `js/` adds normals to loaded GLB geometry (only `js/portrait-headwear.js:24` on
   headwear ops and `js/tailoring.js:158` on generated lining meshes — neither touches the live
   fighter/skin path).
4. three r160 `FLAT_SHADED` path (`normal_fragment_begin`, `vendor/three.module.js:13974`):
   `normal = normalize(cross(dFdx(vViewPosition), dFdy(vViewPosition)))`.
5. Wardrobe/weapons GLBs have normals → those draw smooth.

**Conclusion: the shipped runtime look is FLAT-shaded base bodies + arenas, smooth wardrobe/
weapons.** The approved-look lineup PNG (`art/True3d/Showdown-3D-base-lineup.png`, vision-checked:
smooth gradients, no facets) is a Blender review render, not the runtime. ADR-002's parity bar is
"screenshot comparisons against the JS game" → **the JS runtime is the oracle; the Rust renderer
must reproduce derivative-based flat shading on NORMAL-less meshes, not smooth vertex normals.**
If the user ever wants the smooth lineup look, that is an ADR-009 upgrade decision to land *after*
the parity gate, not a parity deviation now.

### 1.7 Skin pipeline as shipped (LiveSkin — the U3/U4 boundary)

The GLB's own 62-joint skin is **not** what draws. `js/live-skin.js` rebuilds a combat skeleton:
19 body bones (`pelvis, spine, chest, neck, head, upperArmR/L, forearmR/L, handR/L, gripR/L,
thighR/L, shinR/L, footR/L`) + 16 cloth bones (skirt/hem/kusa × FR/FL/BR/BL/FC/BC) + 8 bend
helpers (shoulder/elbow/hip/knee × R/L) = **43 bones**; `BODY_REWEIGHT = true`; source weights
remapped by joint name, kept top-4, renormalized, `pelvis` fallback; binds with
`mesh.bind(skeleton, new THREE.Matrix4())` (identity) + `skeleton.calculateInverses()`;
per-frame `bone.quaternion.slerp(target, factor)`; `mesh.frustumCulled = false`.
GLTFLoader itself also binds identity (`vendor/jsm/loaders/GLTFLoader.js:4105`:
`mesh.bind(skeleton, _identityMatrix)`) → **standard glTF skinning math applies directly**
(§3.2). Facing mirror is `root.scale.x = fighter.facing` (`js/live-fighter.js`) → negative
determinant → see trap T7.

### 1.8 FX / particles (measured)

- Two `THREE.Points` pools (`js/fx.js:70-90`): **3000 additive** + **2400 normal**;
  `transparent: true, depthWrite: false`, `vertexColors: true`, `renderOrder = 5`,
  `frustumCulled = false`.
- Vertex: `gl_PointSize = size * scale / -mv.z` with `scale` uniform **600** (fixed).
- Fragment: `texture2D(map, gl_PointCoord)` → `vec4(vC, t.a * vA)`, `discard` if `a < 0.01`.
- Colors written raw: `setHex(color, THREE.LinearSRGBColorSpace)` with comment "raw: the shader
  writes it as is" → particle colors bypass sRGB decode; they land in the buffer as authored.
- Soft texture = 64² canvas radial gradient; streak = 256×32 gradient (`js/fx.js` head).
- Sprites (×7 `SpriteMaterial`): camera-facing quads, `fog:false`, `AdditiveBlending`,
  `depthWrite:false, depthTest:false` (`js/fx.js:150-158`).
- Blending factors actually in effect (three r160 non-premultiplied branch,
  `vendor/three.module.js:23346-23352` — materials never set `premultipliedAlpha`):
  **AdditiveBlending = `(SRC_ALPHA, ONE)`**, **NormalBlending =
  `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`** (color) / `(ONE, ONE_MINUS_SRC_ALPHA)` (alpha).
  The `(ONE, ONE)` premultiplied branch at `:23320-23326` does NOT apply.

### 1.9 Fog (measured)

- Only 3D stages: `Fog(def.fog, 24, 90)` — linear, `fogFactor = smoothstep(fogNear, fogFar,
  vFogDepth)`, `vFogDepth = -mvPosition.z` (view-space depth, not distance). Paint stages: `null`.
- **Chunk order inside three's `#define STANDARD` fragment (measured string offsets):**
  `lights_fragment_end` 4356 → `opaque_fragment` 5261 → `tonemapping_fragment` 5291 →
  `colorspace_fragment` 5326 → **`fog_fragment` 5360** → `premultiplied_alpha_fragment` 5387.
  Fog is mixed **after** ACES **and after** the sRGB encode.
- `fogColor` uniform is uploaded in the *output* color space: `fog.color.getRGB(uniforms.fogColor.
  value, getUnlitUniformColorSpace(renderer))` (`vendor/three.module.js:27522`);
  `getUnlitUniformColorSpace` returns `renderer.outputColorSpace` when no render target (`:12243`).
  → fog mixes sRGB-encoded fragment color toward an sRGB-encoded fog color.

### 1.10 Tone mapping + sRGB constants (transcribed from vendor source — use verbatim)

- ACES (`tonemapping_pars_fragment`, `vendor/three.module.js:14032`):
  `color *= toneMappingExposure / 0.6;` (exposure 1.05 → pre-scale **1.75**) → `ACESInputMat`
  `(0.59719,0.07600,0.02840 / 0.35458,0.90834,0.13383 / 0.04823,0.01566,0.83777)` →
  `RRTAndODTFit`: `a = v*(v+0.0245786) - 0.000090537; b = v*(0.983729*v + 0.4329510) + 0.238081;
  return a/b;` → `ACESOutputMat` `(1.60475,-0.10208,-0.00327 / -0.53108,1.10813,-0.07276 /
  -0.07367,-0.00605,1.07602)` → `saturate`. (Mat3 column-major as written in GLSL.)
- sRGB OETF (`sRGBTransferOETF`, `vendor/three.module.js:~13894`; JS twin at `:1700`):
  `mix(pow(c, 0.41666) * 1.055 - 0.055, c * 12.92, c <= 0.0031308)` — note the **truncated
  exponent 0.41666**, not 1/2.4.
- BRDF: three r160 standard material = GGX NDF + `V_GGX_SmithCorrelated` (×5 in vendor source) +
  `F_Schlick` (×8); `D_Charlie` appears only in anisotropy paths this game never enables.
  Hemisphere: `getHemisphereLightIrradiance` = sky/ground mix by `dot(normal, hemiLight.direction)`
  × intensity. Transcribe the exact GLSL from `vendor/three.module.js` (`lights_physical_pars`,
  `bsdfs`) at implementation time rather than from memory.

### 1.11 Decal-v2 injection (part of the standard-material look)

`js/decal-v2-character.js` (hair/outfits/accessories/weapons variants analogous): clones each
`MeshStandardMaterial` (skinned meshes only), injects via `onBeforeCompile`:

- Vertex: `sdCharPosition = position * sdCharInvBind;` — **pre-skin native GLB coordinates**,
  uniformly scaled once by the loader, unchanged by bones/world motion.
- Fragment: field texture packs 16-bit depth in RG — `dot(surface.rg, vec2(65280., 255.)) /
  65535. - .5`; reject outside rect or when `abs(dot(q, sdCharFront) - depth) > sdCharTolerance`;
  sample ink atlas via row-basis UVs; `diffuseColor.rgb = mix(diffuseColor.rgb, sdInk.rgb,
  sdInk.a)` **after `<color_fragment>`** (i.e. before lighting).
- Ink textures get `colorSpace = SRGBColorSpace` (`:21`); field/depth data textures stay linear.
- `customProgramCacheKey = showdown-character-v2:${!!FIGHTER_NOON}:${stockKey}` — the noon define
  multiplies program permutations.
- Atlases/fields under `art/True3d/decal-v2/{character,accessories,hair,…}` + `placements.json`
  (version 1, 15 actors).

### 1.12 Shadows as shipped

- Shadow maps exist **only** in `?stage=3d` (§1.3): one directional, 2048², ortho ±12, near 1,
  far 50, bias −0.0008, `PCFSoftShadowMap`; `castShadow`/`receiveShadow` appear **only** in
  `js/arena.js` (sun `:86`, arena meshes `:100`).
- **Fighters cast no shadow-map shadows.** Each gets a fake blob: `PlaneGeometry(1.28, 0.59)` +
  `MeshBasicMaterial` with a 64² canvas radial gradient `rgba(0,0,0,0.56)`→transparent,
  `rotation.x = -π/2`, `y = 0.021`, per-frame `scale = 1/(1 + max(0, fighter.y) * 0.3)`
  (`js/live-fighter.js:855-873`).
- Default painted stages have **no shadow maps at all** (hemi + dir only, fog null).

### 1.13 Rig/motion data the renderer consumes

- `js/showdown-rig.json` (149,025 B): `figures` (15 × {height, 21 named joints [x,y,z]}),
  `classes` (9 weapon classes), `poses` (6 banks with scalar/array fields `hx, hy, hp, lean,
  twist, tilt, head, wh, oh, gripW, wa, wy, wb…` blended field-by-field; `lerp` deliberately
  unclamped for anticipation/follow-through — `js/anim/pose-math.js`).
- `js/anim/humanoid-motions.json` (79,842 B): **670 clips** `{id, name, group, priority, offset,
  count, duration}` + `humanoid-motions.bin` (1,294,755 B), loaded by `loadMotionLibrary()`
  (`js/anim/humanoid-playback.js`). GLBs contain no animations — all motion is data-driven.

---

## 2. Recommendation (a): closest Rust path to the MeshStandardMaterial look

**Build one custom WGSL pipeline; do not look for a crate that "is" three's standard material.**
Nothing in the Rust ecosystem reproduces r160's exact chunk math, and ADR-003 already rules
vendor porting out. The look is fully specified by §1.10's constants + three's BRDF, so a
single forward pipeline gives *better* parity than any approximation layer.

Pipeline shape (per frame):

1. **Opaque pass** — standard-material pipeline:
   - Vertex: bone-palette skinning (§3.2), `vViewPosition`, `vNormal` (only for NORMAL-bearing
     meshes), UV.
   - Fragment normal: `normalize(cross(dpdx(vViewPosition), dpdy(vViewPosition)))` for
     NORMAL-less meshes (WGSL has `dpdx`/`dpdy` builtins — direct match to three's
     `FLAT_SHADED` path, `vendor/three.module.js:13974`); smooth `vNormal` otherwise.
   - BRDF: GGX D + Smith height-correlated V + Schlick F, transcribed from three r160
     `lights_physical_pars` / `bsdfs` chunks. Direct lights: hemi (irradiance mix) + dir; on
     night/dark stages swap in the 8-direction noon ring (§1.3) as a material variant, matching
     `RE_Direct` semantics including `irradiance = vec3(0.20 * PI)` and zeroed IBL.
   - Decal-v2 stage folded in after albedo (pre-lighting), with the exact 16-bit field decode
     (§1.11). Ink sampled sRGB; field sampled linear.
   - Lighting in **linear** space; then `ACES(color, exposure 1.05)` with the `/0.6` pre-scale;
     then sRGB OETF with `0.41666`; then (3D stages only) fog mix in sRGB space toward the
     sRGB-encoded fog color; `toneMapped:false` materials skip ACES+OETF (backdrop, sky, FX).
   - 3D stages only: first pass renders the directional shadow map (2048², ortho ±12, near 1,
     far 50), sampled with a PCF-soft approximation of `PCFSoftShadowMap`; bias −0.0008.
     fighters excluded — draw the blob-shadow quad instead (§1.12).
2. **Sky/backdrop pass** — 3D: BackSide sphere gradient (`renderOrder -10`, depth write off);
   paint (default): clip-space quad at z=0.9999 with depth-map reprojection through `invVP`,
   `depthTest:false`, no tone mapping.
3. **Transparent/FX pass** — particles as instanced quads (§3.3), sprites, trails;
   `depthWrite:false`, additive `(SRC_ALPHA, ONE)` / normal `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`,
   `renderOrder 5`, no frustum culling, alpha discard `< 0.01`.
4. **Swapchain**: `B8G8R8A8Unorm` (NOT `…UnormSrgb`) with `sample_count: 4` MSAA to match
   `antialias: true`, resolution scaled by `min(2, dpr)`. In-shader encoding + plain surface
   keeps the tone-map→encode→fog order exact (§1.9) and avoids double-encoding.

Crib references (primary): wgpu examples `shadow` (directional shadow map + PCF), `skybox`,
`normals`, `blend`, `mipmap` — `github.com/gfx-rs/wgpu/tree/trunk/examples` (see its README;
`cargo run --example <name>` inside the repo). wgpu API docs: `docs.rs/wgpu/latest/wgpu`
(`TextureFormat` srgb-suffix semantics, `SurfaceColorSpace`, `BlendState`).
three's `MeshStandardMaterial` semantics (metallic-roughness, color-space rules for maps):
`threejs.org/docs/pages/MeshStandardMaterial.html` — but the vendored r160 source remains the
binding oracle wherever docs and source disagree.

Shadow-quality note: `PCFSoftShadowMap`'s exact kernel is a three implementation detail; a
comparable PCF (3×3 or Poisson-tap) is acceptable **iff** per-wave screenshot diffs pass
(ADR-002). Same for the noon rig's `toFixed(6)` direction quantization — recompute identically
or expect sub-epsilon lighting diffs that screenshots will flag.

---

## 3. Recommendation (b)+(c): GLB/skinning crates, particles, fog

### 3.1 GLB parsing — `gltf` 1.4.1

- **`gltf` 1.4.1** (`docs.rs/gltf/latest/`, `crates.io/crates/gltf`; MSRV 1.61; ~12.85M
  downloads, 262 dependents per crates.io) is the mature choice: full glTF 2.0 core parse,
  accessor/bufferView/skin/material/image APIs, `import_images`/`import_buffers` helpers, and
  feature-gated KHR extension support (`KHR_materials_specular/variants/volume/ior/transmission/
  emissive_strength/unlit/pbr_specular_glossiness`, `KHR_lights_punctual`, `EXT_texture_webp`, …).
- **Our assets use zero extensions (§1.5) → default features suffice; there is no extension-gap
  risk for the current roster.** Re-check `extensionsUsed` whenever new art lands (the trimesh
  exporter is the reason normals are missing, not a glTF limitation).
- Skinning data: `gltf::skin::Skin::joints()` + `inverse_bind_matrices()`; when the accessor is
  `None` the spec (and the crate) treat each matrix as identity — ours always present (MAT4×62).
- Alternatives noted, not recommended: `oxideav-gltf` (pure-Rust codec), `lunar-gltf` (reads
  animation keyframes; we have none — §1.13). PNG decode via the `image` crate (gltf's
  `import_images` already wires it).

### 3.2 Skinning — custom, standard glTF math

No crate does GPU skinning for a non-Bevy stack (ADR-001 rules Bevy-style ECS out anyway). The
implementation is small and exact:

- Per frame (U3 anim output): compute 43 bone world matrices (LiveSkin set, §1.7), upload as a
  `mat4x4` palette (storage buffer or uniform array — 43×64 B ≈ 2.7 KB, fits uniform minimums).
- Vertex shader: `skinned = Σᵢ wᵢ · (boneWorldᵢ · inverseBindᵢ) · position` — the glTF 2.0 spec
  formula (`registry.khronos.org/glTF/specs/2.0/glTF-2.0.html`, "Skinning"). Both three's
  GLTFLoader and LiveSkin bind with an **identity bind matrix**, so no extra `bindMatrix`
  transforms are needed (§1.7) — but keep the multiply order and the u16 joint indices exact.
- Vertex formats: `POSITION f32x3`, `TEXCOORD_0 f32x2`, `JOINTS_0 **u16x4**` (componentType
  5123 — not u32; an easy silent-corruption trap), `WEIGHTS_0 f32x4`, indices u32.
- Mirrored fighters (`root.scale.x = ±1`) flip triangle winding — see trap T7.

### 3.3 Particles — instanced quads, not point lists

- WebGPU/wgpu `PrimitiveTopology::PointList` rasterizes **1-pixel points** — there is no
  `gl_PointSize` equivalent (WebGPU spec behavior; workarounds documented at
  `webgpufundamentals.org/webgpu/lessons/webgpu-points.html` and the gpuweb
  `proposals/primitive-index.md`). The FX system's `gl_PointSize = size·600/−mv.z` therefore
  **must** become instanced camera-facing quads.
- Parity recipe per particle: billboard extent in view space chosen so the on-screen size equals
  `size · 600 / (−z_view)` pixels at the current pixel ratio; sample the same soft radial
  texture; output `vec4(color, texA · alpha)` with `discard a < 0.01`; blend
  `(SRC_ALPHA, ONE)` additive / `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)` normal (§1.8); colors fed
  raw (no sRGB decode — three's `setHex(…, LinearSRGBColorSpace)` writes them as-is);
  `depthWrite:false`; draw after opaque in `renderOrder` 5 order; no culling.
- Sprites: same quad machinery with per-sprite rotation and `depthTest:false`.

### 3.4 Fog parity

- Linear fog only: `smoothstep(24, 90, −z_view)` (3D stages); none on painted stages.
- Apply **after** ACES and the sRGB encode, mixing toward the fog color **converted to sRGB**
  (§1.9). Doing fog in linear space, or before tone mapping, is the single easiest way to fail
  the screenshot diff on 3D stages.

---

## 4. Semantic traps (the ADR-001 list, renderer-specific — measured, not recalled)

- **T1 — sRGB in three places, one per stage of the pipeline.** Base-color/ink textures are
  sRGB-*decoded* on sample (GLTFLoader sets `SRGBColorSpace`, `vendor/jsm/loaders/GLTFLoader.js:692`);
  lighting math is linear; output is sRGB-*encoded* in-shader. In wgpu: use `*UnormSrgb` texture
  formats (or manual decode) for color maps, plain `Unorm` for data maps (decal fields, masks),
  and encode manually before writing to an `Unorm` surface. Particle colors bypass decode entirely
  (§1.8) — feeding them through an sRGB path darkens them.
- **T2 — ACES pre-scale.** three multiplies by `exposure / 0.6` (→ ×1.75 at exposure 1.05)
  *before* the input matrix. A textbook ACES without the `/0.6` is visibly brighter/washed.
  Use §1.10's constants verbatim.
- **T3 — sRGB OETF truncation.** three uses `pow(c, 0.41666)`, not `pow(c, 1/2.4)`. Sub-epsilon
  per pixel but it compounds across a screenshot diff; use the truncated constant.
- **T4 — Flat shading IS the approved look.** Base bodies + arenas ship without NORMAL and render
  `flatShading` (derivative normals). "Fixing" this to smooth vertex normals changes the approved
  look and fails ADR-002 (§1.6). Wardrobe/weapons are smooth — per-mesh, attribute-driven.
- **T5 — Fog after encode, in sRGB.** `fog_fragment` runs after `colorspace_fragment` (§1.9);
  `fogColor` is uploaded in output color space (`getUnlitUniformColorSpace`,
  `vendor/three.module.js:12243, :27522`). Linear-space fog or fog-before-tonemap both drift.
- **T6 — No legacy-lights π.** r160 defaults `_useLegacyLights = false` (`:28543`); intensities
  (hemi 1.0/1.1, dir 1.5/2.2, showcase 1.3/0.7) are used raw. Applying a π scale or "physically
  correct" candela conversions breaks every light ratio.
- **T7 — Negative-determinant mirroring.** `root.scale.x = fighter.facing` flips winding; three
  compensates via `frontFaceCW = object.matrixWorld.determinant() < 0`
  (`vendor/three.module.js:29177` → `setMaterial` flip at `:23426-23433`). In wgpu you must flip
  front-face/cull mode (or pre-flip indices) for mirrored fighters, or they render inside-out.
- **T8 — JOINTS_0 is u16, not u32.** componentType 5123 (§1.5). Reading it as u32 corrupts every
  skin index silently. Weights are f32; top-4 renormalized with pelvis fallback (LiveSkin).
- **T9 — Skin source ≠ GLB skin.** The runtime skeleton is LiveSkin's 43-bone combat rig with
  remapped weights, bound identity + `calculateInverses()` (§1.7). Skinning with the GLB's raw
  62-joint skin produces a different pose system entirely.
- **T10 — Blending is the non-premultiplied branch.** Materials never set `premultipliedAlpha`:
  Additive = `(SRC_ALPHA, ONE)`, Normal = `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`
  (`vendor/three.module.js:23346-23352`). The `(ONE, ONE)` premultiplied pair at `:23320` is a
  decoy; using it over-brightens every additive FX.
- **T11 — WebGPU points are 1 px.** No `gl_PointSize`; `size·600/−z` sizing needs instanced quads
  (§3.3). Also `scale = 600` is a fixed uniform tuned for the 36° fov camera — changing fov or
  pixel-ratio handling without rescaling shifts particle screen size.
- **T12 — `toneMapped:false` materials skip ACES+OETF** (backdrop, sky dome, FX sprites,
  train-viz lines). A global "tone map everything" post pass would double-transform them; keep
  the flag per-material/per-pipeline.
- **T13 — Camera framing is an off-center projection.** `setViewOffset(asp, 1, 0, −lens, asp, 1)`
  + `VIEW = 2.0` + the `tz` formula produce the feet-~82% lock (§1.2). Reproduce as an asymmetric
  frustum; a centered frustum with a shifted camera moves parallax and fails the lock.
- **T14 — MSAA and pixel ratio are part of the look.** `antialias: true` (→ 4× MSAA surface) and
  `setPixelRatio(min(2, dpr))` affect edge quality and `gl_PointSize`-equivalent sizing; skipping
  either shows up in screenshot diffs.
- **T15 — Insertion-ordered maps.** JS object/Map iteration order (draw order, material caches,
  `customProgramCacheKey` permutations) is insertion-ordered; Rust `HashMap` is not. Use
  `IndexMap`/`Vec` wherever order affects output (transparent FX sort, program cache keys).
- **T16 — UTF-16 strings.** JS strings are UTF-16 code units; name rendering, glyph textures
  (musical notes, kanji decals) and any `toFixed`/formatting path must be transcribed with
  UTF-8/UTF-16 awareness (ADR-001 trap list). `toFixed(6)` on noon-light directions (§1.3) is
  CPU-side float *formatting* feeding shader constants — reproduce the quantization or accept
  diffs.
- **T17 — glTF default metallic is 1.0.** The game force-sets `metalness = 0` and floors
  `roughness` at 0.32 at load time (`js/live-fighter.js` remap, §1.4). Parsing GLB materials
  faithfully *without* the remap makes skin render metallic-black.
- **T18 — No shadow maps on the default (painted) stages, and fighters never cast shadow-map
  shadows** — blob quads only (§1.12). Adding real fighter shadows is an ADR-009 upgrade for
  *after* the parity gate, not a parity fix.
- **T19 — Decal field textures are data, ink is color.** The 16-bit RG-packed depth field must be
  sampled linear (`NoColorSpace` semantics); only the ink atlas is sRGB (§1.11). Swapping them
  corrupts the tolerance test and every decal disappears or smears.
- **T20 — Depth range and bias are tuned.** near 0.1 / far 900 with shadow bias −0.0008 on a
  ±12 ortho box (§1.3, §1.12). Reversing depth or re-deriving bias without screenshot checks
  causes peter-panning/acne that reads as "different game".

---

## 5. Verification plan (ties to ADR-002 gates)

1. Per-wave screenshot comparison against the JS game at locked framing (VIEW=2.0, feet ~82%),
   default painted stage first (no fog/shadow variables), then `?stage=3d` (fog + shadow map),
   then a night/dark stage (noon rig), then select-screen showcase (its own light pair).
2. Deterministic seeds per U0 (`rust/research/record-harness.md` records the sim side; renderer
   comparisons freeze FX via fixed-seed particle emission or by disabling FX for the diff).
3. Flat-vs-smooth check is settled by §1.6 evidence, but re-confirm visually on the first U4
   milestone: base body faceted, wardrobe smooth.
4. RAM discipline: this host is memory-constrained (MAP.md session log 2026-12-05 07:15) — the
   renderer work stays in small targeted reads; never load `vendor/three.module.js` wholesale.

## 6. Open items (non-blocking)

- Exact `D_GGX`/`V_GGX_SmithCorrelated`/`RE_Direct` transcription happens at implementation time
  from `vendor/three.module.js` (`lights_physical_pars_fragment`, `bsdfs` chunks) — chunk names
  and counts verified present this session; line-level copies are an implementer task.
- PCF-soft kernel choice for the 3D-stage shadow map (approximation acceptable per §2, gated by
  screenshots).
- Whether to reproduce the fixed `scale = 600` particle uniform verbatim at non-1 pixel ratios
  (recommendation: verbatim for parity; revisit as a post-gate ADR-009 upgrade).

## Sources

Repo (measured 2026-12-05, branch `Qwen-4-test`): `js/main.js:15,26-34` · `js/game.js:688-689,
718-725` · `js/showcase.js:9-14,99-106,151-153` · `js/arena.js:8,28-40,60-100` ·
`js/backdrop.js:60-80` · `js/fx.js:70-90,150-158` + head (textures) · `js/live-fighter.js`
(remap, mirror, `:855-873` blob shadow) · `js/live-skin.js:45-70` + bind/skeleton path ·
`js/fighter-noon.js` · `js/decal-v2-character.js:2,16,21,68` + injection blocks ·
`js/anim/pose-math.js` · `js/anim/humanoid-playback.js` · `js/body-scale.js` ·
`js/showdown-rig.json` · `js/anim/humanoid-motions.{json,bin}` ·
`vendor/three.module.js` (`REVISION`; `:1624+` ColorManagement; `:1700` sRGB JS; `:13894`
`sRGBTransferOETF`; `:13974` `normal_fragment_begin`; `:14032` `tonemapping_pars_fragment`;
chunk-order offsets in `#define STANDARD`; `:23320-23352` blending branches; `:27522` fogColor;
`:28543` `_useLegacyLights`; `:29177,23426-23433` `frontFaceCW`) ·
`vendor/jsm/loaders/GLTFLoader.js:692,3342,3386-3401,4105` ·
`art/True3d/natsuko/{natsuko_base.glb,mesh-receipt.json}` · `art/True3d/natsuko/wardrobe/
Armor_Shoulder_R.glb` · `art/True3d/natsuko/weapons/natsuko_yari.glb` · `assets/arenas/*.glb` ·
`art/True3d/Showdown-3D-base-lineup.png` (vision-checked) · `rust/MAP.md` · `rust/DECISIONS.md`
(ADR-001/002/003/009).

External (primary): `docs.rs/gltf/latest/` + `crates.io/crates/gltf` (gltf 1.4.1, MSRV 1.61,
skin/inverse-bind API, KHR feature gates) · `docs.rs/wgpu/latest/wgpu` (`TextureFormat`
`*UnormSrgb` semantics, `SurfaceColorSpace`, `BlendState`) · `github.com/gfx-rs/wgpu`
`examples/` (shadow, skybox, normals, blend) · Khronos glTF 2.0 spec (skinning formula,
`registry.khronos.org/glTF/specs/2.0/glTF-2.0.html`) · `threejs.org/docs/pages/
MeshStandardMaterial.html` (metallic-roughness semantics, map color-space rules) ·
`webgpufundamentals.org/webgpu/lessons/webgpu-points.html` + `github.com/gpuweb/gpuweb/
blob/main/proposals/primitive-index.md` (1-px point-list limit).