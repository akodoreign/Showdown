// Live match presentation only. Native bind forward is +Z, up is +Y.
import {MathUtils, Matrix4, Quaternion, Vector3} from 'three';
const rigs=new WeakMap();
const face=new Vector3(), target=new Vector3(), aimed=new Vector3(), delta=new Quaternion();
const inverseChest=new Matrix4();
const {clamp,degToRad:rad,smoothstep}=MathUtils;
const bounded=(angle,offset,limit)=>clamp(offset,Math.min(0,-limit-angle),Math.max(0,limit-angle));

function rig(sprite){
  if(!rigs.has(sprite)){
    const head=sprite.model?.getObjectByName('Head'),neck=head?.parent;
    let r=null;
    if(head?.isBone && neck?.name==='Neck'){
      // Native spine links have identity bind rotations; only Hips translates.
      const rest=new Vector3();let hips=neck;
      while(hips?.isBone && hips.name!=='Hips'){rest.add(hips.position);hips=hips.parent;}
      r={head,neck,hips,rest,point:new Vector3(),base:new Quaternion(),yaw:0,pitch:0};
    }
    rigs.set(sprite,r);
  }
  return rigs.get(sprite);
}

export function restoreOpponentGaze(match){
  for(const sprite of match.sprites){
    const r=rigs.get(sprite);
    if(r?.applied){r.neck.quaternion.copy(r.base);r.neck.updateWorldMatrix(true,true);r.applied=false;}
  }
}

function strength(f){
  if(f.state==='walk')return 1;
  const m=f.move;
  if(f.state!=='attack' || !m || m.super || m.name==='throw' || m.type==='grab' ||
    (f.def.id==='sachiko' && m.name==='heavy'))return 0;
  return .36;
}

function sample(r,f){
  // Don't chase breathing or a struck face: measure a neutral neck station on
  // the current hips. For crouches, attacks, falls etc. use the actual pose.
  if(r.hips?.name==='Hips' && (f.state==='idle' || f.state==='hitstun'))r.hips.localToWorld(r.point.copy(r.rest));
  else r.neck.getWorldPosition(r.point);
}

function aim(r,other,f,tick,gain){
  if(!gain){r.yaw=r.pitch=0;r.tick=tick;return;}
  // Use chest-local rays, not world quaternions: reflection is not a rotation.
  const chest=r.neck.parent;
  face.set(0,0,1).applyQuaternion(r.head.quaternion).applyQuaternion(r.neck.quaternion);
  target.subVectors(other.point,r.point);
  const lane=target.x*f.facing/Math.max(.001,Math.hypot(target.x,target.z));
  target.transformDirection(inverseChest.copy(chest.matrixWorld).invert());
  const yaw=Math.atan2(face.x,face.z), pitch=Math.asin(clamp(face.y,-1,1));
  if(tick!==r.tick){
    const cone=smoothstep(target.z,-.06,.55)*smoothstep(face.dot(target),-.10,.52)*smoothstep(lane,-.12,.30);
    const error=Math.atan2(target.x,target.z)-yaw;
    const dy=Math.atan2(Math.sin(error),Math.cos(error));
    const dp=Math.asin(clamp(target.y,-1,1))-pitch;
    r.yaw+=.20*(gain*cone*clamp(.72*dy,-rad(28),rad(28))-r.yaw);
    r.pitch+=.20*(gain*cone*clamp(.64*dp,-rad(16),rad(16))-r.pitch);
    r.tick=tick;
  }
  // Never extend an extreme authored turn with a stale offset.
  const y=yaw+bounded(yaw,r.yaw,rad(78)), p=pitch+bounded(pitch,r.pitch,rad(58));
  if(y===yaw && p===pitch)return;
  aimed.set(Math.sin(y)*Math.cos(p),Math.sin(p),Math.cos(y)*Math.cos(p));
  r.base.copy(r.neck.quaternion);
  r.neck.quaternion.premultiply(delta.setFromUnitVectors(face,aimed));
  r.neck.updateWorldMatrix(false,true);r.applied=true;
}

export function applyOpponentGaze(match){
  const [a,b]=match.sprites.map(rig);
  if(!a || !b)return;
  const live=match.phase==='fight' && !match.grasp && !match.freeze && !match.f.some(f=>f.hidden);
  // Read BOTH stock landmarks from this pose tick before modifying either rig.
  sample(a,match.f[0]);sample(b,match.f[1]);
  aim(a,b,match.f[0],match.pf,live ? strength(match.f[0]) : 0);
  aim(b,a,match.f[1],match.pf,live ? strength(match.f[1]) : 0);
}
