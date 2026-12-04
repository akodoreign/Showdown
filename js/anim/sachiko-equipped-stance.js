import {MathUtils, Matrix4, Quaternion, Vector3} from 'three';

// Match presentation only. Keep the sampled native stance and mounted swing as the
// baseline every tick, including repeated renders during hitstop. Never feed the
// display correction into attack history, grip solving, gaze, menu or clip preview.
const rigs = new WeakMap();
function makeRig(s) {
  const model=s.model, bone=n=>model.getObjectByName(n), hip=bone('Hips');
  const spine=bone('Spine'), mid=bone('Spine1'), chest=bone('Spine2'), club=bone('Held_Tetsubo');
  if(!hip || spine?.parent!==hip || mid?.parent!==spine || chest?.parent!==mid || !club)return;
  const shoulders=['Left','Right'].map(k=>bone(k+'Shoulder'));
  const legs=['Left','Right'].map(k=>['UpLeg','Leg','Foot'].map(n=>bone(k+n)));
  if(shoulders.some(b=>!b)||legs.some(([u,k,a])=>!u||k?.parent!==u||a?.parent!==k))return;
  const changed=[hip,spine,mid,...legs.flat(),club];
  const saved=changed.map(()=>[new Vector3(),new Quaternion(),new Vector3()]);
  const vectors=[],quats=[];let vi,qi;
  const v=()=>vectors[vi++]??(vectors[vi-1]=new Vector3());
  const q=()=>quats[qi++]??(quats[qi-1]=new Quaternion());
  const pos=b=>model.worldToLocal(b.getWorldPosition(v()));
  const rot=b=>{const r=q().identity();for(let p=b;p&&p!==model;p=p.parent)r.premultiply(p.quaternion);return r;};
  function turn(b,delta){const p=rot(b.parent);b.quaternion.premultiply(q().copy(p).invert().multiply(delta).multiply(p)).normalize();b.updateWorldMatrix(false,true);}
  function aim(b,from,to){if(from.lengthSq()>1e-14&&to.lengthSq()>1e-14)turn(b,q().setFromUnitVectors(from.normalize(),to.normalize()));}
  const oldChest=new Matrix4(),oldClub=new Matrix4(),placed=new Matrix4();
  const rig={w:0,applied:false,tick:null,restore(){
    if(!rig.applied)return;
    changed.forEach((n,i)=>{n.position.copy(saved[i][0]);n.quaternion.copy(saved[i][1]);n.scale.copy(saved[i][2]);});
    model.updateWorldMatrix(true,true);rig.applied=false;
  },apply(f,w){
    vi=qi=0;model.updateWorldMatrix(true,true);
    changed.forEach((n,i)=>{saved[i][0].copy(n.position);saved[i][1].copy(n.quaternion);saved[i][2].copy(n.scale);});
    oldChest.copy(chest.matrixWorld);oldClub.copy(club.matrixWorld);
    const feet=legs.map(([u,k,a])=>({at:pos(a),k:pos(k),u:pos(u),r:rot(a)}));
    const H=hip.getWorldPosition(v()),S=shoulders[0].getWorldPosition(v()).lerp(shoulders[1].getWorldPosition(v()),.5);
    const pitch=Math.atan2(f.facing*(S.x-H.x),S.y-H.y),tilt=.83*w*MathUtils.clamp(pitch-MathUtils.degToRad(1.2),0,MathUtils.degToRad(12));
    const O=model.worldToLocal(v().copy(H));
    const up=model.worldToLocal(v().copy(H).add(v().set(0,1,0))).sub(O).normalize();
    const forward=model.worldToLocal(v().copy(H).add(v().set(f.facing,0,0))).sub(O).normalize();
    const axis=v().crossVectors(forward,up).normalize(),dp=v().copy(up).multiplyScalar(.047*w).addScaledVector(forward,.015*w);
    // Cap the hip rise at the first supporting leg's soft-knee limit. A leg
    // already straighter than that in the source pose is never straightened further.
    let alpha=1;
    for(const {u,k,at} of feet){const l=u.distanceTo(k),s=k.distanceTo(at),r=Math.sqrt(l*l+s*s+2*l*s*Math.cos(MathUtils.degToRad(19)));
      const d=v().subVectors(u,at),cap=Math.max(d.length(),r);if(v().copy(d).add(dp).length()>cap){const aa=dp.lengthSq(),bb=d.dot(dp);
        alpha=Math.min(alpha,Math.max(0,(-bb+Math.sqrt(Math.max(0,bb*bb+aa*(cap*cap-d.lengthSq()))))/aa));}}
    hip.position.copy(hip.parent.worldToLocal(model.localToWorld(pos(hip).addScaledVector(dp,alpha))));hip.updateWorldMatrix(false,true);
    turn(spine,q().setFromAxisAngle(axis,.64*tilt));turn(mid,q().setFromAxisAngle(axis,.36*tilt));
    legs.forEach(([u,k,a],i)=>{const old=feet[i],origin=pos(u),start=pos(k),end=pos(a),l=origin.distanceTo(start),s=start.distanceTo(end);
      const ray=v().subVectors(old.at,origin),d=ray.length();if(d<1e-7)return;ray.normalize();
      const oldRay=v().subVectors(old.at,old.u).normalize(),pole=v().subVectors(old.k,old.u);
      pole.addScaledVector(oldRay,-pole.dot(oldRay)).applyQuaternion(q().setFromUnitVectors(oldRay,ray)).normalize();
      const along=(d*d+l*l-s*s)/(2*d),goal=v().copy(origin).addScaledVector(ray,along).addScaledVector(pole,Math.sqrt(Math.max(0,l*l-along*along)));
      aim(u,start.sub(origin),goal.sub(origin));const joint=pos(k);aim(k,pos(a).sub(joint),v().subVectors(old.at,joint));
      a.quaternion.copy(rot(k).invert().multiply(old.r)).normalize();a.updateWorldMatrix(false,true);
    });
    // Both hands are already seated. Transfer the same rigid chest motion to
    // the model-parented club; no change to authored grip, shaft roll or fingers.
    placed.copy(club.parent.matrixWorld).invert().multiply(chest.matrixWorld).multiply(oldChest.invert()).multiply(oldClub);
    placed.decompose(club.position,club.quaternion,club.scale);model.updateWorldMatrix(true,true);rig.applied=true;
  }};return rig;
}

export function restoreEquippedStance(match){for(const s of match.sprites)rigs.get(s)?.restore();}
export function applyEquippedStance(match){for(const [i,s] of match.sprites.entries()){
  const f=match.f[i];if(f?.def?.id!=='sachiko'||!s?.model)continue;
  let r=rigs.get(s);if(!r){r=makeRig(s);if(!r)continue;rigs.set(s,r);}
  if(match.phase!=='fight'||f.disarmed||!f.grounded||f.hp<=0||match.grasp){r.w=0;r.tick=null;continue;}
  const other=match.f[1-i],standingGuard=!f.intent?.down&&(f.state==='blockstun'||(f.state==='walk'&&f.intent?.x<0&&other?.state==='attack'&&Math.abs(f.x-other.x)<2.4&&Math.abs((f.z??0)-(other.z??0))<.7));
  const stand=f.state==='idle'||standingGuard,entry=f.state==='attack'&&['light','medium'].includes(f.move?.name)&&f.mf<4;
  if(!stand&&!entry){r.w=0;r.tick=null;continue;}
  if(r.tick!==match.pf){r.w=stand?Math.min(1,r.w+.125):Math.max(0,r.w-.25);r.tick=match.pf;}
  if(r.w>0)r.apply(f,r.w*r.w*(3-2*r.w));
}}
