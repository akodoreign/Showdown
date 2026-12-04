// Source colors on actor-local native skin, projected in immutable pre-skin coordinates.
import { LinearFilter, NearestFilter, SRGBColorSpace, Texture, Vector2, Vector3, Vector4 } from 'three';

const base = 'art/True3d/decal-v2/character/';
const supported = new Set(['akuro','chihaya','gendo','haruki','katsuo','mitsue','natsuko','rensei','sachiko','sayo','shizue','shogen','tamotsu','yasurugi','yosai']);
async function readManifest() {
  const res = await fetch(base+'placements.json');
  if (!res.ok) throw Error('Character decal placements unavailable');
  const json = await res.json();
  if (json.version !== 1) throw Error('Unknown character decal placement version');
  return json.actors;
}
async function loadTexture(file, original) {
  const res = await fetch(base+file);
  if (!res.ok) throw Error(`Character decal file unavailable: ${file}`);
  const image = await createImageBitmap(await res.blob(), {premultiplyAlpha:'none',colorSpaceConversion:'none'});
  const texture = new Texture(image);
  texture.flipY = false;
  texture.generateMipmaps = false;
  texture.minFilter = texture.magFilter = original ? LinearFilter : NearestFilter;
  if (original) texture.colorSpace = SRGBColorSpace;
  texture.needsUpdate = true;
  return texture;
}

export async function loadCharacterDecal(cache, def, source, wardrobe, ownedTextures) {
  if (wardrobe || !supported.has(source.id)) return null;
  const query = new URLSearchParams(globalThis.location?.search);
  const selection = def.characterDecal ?? def.decals ?? query.get('characterDecal') ?? query.get('decal') ?? 'auto';
  if (selection === 'off') return null;
  try {
    const config = (await (cache.manifest ??= readManifest()))[source.id];
    if (!config || config.body !== source.glb_sha256) return null;
    const id = selection === 'auto' ? config.default : selection;
    if (!Object.hasOwn(config.options,id)) return null;
    const option = config.options[id];
    const get = (name, original) => {
      if (!cache.textures.has(name)) cache.textures.set(name,loadTexture(name,original).then(tex=>{
        ownedTextures.add(tex);
        return tex;
      }));
      return cache.textures.get(name);
    };
    const loaded = await Promise.allSettled([get(option.atlas,true),get(option.field,false)]);
    for (const result of loaded) if (result.status === 'rejected') throw result.reason;
    return {id,option,atlas:loaded[0].value,field:loaded[1].value};
  } catch(error) {
    console.warn('Showdown character detail skipped:',error.message);
    return null;
  }
}

export function mountCharacterDecal(model, fit, bindScale) {
  if (!fit || !model || !Number.isFinite(bindScale) || bindScale <= 0) return;
  const {id,option,atlas,field} = fit;
  const vec2 = a => new Vector2(...a), vec3 = a => new Vector3(...a);
  const uniforms = {
    sdCharInvBind:{value:1/bindScale}, sdCharAtlas:{value:atlas}, sdCharField:{value:field},
    sdCharAnchor:{value:vec3(option.anchor)}, sdCharRight:{value:vec3(option.right)},
    sdCharDown:{value:vec3(option.down)}, sdCharFront:{value:vec3(option.front)},
    sdCharFieldScale:{value:new Vector2(1/option.width,1/option.height)},
    sdCharRowX:{value:vec2(option.affine[0])}, sdCharRowY:{value:vec2(option.affine[1])},
    sdCharOffset:{value:vec2(option.offset)}, sdCharRect:{value:new Vector4(...option.rect)},
    sdCharAmount:{value:option.opacity}, sdCharTolerance:{value:option.epsilon},
  };
  const mounted = [];
  model.traverse(mesh=>{
    if (!mesh.isSkinnedMesh || !option.meshes.includes(mesh.name) || !mesh.material?.isMeshStandardMaterial) return;
    const stock = mesh.material, mat = stock.clone();
    const compile = stock.onBeforeCompile, onDraw = stock.onBeforeRender;
    const stockKey = stock.customProgramCacheKey();
    mesh.material = mat;
    mesh.userData.characterDecalV2 = {id};
    mesh.userData.setCharacterDecalVisible = visible=>{ uniforms.sdCharAmount.value = visible ? option.opacity : 0; };
    mounted.push({mesh,stock,mat});
    mat.customProgramCacheKey = ()=>`showdown-character-v2:${!!mat.defines?.FIGHTER_NOON}:${stockKey}`;
    mat.onBeforeRender = function(...args) { onDraw.call(this,...args); };
    mat.onBeforeCompile = function(shader,renderer) {
      compile.call(this,shader,renderer);
      Object.assign(shader.uniforms,uniforms);
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>',`#include <common>\n varying vec3 sdCharPosition;\n uniform float sdCharInvBind;`)
        // position is the native GLB attribute. The loader uniformly scales it once;
        // it is still unchanged here by morphs, bone weights, or actor world motion.
        .replace('#include <begin_vertex>',`#include <begin_vertex>\n sdCharPosition = position * sdCharInvBind;`);
      shader.fragmentShader = shader.fragmentShader.replace('#include <common>',`#include <common>
        varying vec3 sdCharPosition;
        uniform sampler2D sdCharAtlas, sdCharField;
        uniform vec3 sdCharAnchor, sdCharRight, sdCharDown, sdCharFront;
        uniform vec2 sdCharFieldScale, sdCharRowX, sdCharRowY, sdCharOffset;
        uniform vec4 sdCharRect;
        uniform float sdCharAmount, sdCharTolerance;
        vec4 sdCharacterDetail() {
          if(sdCharAmount <= 0.) return vec4(0.);
          vec3 q = sdCharPosition - sdCharAnchor;
          vec2 p = vec2(dot(q, sdCharRight), dot(q, sdCharDown));
          vec2 f = p * sdCharFieldScale + .5;
          if(any(lessThan(f, vec2(0.))) || any(greaterThanEqual(f, vec2(1.)))) return vec4(0.);
          vec4 surface = texture2D(sdCharField, f);
          float depth = dot(surface.rg, vec2(65280.,255.)) / 65535. - .5;
          if(surface.a <= 0. || abs(dot(q, sdCharFront)-depth) > sdCharTolerance) return vec4(0.);
          vec2 uv = sdCharOffset + vec2(dot(p,sdCharRowX), dot(p,sdCharRowY));
          if(any(lessThan(uv,sdCharRect.xy)) || any(greaterThan(uv,sdCharRect.zw))) return vec4(0.);
          vec4 ink = texture2D(sdCharAtlas, uv);
          return vec4(ink.rgb, ink.a * surface.a * sdCharAmount);
        }
      `).replace('#include <color_fragment>',`#include <color_fragment>
        vec4 sdInk = sdCharacterDetail();
        diffuseColor.rgb = mix(diffuseColor.rgb, sdInk.rgb, sdInk.a);
      `);
    };
  });
  return ()=>{
    for (const {mesh,stock,mat} of mounted) {
      if (mesh.material === mat) mesh.material = stock;
      delete mesh.userData.characterDecalV2;
      delete mesh.userData.setCharacterDecalVisible;
      mat.dispose();
    }
  };
}
