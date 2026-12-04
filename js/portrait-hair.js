import * as THREE from 'three';
import {portraitBodies} from './portrait-hair-index.js';

export async function loadPortraitHair(row,getScene) {
  if(portraitBodies[row.id]!==row.glb_sha256 || !Object.hasOwn(portraitBodies,row.id))return null;
  try{return await getScene(`hair/${row.id}/portrait.glb`);}catch(e){console.warn(`Portrait hair unavailable: ${row.id}`,e);return null;}
}

export function mountPortraitHair(body,source,scale) {
  if(!source)return;
  const rig=body.skeleton,index=rig.bones.findIndex(b=>b.name==='Head');
  if(index<0)throw new Error('Missing native Head');
  const holder=new THREE.Group(),pieces=source.clone(true),owned=new Set(),materials=new Map(),textures=new Map();
  holder.name='PortraitHair';holder.add(pieces);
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
