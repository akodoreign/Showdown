import { Matrix4, Vector3 } from 'three';

// Bind material stations on Yasurugi's installed Body_Base. The six waist
// pairs sample both sides and center, at the back and front. Collar, throat,
// nape and jaw stations independently bound the two rises above the chest.
const waist=[[2234,8909],[93,234],[2218,9020],[4,190],[2228,9388],[75,213]];
const collar=[[8630,8535],[455,2395],[8535,8603],[2395,5608],[8630,8603],[455,5608]];
const rigs=new WeakMap();
function bind(s){
  const mesh=s.model?.getObjectByName('Body_Base');if(!mesh?.isSkinnedMesh)return;
  const sk=mesh.skeleton,bone=n=>sk.getBoneByName(n), hip=bone('Hips'),abd=bone('Spine'),mid=bone('Spine1'),ch=bone('Spine2'),neck=bone('Neck'),head=bone('Head');
  if(!hip||abd?.parent!==hip||mid?.parent!==abd||ch?.parent!==mid||neck?.parent!==ch||head?.parent!==neck)return;
  const shoulders=['Left','Right'].map(k=>bone(k+'Shoulder')),arms=['Left','Right'].map(k=>bone(k+'Arm'));
  if(arms.some((a,i)=>!a||a.parent!==shoulders[i]))return;
  const idx=n=>sk.bones.indexOf(n),bi=n=>sk.boneInverses[idx(n)],v=new Vector3(),inv=new Matrix4(),mat=new Matrix4(),delta=new Vector3();
  const neutral=(n,frame)=>v.setFromMatrixPosition(mat.copy(bi(n)).invert()).applyMatrix4(bi(frame)).y;
  const pivot=[neutral(ch,hip)-neutral(abd,hip),neutral(ch,hip)-neutral(mid,hip)];
  const n0=neutral(neck,ch),h0=neutral(head,ch);
  const {position,skinIndex,skinWeight}=mesh.geometry.attributes;
  function station(i,frame){const p=new Vector3().fromBufferAttribute(position,i).applyMatrix4(mesh.bindMatrix),links=[];
    let upper=0,nw=0,hw=0;
    for(let k=0;k<4;k++){const w=skinWeight.getComponent(i,k);if(!w)continue;
      const j=skinIndex.getComponent(i,k),b=sk.bones[j],low=b===abd||b===mid,cap=b===ch||shoulders.includes(b);
      if(b===mid||cap)upper+=w;if(b===head||b===neck)nw+=w;if(b===head)hw+=w;
      links.push({b,w,low,cap,p:p.clone().applyMatrix4(sk.boneInverses[j])});}
    return {i,links,upper,nw,hw,rest:p.applyMatrix4(bi(frame)).y,h:0,rate:0};}
  const pairs=waist.map(pair=>pair.map(i=>station(i,hip))),rim=collar.map(pair=>pair.map(i=>station(i,ch)));
  const saved=[abd,mid,ch,...arms,neck,head].map(n=>({n,local:new Matrix4(),world:new Matrix4(),auto:true}));
  const height=n=>v.setFromMatrixPosition(n.matrixWorld).applyMatrix4(inv).y;
  const skinHeight=p=>mesh.getVertexPosition(p.i,v).applyMatrix4(mesh.matrixWorld).applyMatrix4(inv).y;
  function shift(n,frame,dy){ // move a local matrix along the reference frame's up (including mirrored world transforms)
    mat.copy(n.parent.matrixWorld).invert().multiply(frame.matrixWorld);const e=mat.elements,t=n.matrix.elements;
    t[12]+=e[4]*dy;t[13]+=e[5]*dy;t[14]+=e[6]*dy;n.matrixWorldNeedsUpdate=true;n.updateWorldMatrix(false,true);}
  function limitNeck(){
    // Chest axes now form a rigid anatomical frame, even when upside down.
    // Translation only; the sampled skull/neck rotation and attached hair,
    // helmet or face keep their turns and chin tuck.
    inv.copy(ch.matrixWorld).invert();const nh=height(neck),hh=height(head);
    let downN=Math.max(0,nh-n0),downH=Math.max(0,hh-nh-(h0-n0));
    for(const [a,b] of rim){
      const e=skinHeight(b)-skinHeight(a)-(b.rest-a.rest),dn=b.nw-a.nw,dh=b.hw-a.hw,remain=e-dn*downN-dh*downH;
      // Both sensitivities are nonnegative on these bind stations, so later
      // half-space projections cannot undo an earlier bound.
      if(remain>1e-10){const t=remain/(dn*dn+dh*dh);downN+=t*dn;downH+=t*dh;}}
    // Follow the native cervical curve as the skull settles, instead of
    // flattening the nape straight into the shoulder on recoil. Bound the
    // transverse travel independently; the signed vertical limit is exact.
    function retract(n,dy){if(!dy)return;
      const parent=n.parent,e=mat.copy(inv).multiply(n.matrixWorld).elements;
      delta.set(e[12],e[13],e[14]);mat.copy(inv).multiply(parent.matrixWorld);
      delta.sub(v.setFromMatrixPosition(mat));const f=-1.4*dy/Math.max(.04,delta.y);
      delta.set(delta.x*f,0,delta.z*f).clampLength(0,.035);delta.y=-dy;
      const m=mat.copy(parent.matrixWorld).invert().multiply(ch.matrixWorld).elements;
      const dx=delta.x, dz=delta.z, t=n.matrix.elements;
      t[12]+=m[0]*dx-m[4]*dy+m[8]*dz;t[13]+=m[1]*dx-m[5]*dy+m[9]*dz;t[14]+=m[2]*dx-m[6]*dy+m[10]*dz;
      n.updateWorldMatrix(false,true);
    }
    retract(neck,downN);retract(head,downH);
  }
  let applied=false;
  return {restore(){if(!applied)return;for(const a of saved){a.n.matrix.copy(a.local);a.n.matrixAutoUpdate=a.auto;a.n.matrixWorldNeedsUpdate=true;}applied=false;},apply(){
    // SkinnedMesh.updateMatrixWorld refreshes its attached bind inverse;
    // Object3D.updateWorldMatrix alone leaves it from the last rendered frame.
    mesh.updateWorldMatrix(true,false);mesh.updateMatrixWorld(true);hip.updateWorldMatrix(true,true);inv.copy(hip.matrixWorld).invert();
    const top=height(ch),origin=(top+height(abd))*.5;
    let pivotK=0,k=0,extra=0;
    for(const [i,n] of [abd,mid].entries()){const gap=top-height(n);if(gap>pivot[i])pivotK=Math.max(pivotK,1-pivot[i]/gap);}
    for(const pair of pairs){for(const p of pair){p.h=skinHeight(p);p.rate=0;for(const l of p.links){
      const y=v.copy(l.p).applyMatrix4(l.b.matrixWorld).applyMatrix4(inv).y;
      if(l.low)p.rate+=l.w*(y-origin);else if(l.cap)p.rate+=l.w*(top-origin);}}
      const [a,b]=pair,e=(b.h-a.h)-(b.rest-a.rest),rate=b.rate-a.rate;if(e>0&&rate>0)k=Math.max(k,e/rate);}
    // Never collapse or invert the waist to meet a skin constraint. If a
    // posed station has too little axial response, use the positive difference
    // in upper-spine weights to finish with a rigid downward translation.
    k=Math.max(pivotK,Math.min(k,.75));
    for(const [a,b] of pairs){const e=b.h-a.h-(b.rest-a.rest)-k*(b.rate-a.rate);if(e>1e-9)extra=Math.max(extra,e/(b.upper-a.upper));}
    for(const a of saved){a.local.copy(a.n.matrix);a.world.copy(a.n.matrixWorld);a.auto=a.n.matrixAutoUpdate;a.n.matrixAutoUpdate=false;}applied=true;
    if(k||extra){
      // The lumbar section shortens in pelvis space. Carry the WHOLE upper
      // cage rigidly: don't trade a shorter waist for an elongated neck. The
      // equipped hands, both arms and all weapon targets keep their world poses.
      mat.makeScale(1,1-k,1);mat.elements[13]=k*origin;abd.matrix.premultiply(mat);abd.updateWorldMatrix(false,true);
      if(extra)shift(mid,hip,-extra);
      delta.setFromMatrixColumn(hip.matrixWorld,1).multiplyScalar(k*(origin-top)-extra);
      for(const a of saved.slice(2,5)){const n=a.n;mat.copy(a.world);if(n===ch){mat.elements[12]+=delta.x;mat.elements[13]+=delta.y;mat.elements[14]+=delta.z;}
        n.matrix.copy(n.parent.matrixWorld).invert().multiply(mat);n.updateWorldMatrix(false,true);}
    }
    limitNeck();
  }};
}
export function restoreYasurugiChestCap(m){for(const s of m.sprites)rigs.get(s)?.restore();}
export function applyYasurugiChestCap(m){for(const [i,s] of m.sprites.entries()){
  if(m.f[i]?.def?.id!=='yasurugi')continue;
  if(!rigs.has(s))rigs.set(s,bind(s));rigs.get(s)?.apply();
}}
