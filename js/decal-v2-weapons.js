import * as THREE from '../vendor/three.module.js';
import {weaponPlacements} from '../art/True3d/decal-v2/weapons/placements.js';

const ART=new URL('../art/True3d/decal-v2/weapons/',import.meta.url);
export const weaponDecals=Object.freeze(weaponPlacements.map(Object.freeze));

export function weaponDecalSelection(def,search=globalThis.location?.search??'') {
  if (def?.weaponDecals!=null) return def.weaponDecals;
  const query=new URLSearchParams(search);
  const weapon=query.get('weaponDecal'), common=query.get('decal');
  return weapon ?? (common==='off' || common?.startsWith('sdw-') ? common : undefined);
}

// Exact IDs are independently selectable. A conflict group has at most one active finish.
// Passing a known audition path never makes the supplied asset part of the stock loader.
export function selectWeaponDecals(path, selection, {audition=false}={}) {
  if (selection==='off' || selection===false || selection==='') return [];
  const automatic=selection==null || selection==='default';
  const ids=Array.isArray(selection)?selection:String(selection).split(',');
  const options=weaponDecals.filter(row=>row.prop===path && (!row.audition || audition));
  const candidates=automatic ? options.filter(row=>row.default) : ids.map(id=>options.find(row=>row.id===id)).filter(Boolean);
  const active=new Set();
  return candidates.filter(row=>{const key=row.exclusive ?? row.id;if(active.has(key))return false;active.add(key);return true;});
}

// Match owns the texture cache until all attached/dropped/in-flight clones have gone.
// A missing art file leaves the corresponding original surface unchanged.
export async function loadWeaponDecals(cache, def, propPaths, opts={}) {
  const selection=weaponDecalSelection(def,opts.search);
  const out=new Map();
  await Promise.all([...new Set(propPaths)].map(async prop=>{
    const rows=selectWeaponDecals(prop,selection,opts);
    if(!rows.length)return;
    const looks=(await Promise.all(rows.map(async row=>{
      if (!cache.has(row.id)) cache.set(row.id,(async()=>{
        const response=await fetch(new URL(`${row.id}.png`,ART));
        if(!response.ok)throw Error('Weapon decal image unavailable');
        const image=await createImageBitmap(await response.blob(),{colorSpaceConversion:'none',premultiplyAlpha:'none'});
        const texture=new THREE.Texture(image);
        texture.colorSpace=THREE.SRGBColorSpace;
        texture.flipY=false; // placements and the unmodified crop use top-left V
        texture.anisotropy=4;
        texture.userData.showdownWeaponId=row.id;
        texture.needsUpdate=true;
        return texture;
      })().catch(()=>null));
      const texture=await cache.get(row.id);
      return texture ? {row,texture} : null;
    }))).filter(Boolean);
    if(looks.length)out.set(prop,looks);
  }));
  return out;
}

export function disposeWeaponDecals(cache) {
  for (const texture of cache.values()) Promise.resolve(texture).then(tex=>{if(tex){tex.dispose();tex.image.close();}});
  cache.clear();
}

// Create per-actor material sources before the stock native mounting functions
// clone them. Keep the adapter alive until that actor's last world prop is removed.
export function createWeaponDecalAdapter(looksByPath) {
  const actorSources=new Map(), releases=[];
  let disposed=false;
  return {
    sourceFor(path, original) {
      const looks=looksByPath.get(path);
      if(disposed || !original || !looks?.length)return original;
      if (!actorSources.has(path)) actorSources.set(path,new WeakMap());
      const sources=actorSources.get(path);
      if(sources.has(original))return sources.get(original);
      const mounted=original.clone(true), release=mountWeaponDecals(mounted,looks);
      const result=release.meshes.length?mounted:original;
      if(release.meshes.length)releases.push(release);
      sources.set(original,result);
      return result;
    },
    dispose() {
      if(disposed)return;
      disposed=true;
      for(const release of releases)release();
      releases.length=0;actorSources.clear();
    },
  };
}

