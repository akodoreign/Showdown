// Registered garment detail on the existing skinned surface. Never changes its UVs, alpha, or texture.
import {BufferAttribute, LinearFilter, NearestFilter, SRGBColorSpace, Texture, Vector3, Vector4} from 'three';
const ROOT='art/True3d/decal-v2/outfits/';
export function createOutfitDecalCache() {
  const files=new Map(), owned=new Set(); let closed=false;
  return {files,owned,get closed(){return closed;},dispose(){
    closed=true; for(const tex of owned){tex.dispose();tex.image.close();} owned.clear();files.clear();
  }};
}
async function readManifest() {
  const r=await fetch(ROOT+'placements.json');
  if(!r.ok)throw Error('Missing outfit decal placements');
  const m=await r.json(); if(m.version!==1)throw Error('Unknown outfit decal placements');return m;
}
async function readTexture(path,isColor) {
  const r=await fetch(ROOT+path); if(!r.ok)throw Error(`Missing outfit decal file ${path}`);
  const image=await createImageBitmap(await r.blob(),{premultiplyAlpha:'none',colorSpaceConversion:'none'});
  const texture=new Texture(image);texture.flipY=false;
  texture.generateMipmaps=false;texture.minFilter=texture.magFilter=isColor?LinearFilter:NearestFilter;
  if(isColor)texture.colorSpace=SRGBColorSpace;
  texture.needsUpdate=true;return texture;
}
export async function loadOutfitDecal(cache,def,wardrobe) {
  if(!wardrobe || cache.closed)return null;
  const q=new URLSearchParams(globalThis.location?.search);
  const broad=def.decals ?? q.get('decal');
  const id=def.outfitDecal ?? q.get('outfitDecal') ?? (broad==='off' || /^(TX|ED|LY|AR)\d\d$/.test(broad??'') ? broad : 'auto');
  if(id==='off')return null;
  try {
    const m=await (cache.manifest??=readManifest());
    const key=`${wardrobe.fighter}/${wardrobe.row.id}`;
    const choice=id==='auto'?m.defaults[key]:id;
    const fit=Object.hasOwn(m.options,choice)?m.options[choice]:null;
    if(!fit || def.id!==wardrobe.fighter || fit.outfit!==key || fit.package!==wardrobe.row.file || fit.glbSha256!==wardrobe.row.sha256)return null;
    const tex=(file,color)=>{
      if(!cache.files.has(file))cache.files.set(file,readTexture(file,color).then(t=>{
        if(cache.closed){t.dispose();t.image.close();throw Error('Outfit decal cache already closed');}
        cache.owned.add(t);return t;
      }));
      return cache.files.get(file);
    };
    const [atlas,depth]=await Promise.all([tex(fit.atlas,true),tex(fit.depth,false)]);
    return {id:choice,fit,atlas,depth};
  } catch(e){console.warn('Showdown outfit decal skipped:',e.message);return null;}
}

