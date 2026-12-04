import * as THREE from 'three';
import {portraitBodies} from './portrait-hair-index.js';

export async function loadPortraitHair(row,getScene,wardrobe) {
  if(portraitBodies[row.id]!==row.glb_sha256 || !Object.hasOwn(portraitBodies,row.id))return null;
  const legacyCourier=row.id==='mitsue' && wardrobe?.row.id==='04-rooftop-courier' && wardrobe.row.sha256==='8f1077dd8a4336320ae845c29b9697d4c979caf503da1bb5eb1f7c2fdf4f3240';
  try{return await getScene(`hair/${row.id}/${legacyCourier?'courier-previous':'portrait'}.glb`);}catch(e){console.warn(`Portrait hair unavailable: ${row.id}`,e);return null;}
}

export async function loadSignatureBand(row,wardrobe,getScene){
  const slot={sachiko:'red-headband',shizue:'headband'}[row.id];
  if(!slot||row.glb_sha256!==portraitBodies[row.id]||wardrobe&&!wardrobe.row.slots.includes(slot))return null;
  try{return await getScene(`hair/${row.id}/signature-band.glb`);}catch(e){console.warn('Stock band unavailable',e);return null;}
}
export function mountPortraitHair(body,source,scale,band,wardrobe,fit) {
  if(!source)return;
  const rig=body.skeleton,index=rig.bones.findIndex(b=>b.name==='Head');
  if(index<0)throw new Error('Missing native Head');
  const holder=new THREE.Group(),pieces=source.clone(true),owned=new Set(),materials=new Map(),textures=new Map();
  holder.name='PortraitHair';holder.add(pieces);
  if(band&&!wardrobe){const extra=band.clone(true);extra.name='SignatureHeadband';pieces.add(extra);}
  if(band&&wardrobe&&fit){
    let dye;band.traverse(m=>{if(m.isMesh&&!dye)dye=m.material.clone();if(m.isMesh&&m.userData.bandTrim)pieces.add(m.clone());});
    if(dye){owned.add(dye);if(dye.map){dye.map=dye.map.clone();dye.map.needsUpdate=true;owned.add(dye.map);}for(const m of wardrobe.children)if(['red-headband','headband'].includes(m.userData.wardrobeSlot))m.material=dye;}
  }
  // The exported vertices use native bind coordinates, not a donor skeleton or grid offset.
  holder.matrixAutoUpdate=false;holder.matrix.copy(rig.boneInverses[index]).scale(new THREE.Vector3(scale,scale,scale));
  pieces.traverse(m=>{if(!m.isMesh)return;
    m.geometry=m.geometry.clone();owned.add(m.geometry);
    if(!materials.has(m.material)){const mat=m.material.clone();owned.add(mat);materials.set(m.material,mat);
      for(const [key,v] of Object.entries(mat))if(v?.isTexture){if(!textures.has(v)){const t=v.clone();t.needsUpdate=true;textures.set(v,t);owned.add(t);}mat[key]=textures.get(v);}
    }m.material=materials.get(m.material);
  });rig.bones[index].add(holder);
  return ()=>{holder.removeFromParent();for(const o of owned)o.dispose();owned.clear();};
}
