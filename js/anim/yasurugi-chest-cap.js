import { Matrix4, Vector3 } from 'three';

// Yasurugi's six abdomen/rib material stations (back/front, right to left)
// on Body_Base. Their neutral limits come from this instance's sized bind.
const stations=[[2234,8909],[93,234],[2218,9020],[4,190],[2228,9388],[75,213]];
const rigs=new WeakMap();
function bind(sprite){
  const mesh=sprite.model?.getObjectByName('Body_Base');if(!mesh?.isSkinnedMesh)return;
  const sk=mesh.skeleton, bone=n=>sk.getBoneByName(n),hip=bone('Hips'),abd=bone('Spine'),mid=bone('Spine1'),chest=bone('Spine2');
  if(!hip||abd?.parent!==hip||mid?.parent!==abd||chest?.parent!==mid)return;
  const shoulders=['Left','Right'].map(side=>bone(side+'Shoulder'));
  const trunk=new Set([abd,mid,chest,...shoulders]), children=[...chest.children.filter(n=>!shoulders.includes(n)),...shoulders.flatMap(n=>n.children)];
  const idx=n=>sk.bones.indexOf(n), bi=n=>sk.boneInverses[idx(n)], at=new Vector3(),inv=new Matrix4(), squeeze=new Matrix4(),undo=new Matrix4();
  const neutral=n=>at.setFromMatrixPosition(undo.copy(bi(n)).invert()).applyMatrix4(bi(hip)).y;
  const cap=[neutral(chest)-neutral(abd),neutral(chest)-neutral(mid)];
  const {position,skinIndex,skinWeight}=mesh.geometry.attributes;
  const points=stations.map(pair=>pair.map(i=>{
    const p=new Vector3().fromBufferAttribute(position,i).applyMatrix4(mesh.bindMatrix), links=[];
    for(let k=0;k<4;k++){
      const w=skinWeight.getComponent(i,k);if(!w)continue;
      const j=skinIndex.getComponent(i,k),b=sk.bones[j];
      links.push({b,w,core:trunk.has(b),p:p.clone().applyMatrix4(sk.boneInverses[j])});
    }
    return {links,rest:p.applyMatrix4(bi(hip)).y,h:0,rate:0};
  }));
  const changed=[abd,...children],saved=changed.map(n=>({n,mat:new Matrix4(),auto:true,world:new Matrix4()}));let applied=false;
  return {restore(){if(!applied)return;for(const s of saved){s.n.matrix.copy(s.mat);s.n.matrixAutoUpdate=s.auto;s.n.matrixWorldNeedsUpdate=true;}applied=false;},
    apply(){
      mesh.updateWorldMatrix(true,false);hip.updateWorldMatrix(true,true);inv.copy(hip.matrixWorld).invert();
      const height=n=>at.setFromMatrixPosition(n.matrixWorld).applyMatrix4(inv).y,top=height(chest),origin=(top+height(abd))*.5;
      let k=0;
      function limit(gap,allowed,rate){if(gap>allowed+1e-12)k=Math.max(k,(gap-allowed)/rate);}
      for(const [i,n] of [abd,mid].entries()){const gap=top-height(n);limit(gap,cap[i],gap);}
      for(const pair of points){for(const p of pair){p.h=p.rate=0;
        for(const l of p.links){const y=at.copy(l.p).applyMatrix4(l.b.matrixWorld).applyMatrix4(inv).y;p.h+=l.w*y;if(l.core)p.rate+=l.w*(y-origin);}}
        const [a,b]=pair;limit(b.h-a.h,b.rest-a.rest,b.rate-a.rate);
      }
      if(!k)return;
      // One-sided axial compression in the *pelvis* frame. About the current
      // chest pivot: a fall, facing reflection or jump cannot invert the rule,
      // and the original head, wrist, blade and opponent targets stay put.
      // Store local matrices, not decomposed TRS: a rotated nonuniform axial
      // scale contains shear. Do not feed these display matrices into playback.
      for(const s of saved){s.world.copy(s.n.matrixWorld);s.mat.copy(s.n.matrix);s.auto=s.n.matrixAutoUpdate;s.n.matrixAutoUpdate=false;}applied=true;
      squeeze.makeScale(1,1-k,1);squeeze.elements[13]=k*origin;
      abd.matrix.premultiply(squeeze);abd.matrixWorldNeedsUpdate=true;
      // Keep complete world frames of all upper attachments, including both
      // shoulders and the neck. Do not re-solve a two-hand grip on frozen ticks.
      undo.copy(chest.matrixWorld);chest.updateWorldMatrix(true,false);
      undo.premultiply(inv.copy(chest.matrixWorld).invert());
      for(const child of children){child.matrix.premultiply(undo);child.matrixWorldNeedsUpdate=true;}
      abd.updateWorldMatrix(false,true);
    }};
}
export function restoreYasurugiChestCap(m){for(const s of m.sprites)rigs.get(s)?.restore();}
export function applyYasurugiChestCap(m){for(const [i,s] of m.sprites.entries()){
  if(m.f[i]?.def?.id!=='yasurugi')continue;
  if(!rigs.has(s))rigs.set(s,bind(s));rigs.get(s)?.apply();
}}