const f=n=>Number(n).toFixed(8);
const v=a=>'vec3('+a.map(f).join(',')+')';
function patch({row},i) {
  const {long,across,normal,stations,gate=.30}=row.chart;
  const first=stations[0][0],last=stations.at(-1)[0];
  const interp=stations.slice(1).map(([b,center1,width1],j)=>{
    const [a,center0,width0]=stations[j];
    return `${j?'else ':''}if (along <= ${f(b)}${j===stations.length-2?' || true':''}) {
      float t = clamp((along - (${f(a)})) / ${f(b-a)}, 0.0, 1.0);
      local = mix(vec2(${f(center0)},${f(width0)}),vec2(${f(center1)},${f(width1)}),t);
    }`;
  }).join('\n');
  return `{
    float along = dot(showdownWeaponPosition,${v(long)});
    float side = dot(showdownWeaponPosition,${v(across)});
    vec2 local=vec2(0.0,1.0);
    ${interp}
    vec2 uv = vec2((along - (${f(first)})) / ${f(last-first)}, 0.5 + (side-local.x)/local.y);
    ${row.chart.reverse?'uv.x = 1.0 - uv.x;':''}
    float face = dot(showdownWeaponLocalNormal, ${v(normal)});
    float facing = (gl_FrontFacing ? 1.0 : 0.0) * smoothstep(${f(gate)},${f(gate+.22)},face);
    float interior = step(0.0,uv.x)*step(uv.x,1.0)*step(0.0,uv.y)*step(uv.y,1.0);
    vec4 ink = texture2D(showdownWeaponTex${i},clamp(uv,0.0,1.0));
    diffuseColor.rgb=mix(diffuseColor.rgb,ink.rgb,ink.a * facing * interior * ${f(row.opacity)});
  }`;
}

// root must be an actor/visual-owned clone. No source material, texture, geometry,
// object matrix, visibility, or shared gameplay record is changed. Object3D.clone()
// naturally carries the decorated material to drops, nocked/flight art, and pickups.
export function mountWeaponDecals(root, looks=[]) {
  const originals=[], meshes=[];
  root?.traverse(mesh=>{
    if (!mesh.isMesh || !mesh.geometry?.attributes.position) return;
    const smooth=!!mesh.geometry.attributes.normal;
    const varyings='varying vec3 showdownWeaponPosition; varying vec3 showdownWeaponNormal; varying float showdownWeaponParity;';
    const decorate=source=>{
      const active=looks.filter(({row,texture})=>texture && row.meshes.includes(mesh.name) &&
        (row.material==null || row.material===source.name));
      if(!active.length)return source;
      const material=source.clone();
      const hook=source.onBeforeCompile, fingerprint=source.customProgramCacheKey();
      material.onBeforeCompile=function(shader,renderer){
        hook.call(this,shader,renderer);
        shader.vertexShader=shader.vertexShader.replace('#include <common>',`#include <common>\n${varyings}`)
          .replace('#include <begin_vertex>',`#include <begin_vertex>\nshowdownWeaponPosition=position; showdownWeaponNormal=${smooth?'normal':'vec3(0.0)'}; showdownWeaponParity=sign(determinant(mat3(modelMatrix)));`);
        const normal=smooth?'normalize(showdownWeaponNormal)':'normalize(cross(dFdx(showdownWeaponPosition),dFdy(showdownWeaponPosition))) * showdownWeaponParity * (gl_FrontFacing ? 1.0 : -1.0)';
        const declarations=active.map(({texture},i)=>{
          shader.uniforms[`showdownWeaponTex${i}`]={value:texture};return `uniform sampler2D showdownWeaponTex${i};`;
        });
        shader.fragmentShader=shader.fragmentShader.replace('#include <common>',`#include <common>\n${varyings}\n${declarations.join('\n')}`)
          .replace('#include <map_fragment>',`#include <map_fragment>\nvec3 showdownWeaponLocalNormal=${normal};\n${active.map(patch).join('\n')}`);
      };
      material.customProgramCacheKey=()=>`${fingerprint}|weapon-v2:${smooth}:${active.map(({row})=>row.id).join(',')}`;
      return material;
    };
    const previous=mesh.material;
    const current=Array.isArray(previous)?previous.map(decorate):decorate(previous);
    const owned=Array.isArray(previous)?current.filter((mat,i)=>mat!==previous[i]):current===previous?[]:[current];
    if(!owned.length)return;
    originals.push({mesh,previous,current,owned});meshes.push(mesh.name);mesh.material=current;
  });
  let disposed=false;
  const release=()=>{
    if(disposed)return;
    disposed=true;
    for(const {mesh,previous,current,owned} of originals){
      if(mesh.material===current)mesh.material=previous;
      owned.forEach(mat=>mat.dispose());
    }
  };
  release.meshes=meshes;
  return release;
}
