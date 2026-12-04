// Local v2 options. Bind projection is sampled on the original hair vertices, not on a second surface.
import { BufferAttribute, LinearFilter, NearestFilter, PropertyBinding, Texture, Vector2, Vector3, Vector4 } from 'three';

const base='art/True3d/decal-v2/';
const manifest=async()=>{
  const response=await fetch(base+'hair.json');
  if (!response.ok) throw Error('hair option manifest unavailable');
  const value=await response.json();
  if(value.version!==1)throw Error('unknown hair option manifest');
  return value.actors;
};
async function bitmap(file, nearest) {
  const response=await fetch(base+file);
  if(!response.ok)throw Error(`${file} unavailable`);
  const image=await createImageBitmap(await response.blob(),{premultiplyAlpha:'none',colorSpaceConversion:'none'});
  const tex=new Texture(image);
  tex.flipY=false;
  tex.generateMipmaps=false;
  tex.minFilter=tex.magFilter=nearest?NearestFilter:LinearFilter;
  tex.needsUpdate=true;
  return tex;
}
export async function loadHairDecal(defaults, def, source, wardrobe, hair, owned) {
  if (!hair || wardrobe || !['akuro','shizue','gendo','mitsue','natsuko','shogen','sachiko','haruki'].includes(source.id)) return null;
  const q=new URLSearchParams(globalThis.location?.search);
  const selection=def.decals ?? q.get('decal') ?? 'auto';
  if(selection==='off')return null;
  try{
    const config=(await (defaults.manifest ??=manifest()))[source.id];
    if(config?.body!==source.glb_sha256)return null;
    const id=selection==='auto'?config.default:selection;
    if(!Object.hasOwn(config.options,id))return null;
    const option=config.options[id];
    const load=(file,nearest)=>{
      if(!defaults.textures.has(file))defaults.textures.set(file,bitmap(file,nearest).then(tex=>{owned.add(tex);return tex;}));
      return defaults.textures.get(file);
    };
    const loaded=await Promise.allSettled([load(option.atlas,false),load(config.front,true)]);
    for(const t of loaded)if(t.status!=='fulfilled')throw t.reason;
    return {id,config,option,atlas:loaded[0].value,front:loaded[1].value};
  }catch(e){console.warn('Showdown local hair decal skipped:',e.message);return null;}
}
export function mountHairDecal(holder, fit) {
  if(!fit || !holder)return;
  const {id,config,option,atlas,front}=fit;
  const names=new Set(config.names.map(n=>PropertyBinding.sanitizeNodeName(n)));
  const angle=config.view*Math.PI/180, rot=option.angle*Math.PI/180;
  const uniforms={
    sdAtlas:{value:atlas},sdFront:{value:front},sdOrigin:{value:new Vector3(...config.origin)},
    sdView:{value:new Vector2(Math.cos(angle),Math.sin(angle))},sdScale:{value:config.scale},
    sdFrame:{value:new Vector2(...config.frame)},sdAnchor:{value:new Vector2(...option.anchor)},
    sdSize:{value:new Vector2(...option.size)},sdRot:{value:new Vector2(Math.cos(rot),Math.sin(rot))},
    sdRect:{value:new Vector4(...option.rect)},sdAmount:{value:option.strength},
  };
  const owned=new Set();
  holder.traverse(mesh=>{
    if(!mesh.isMesh || !names.has(mesh.name) || !mesh.material.isMeshStandardMaterial || mesh.userData.bandTrim) return;
    // The original geometry is already the actor-owned portrait clone. Preserve its stock UVs.
    const p=mesh.geometry.getAttribute('position');
    mesh.geometry.setAttribute('sdBindPosition',new BufferAttribute(p.array.slice(),3));
    const mat=mesh.material.clone();
    mesh.material=mat;
    owned.add(mat);
    mesh.userData.surfaceDecalV2=fit;
    mat.customProgramCacheKey=()=>`showdown-hair-decal-v2:${!!mat.defines.FIGHTER_NOON}`;
    mat.onBeforeCompile=shader=>{
      Object.assign(shader.uniforms,uniforms);
      shader.vertexShader=shader.vertexShader
        .replace('#include <common>','#include <common>\nattribute vec3 sdBindPosition;\nvarying vec3 sdPosition;')
        .replace('#include <begin_vertex>','#include <begin_vertex>\nsdPosition = sdBindPosition;');
      shader.fragmentShader=shader.fragmentShader.replace('#include <common>',`#include <common>
        varying vec3 sdPosition;
        uniform sampler2D sdAtlas, sdFront;
        uniform vec3 sdOrigin;
        uniform vec2 sdView, sdFrame, sdAnchor, sdSize, sdRot;
        uniform vec4 sdRect;
        uniform float sdScale, sdAmount;
        float sdHairMask() {
          vec3 p = sdPosition - sdOrigin;
          vec2 screen = vec2(dot(p.xz, vec2(sdView.x,-sdView.y)), -p.y) * sdScale;
          vec2 projUv = screen / sdFrame + .5;
          if (any(lessThan(projUv,vec2(0.))) || any(greaterThanEqual(projUv,vec2(1.)))) return 0.;
          vec4 front = texture2D(sdFront, projUv);
          float field = dot(front.rg,vec2(65280.,255.))/65535. - .5;
          float z = dot(p.xz, sdView.yx);
          if(front.a<.5 || abs(z-field)>.0035) return 0.;
          vec2 q = screen - sdAnchor;
          vec2 uv = vec2(dot(q, vec2(sdRot.x,sdRot.y)), dot(q,vec2(-sdRot.y,sdRot.x))) / sdSize + .5;
          if(any(lessThan(uv,vec2(0.))) || any(greaterThan(uv,vec2(1.)))) return 0.;
          return texture2D(sdAtlas, sdRect.xy + uv*sdRect.zw).a;
        }
      `).replace('vec3 outgoingLight = totalDiffuse + totalSpecular + totalEmissiveRadiance;',`
        // Reweight only the shoulder of the existing specular response. Keep the
        // upper range fixed and preserve diffuse colour, stock alpha and material inputs.
        const float lobeCeiling = .25;
        vec3 shoulder = totalSpecular * clamp(vec3(1.) - totalSpecular/lobeCeiling,0.,1.);
        totalSpecular += sdAmount * sdHairMask() * shoulder;
        vec3 outgoingLight = totalDiffuse + totalSpecular + totalEmissiveRadiance;
      `);
    };
  });
  // Comparison toggles only the bound cosmetic, never pose or base materials.
  holder.userData.setDecalVisible=visible=>{uniforms.sdAmount.value=visible?option.strength:0;};
  return ()=>{for(const mat of owned)mat.dispose();};
}
