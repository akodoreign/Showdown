// Garment templates stay off-scene. Only their materials, UVs and skinned surfaces are worn.
import * as THREE from 'three';
const ART = 'art/True3d/', identity = new THREE.Matrix4();
let catalog;
function requireFit(ok, reason) { if (!ok) throw new Error('Wardrobe preview: ' + reason); }

export async function loadPreview(fighter, outfit, getScene) {
  catalog ??= fetch(ART+'wardrobe/catalog.json').then(response => {
    if (!response.ok) throw new Error(`Wardrobe catalog returned ${response.status}`);
    return response.json();
  }).then(data => { requireFit(data.version===1, 'unsupported catalog'); return data.fighters; })
    .catch(e=>{ catalog=undefined; throw e; });
  const row = (await catalog)[fighter]?.find(item => item.id===outfit);
  requireFit(row && row.file===`${ART}wardrobe/${fighter}/${outfit}.glb`, 'unknown package '+outfit);
  return {row, source:await getScene(row.file.slice(ART.length)), mount};
}

function jointMap(donor, rig, scale, indices) {
  const lookup=donor.bones.map((bone,i)=>{
    const j=indices.get(bone.name);
    requireFit(j!==undefined, 'foreign joint '+bone.name);
    const reference=rig.boneInverses[j].elements;
    requireFit(donor.boneInverses[i].elements.every((value,k)=>
      Math.abs(value*(k>=12 && k<=14 ? scale : 1)-reference[k])<2e-5), 'inverse bind '+bone.name);
    return j;
  });
  requireFit(lookup.length===rig.bones.length && new Set(lookup).size===lookup.length, 'incomplete skin');
  return lookup;
}

function mount(body, {row,source}, scale) {
  requireFit(body?.isSkinnedMesh && Number.isFinite(scale) && scale>0, 'invalid native body');
  requireFit(!source.getObjectByName('Body_Base') && !body.parent.getObjectByName('Wardrobe'), 'duplicate body or wardrobe');
  const rig=body.skeleton, indices=new Map(rig.bones.map((b,i)=>[b.name,i])), remaps=new Map();
  requireFit(indices.size===62, 'unexpected native rig');
  const holder=new THREE.Group(), geometries=[];
  holder.name='Wardrobe';holder.userData.outfit=row.id;
  const counts=new Map(row.slots.map(slot=>[slot,0]));
  const release=()=>{holder.removeFromParent();for(const g of geometries.splice(0)) g.dispose();};
  try {
    source.updateMatrixWorld(true);
    source.traverse(mesh=>{
      if (!mesh.isMesh) return;
      requireFit(mesh.isSkinnedMesh && mesh.matrixWorld.equals(identity) && mesh.bindMatrix.equals(identity), 'transformed or unskinned '+mesh.name);
      // Single primitive: node itself. Multiple primitives: GLTFLoader creates a parent group.
      // Some accessories are several distinct named mesh nodes (eyeglasses__wire-edge, etc.).
      let slot;
      for(let node=mesh;node && !slot;node=node.parent){const key=node.name.split('__')[0];if(counts.has(key)) slot=key;}
      requireFit(slot, 'unregistered slot '+mesh.name);counts.set(slot,counts.get(slot)+1);
      if (!remaps.has(mesh.skeleton)) remaps.set(mesh.skeleton,jointMap(mesh.skeleton,rig,scale,indices));
      const lookup=remaps.get(mesh.skeleton), geo=mesh.geometry.clone();geometries.push(geo);
      geo.scale(scale,scale,scale);
      const {skinIndex:joints,skinWeight:weights,position,uv}=geo.attributes;
      requireFit(joints && weights && position && joints.count===position.count && weights.count===position.count &&
        joints.itemSize===4 && weights.itemSize===4 && mesh.material && (!mesh.material.map || uv), 'incomplete primitive '+mesh.name);
      for(let i=0;i<joints.count;i++){
        let total=0;
        for(let k=0;k<4;k++){
          const j=lookup[joints.getComponent(i,k)], w=weights.getComponent(i,k);
          requireFit(j!==undefined && Number.isFinite(w) && w>=0, 'invalid influence');
          joints.setComponent(i,k,j);total+=w;
        }
        requireFit(Math.abs(total-1)<1e-3, 'invalid weights');
      }
      const piece=new THREE.SkinnedMesh(geo,mesh.material);
      piece.name='Wear_'+mesh.name;piece.userData={wardrobeSlot:slot,sourceMesh:mesh.name};
      piece.bindMode=body.bindMode;piece.bind(rig,body.bindMatrix);piece.frustumCulled=false;
      holder.add(piece);
    });
    for(const [slot,count] of counts) requireFit(count>0 && count===row.primitives[slot], 'incomplete '+slot);
    body.parent.add(holder);return release;
  } catch(error){release();throw error;}
}
