import {MathUtils, Quaternion, Vector3} from 'three';

// Both retargets kink, but at different pivots. Values are fitted independently
// on each installed skin and the grounded contact plane, not a roster-wide rule.
const fits={
  chihaya:{body:'1da1c82f57bd9ae2a0f22147feef142e9e9619e43db0ed128f4705d5759d729f',spine:.22,neck:.75,head:.55,collar:.72,settle:.29,followTilt:false},
  sachiko:{body:'7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4',spine:.42,neck:.86,head:.68,collar:.68,settle:-.47,followTilt:true}
};
const take='d6b23b4011b120dc7267b63014499f4290815c15ff57c9a3ab2b754e4ef93fc0'; // Standing Death Left 01
const identity=new Quaternion();
const chain=['Spine','Spine1','Spine2','Neck','Head'];
const driven=['Hips',...chain,'LeftUpLeg','RightUpLeg','LeftShoulder','RightShoulder','LeftArm','RightArm'];

// Fit only the in-match ground KO binding. The shared record, motion-library
// audition, root travel and key times stay original. Chihaya's spine pivots
// alternate fore/aft: the donor's +93/-80/+84 degree resting bend pulls her
// abdomen apart even though the composed chest heading looks reasonable.
export function fitGroundKO(id,model,record){
  const fit=fits[id];
  if(!fit || record.targetSha256!==fit.body || record.source?.sha256!==take)return record;
  const byName=new Map(record.clip.tracks.map(t=>[t.name,t]));
  const originals=driven.map(n=>byName.get(n+'.quaternion'));
  const times=originals[0]?.times;
  if(!times || originals.some(t=>!t||t.values.length!==4*times.length||t.times.length!==times.length||!t.times.every((v,i)=>v===times[i])))return record;
  const channels=originals.map(t=>({...t,values:t.values.slice()}));
  const [hip,a,b,c,neck,head,leftThigh,rightThigh,leftCollar,rightCollar,leftArm,rightArm]=driven.map(()=>new Quaternion());
  const rotations=[hip,a,b,c,neck,head,leftThigh,rightThigh,leftCollar,rightCollar,leftArm,rightArm];
  const oldHip=new Quaternion(),chest=new Quaternion(),share=new Quaternion(),delta=new Quaternion(),oldCollar=new Quaternion();
  const offsets=chain.map(n=>model.getObjectByName(n).position),ray=new Vector3(),tmp=new Vector3(),axis=new Vector3(),basis=new Quaternion();
  for(let k=0;k<times.length;k++){
    const j=k*4;rotations.forEach((q,i)=>q.fromArray(originals[i].values,j).normalize());
    oldHip.copy(hip);chest.copy(a).multiply(b).multiply(c);
    // Carry the fall on the pelvis instead of folding the skin at staggered
    // pivots. Keep the same chest and leg orientations before floor settling.
    share.identity().slerp(chest,fit.spine/3);a.copy(share);b.copy(share);c.copy(share);
    hip.multiply(chest).multiply(delta.copy(a).multiply(b).multiply(c).invert());
    neck.slerp(identity,fit.neck);head.slerp(identity,fit.head);
    for(const [collar,arm] of [[leftCollar,leftArm],[rightCollar,rightArm]]){
      oldCollar.copy(collar);collar.slerp(identity,fit.collar);
      arm.premultiply(delta.copy(collar).invert().multiply(oldCollar));
    }
    // Settle toward the floor along this key's actual pelvis-to-head ray,
    // before foot/whole-body support is evaluated by nativePose.
    ray.set(0,0,0);basis.copy(hip);
    for(let i=0;i<chain.length;i++){
      ray.add(tmp.copy(offsets[i]).applyQuaternion(basis));basis.multiply(rotations[i+1]);
    }
    axis.set(ray.z,0,-ray.x).normalize();
    delta.copy(hip).invert().multiply(oldHip);
    if(fit.followTilt){leftThigh.premultiply(delta);rightThigh.premultiply(delta);}
    hip.premultiply(delta.setFromAxisAngle(axis,fit.settle*MathUtils.smoothstep(times[k],.72,1.14)));
    if(!fit.followTilt){delta.copy(hip).invert().multiply(oldHip);leftThigh.premultiply(delta);rightThigh.premultiply(delta);}
    rotations.forEach((q,i)=>q.normalize().toArray(channels[i].values,j));
  }
  const fitted=new Map(channels.map(t=>[t.name,t]));
  return {...record,clip:{...record.clip,tracks:record.clip.tracks.map(t=>fitted.get(t.name)??t)}};
}

// A lethal launcher can capture the standing kodachi overlay, including its
// opposing spine bends, as the entry to the public fall. Use the existing KO
// base core for that entry only; do not retune Chihaya's ordinary idle.
export function fitKOEntry(player,entry,base){
  const index=name=>player.bones.indexOf(player.byName.get(name));
  const pivots=player.visual.f.def.id==='sachiko'?['Spine2','Neck']:['Spine','Spine1'];
  if(entry.angles[index(pivots[0])].angleTo(entry.angles[index(pivots[1])])<=Math.PI/2)return;
  for(const name of chain){const i=index(name);entry.angles[i].copy(base.angles[i]);}
}

// The public/launch recovery bank uses separate neck and skull directions.
// Keep both moving but do not double the forward nod on this off-axis rig.
export function fitFallNeck(id,neck,head){const fit=fits[id];neck.slerp(identity,fit.neck);head.slerp(identity,fit.head);}
