import {Quaternion,Euler} from 'three';
const BODY='1da1c82f57bd9ae2a0f22147feef142e9e9619e43db0ed128f4705d5759d729f',TAKE='bfecf75bb2afcb7d441a6235b3758728b9a4939f8df8cc85651a05cbd95dfef4';
// Match-only timeout loss. Chihaya's alternating-depth pivots magnify the
// donor's counter-rotated trunk. Preserve a bowed defeat posture and both
// upper-arm and thigh headings, without stretching the surface between pivots.
export function fitChihayaDefeated(id,record){
 if(id!=='chihaya'||record.source?.sha256!==TAKE||record.targetSha256!==BODY)return record;
 const names=['Hips','Spine','Spine1','Spine2','Neck','Head','LeftUpLeg','RightUpLeg','LeftShoulder','RightShoulder','LeftArm','RightArm'];
 const originals=names.map(n=>record.clip.tracks.find(t=>t.name===n+'.quaternion')),times=originals[0]?.times;
 if(!times||originals.some(t=>!t||t.values.length!==4*times.length||t.times.length!==times.length||!times.every((v,i)=>v===t.times[i])))return record;
 const tracks=originals.map(t=>({...t,values:t.values.slice()})),qs=names.map(()=>new Quaternion());
 const [hip,a,b,c,neck,head,L,R,lc,rc,la,ra]=qs,carry=new Quaternion(),old=new Quaternion(),chest=new Quaternion(),q=new Quaternion(),identity=new Quaternion(),e=new Euler(0,0,0,'YXZ');
 for(let i=0;i<times.length;i++){
  const j=4*i;qs.forEach((v,k)=>v.fromArray(originals[k].values,j).normalize());old.copy(hip);chest.copy(hip).multiply(a).multiply(b).multiply(c);
  e.setFromQuaternion(hip,'YXZ');e.x*=.12;hip.setFromEuler(e);
  q.copy(hip).invert().multiply(old);L.premultiply(q);R.premultiply(q);
  q.copy(hip).invert().multiply(chest);a.identity().slerp(q,.42/3);b.copy(a);c.copy(a);
  carry.copy(hip).multiply(a).multiply(b).multiply(c).invert().multiply(chest);
  neck.slerp(identity,.62);head.slerp(identity,.35);head.premultiply(q.identity().slerp(carry,.08));
  for(const [collar,arm] of [[lc,la],[rc,ra]]){old.copy(collar);collar.slerp(identity,.6);arm.premultiply(q.copy(collar).invert().multiply(carry).multiply(old));}
  qs.forEach((v,k)=>v.normalize().toArray(tracks[k].values,j));
 }
 const fitted=new Map(tracks.map(t=>[t.name,t]));return {...record,clip:{...record.clip,tracks:record.clip.tracks.map(t=>fitted.get(t.name)??t)}};
}