const binding='sdOutfitBind';
export function mountOutfitDecal(holder,loaded,scale) {
  if(!holder || !loaded || !Number.isFinite(scale) || scale<=0)return null;
  const {id,fit,atlas,depth}=loaded;
  if(holder.userData.outfit!==fit.outfit.split('/')[1])return null;
  // Match native registered slot and original primitive cardinality, not a fabric material shared by other pieces.
  const candidates=holder.children.filter(o=>o.isSkinnedMesh && o.userData.wardrobeSlot===fit.slot && o.material?.isMeshStandardMaterial && o.geometry.attributes.uv);
  if(candidates.length!==fit.vertices.length || !candidates.every((o,i)=>o.geometry.attributes.position.count===fit.vertices[i] && o.material.name===fit.materials[i] && !o.geometry.hasAttribute(binding)))return null;
  const uniforms={
    sdOutfitAtlas:{value:atlas},sdOutfitDepth:{value:depth},
    sdOutfitRight:{value:new Vector3(...fit.right)},sdOutfitFwd:{value:new Vector3(...fit.forward)},
    sdOutfitBox:{value:new Vector4(...fit.box)},sdOutfitRect:{value:new Vector4(...fit.rect)},
    sdOutfitTurn:{value:new Vector4(...fit.turn)},sdOutfitZ:{value:new Vector3(...fit.z)},
    sdOutfitStrength:{value:fit.opacity},sdOutfitWinding:{value:fit.facing}
  };
  const owned=[];
  for(const mesh of candidates){
    const g=mesh.geometry,p=g.attributes.position, arr=new Float32Array(p.count*3);
    for(let i=0;i<p.count;i++)arr.set([p.getX(i)/scale,p.getY(i)/scale,p.getZ(i)/scale],i*3);
    g.setAttribute(binding,new BufferAttribute(arr,3));
    const stock=mesh.material,mat=stock.clone();mesh.material=mat;
    mesh.userData.outfitDecalV2=id;
    owned.push([mesh,stock,mat]);
    mat.customProgramCacheKey=()=>`showdown-outfit-v2:${!!mat.defines.FIGHTER_NOON}`;
    mat.onBeforeCompile=shader=>{
      Object.assign(shader.uniforms,uniforms);
      shader.vertexShader=shader.vertexShader.replace('#include <common>',`#include <common>\nattribute vec3 ${binding};\nvarying vec3 sdOutfitLocal;`).replace('#include <begin_vertex>',`#include <begin_vertex>\nsdOutfitLocal=${binding};`);
      shader.fragmentShader=shader.fragmentShader.replace('#include <common>',`#include <common>
        varying vec3 sdOutfitLocal;
        uniform sampler2D sdOutfitAtlas, sdOutfitDepth;
        uniform vec3 sdOutfitRight, sdOutfitFwd, sdOutfitZ;
        uniform vec4 sdOutfitBox, sdOutfitRect, sdOutfitTurn;
        uniform float sdOutfitStrength, sdOutfitWinding;
        vec4 sdOutfitPigment() {
          // The four explicitly pinned cape fits have inward native winding.
          // Their physically outward stock side is the raster back side.
          if (sdOutfitStrength <= 0. || (sdOutfitWinding > 0. ? !gl_FrontFacing : gl_FrontFacing)) return vec4(0.);
          vec3 p=sdOutfitLocal;
          vec2 s=vec2(dot(p,sdOutfitRight),-p.y);
          vec2 d=(s-sdOutfitBox.xy)*sdOutfitBox.zw;
          if(any(lessThan(d,vec2(0.))) || any(greaterThanEqual(d,vec2(1.))))return vec4(0.);
          vec4 top=texture2D(sdOutfitDepth,d);
          float front=sdOutfitZ.x + dot(top.rg,vec2(65280.,255.))/65535.*sdOutfitZ.y;
          if(top.a<.5 || abs(dot(p,sdOutfitFwd)-front)>sdOutfitZ.z)return vec4(0.);
          vec2 q=d-.5;
          vec2 stamp=vec2(dot(q,sdOutfitTurn.xy),dot(q,sdOutfitTurn.zw))+.5;
          if(any(lessThan(stamp,vec2(0.))) || any(greaterThan(stamp,vec2(1.))))return vec4(0.);
          return texture2D(sdOutfitAtlas,sdOutfitRect.xy+stamp*sdOutfitRect.zw);
        }
      `).replace('#include <map_fragment>',`#include <map_fragment>
        vec4 fabricDecal=sdOutfitPigment();
        diffuseColor.rgb = mix(diffuseColor.rgb,fabricDecal.rgb,fabricDecal.a*sdOutfitStrength);
      `);
    };
  }
  return {meshes:candidates,setVisible(value){uniforms.sdOutfitStrength.value=value?fit.opacity:0;},dispose(){
    for(const [mesh,stock,mat] of owned.splice(0)){
      mesh.material=stock;mesh.geometry.deleteAttribute(binding);delete mesh.userData.outfitDecalV2;mat.dispose();
    }
  }};
}
