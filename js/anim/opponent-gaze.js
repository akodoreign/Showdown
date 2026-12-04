// Live match presentation only. Native bind forward is +Z, up is +Y.
import {MathUtils, Matrix4, Quaternion, Vector3} from 'three';
const rigs=new WeakMap();
const face=new Vector3(), target=new Vector3(), aimed=new Vector3(), delta=new Quaternion();
const inverseChest=new Matrix4(), sidePoint=new Vector3(), sourcePoint=new Vector3();
const front=new Vector3(0,0,1), turn=new Quaternion(), bank=new Quaternion();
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
      r={head,neck,hips,rest,point:new Vector3(),base:new Quaternion(),yaw:0,pitch:0,roll:0,
        limbs:['LeftHand','RightHand','LeftFoot','RightFoot'].map(n=>sprite.model.getObjectByName(n)),
        restReach:[0,0],side:0};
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
  // A low strike can release straight into crouch, which has its own held
  // guard. Ease the aim out in recovery rather than dropping it on that tick.
  const finish=m.crouch&&Number.isFinite(f.mf)&&Number.isFinite(m.total)
    ? 1-smoothstep(f.mf,Math.max(m.startup+m.active,m.total-12),m.total-1):1;
  return .70*finish;
}

function sample(r,f){
  // Don't chase breathing or a struck face: measure a neutral neck station on
  // the current hips. For crouches, attacks, falls etc. use the actual pose.
  if(r.hips?.name==='Hips' && (f.state==='idle' || f.state==='hitstun'))r.hips.localToWorld(r.point.copy(r.rest));
  else r.neck.getWorldPosition(r.point);
}

// Positive lead means the anatomical left hand (or foot) advanced farther.
// Subtract the fighter's own guard lead so a permanently extended shield or
// spear guide does not masquerade as a left-handed strike.
function reachDifference(r,f,kick){
  const i=kick?2:0,l=r.limbs[i],right=r.limbs[i+1];if(!l||!right)return 0;
  const x=l.getWorldPosition(sidePoint).x-right.getWorldPosition(sidePoint).x;
  return x*f.facing;
}
function strikeLean(r,f){
  if(f.state!=='attack'){
    if(f.state==='walk'||f.state==='idle'||f.state==='crouch'){
      r.restReach[0]=reachDifference(r,f,false);r.restReach[1]=reachDifference(r,f,true);
    }
    r.side=0;r.move=null;return 0;
  }
  const m=f.move,t=f.mf;if(!m||!Number.isFinite(t)||!m.startup)return 0;
  const k=Number(!!m.kick),lead=reachDifference(r,f,k);
  const drive=clamp((lead-r.restReach[k]+.14*lead)/.20,-1,1);
  if(r.move!==m){r.side=0;r.move=m;}
  if(t<=m.startup+(m.active??1))r.side+=.38*(drive-r.side);
  const envelope=smoothstep(t,0,Math.max(2,m.startup-1))*(1-smoothstep(t,m.startup+(m.active??1),m.total??(m.startup+20)));
  return -rad(k?4:5.5)*r.side*envelope;
}
function apply(r,rotation){
  r.base.copy(r.neck.quaternion);r.neck.quaternion.premultiply(rotation);
  r.neck.updateWorldMatrix(false,true);r.applied=true;
}
function recoil(r,other,f){
  const h=f.visualHeadHit;
  // Falls, low shots, and the Silent Blade's specifically fitted standing
  // recoil already have authored head travel. Don't double those reactions.
  if(f.state!=='hitstun'||!h||f.visualHitRole==='low-reaction'||
     (f.def.id==='yasurugi'&&f.visualHitRole==='standing-reaction'))return;
  if(r.impact!==h){
    r.impact=h;const chest=r.neck.parent;chest.updateWorldMatrix(true,false);
    const source=sourcePoint.set(h.x,r.point.y,h.z);
    // A centered melee blow can still arrive from one side of the face. Use
    // the leading hand/foot on the same pose tick, never a random head kick.
    if(!h.projectile && Math.abs(h.z-f.z)<.12){
      const k=h.kick?2:0,l=other.limbs[k],rr=other.limbs[k+1];
      if(l&&rr){const lp=l.getWorldPosition(sidePoint),rp=rr.getWorldPosition(target);
        const chosen=lp.distanceToSquared(r.point)<rp.distanceToSquared(r.point)?lp:rp;
        source.z=chosen.z;
      }
    }
    target.subVectors(source,r.point).transformDirection(inverseChest.copy(chest.matrixWorld).invert());
    r.impactSide=clamp(target.x*1.6,-1,1);
  }
  const t=f.sf, end=Math.min(18,h.ticks-1);if(end<2||t>=end)return;
  const rise=.40+.60*smoothstep(t,0,Math.min(3,end*.4));
  const w=rise*(1-smoothstep(t,Math.min(3,end*.4),end))*(h.heavy?1:.62);
  // Negative pitch around local X tips +Z upward. Temper the added pitch if
  // the authored head is already tipped far back.
  face.copy(front).applyQuaternion(r.head.quaternion).applyQuaternion(r.neck.quaternion);
  const lift=1-smoothstep(face.y,.38,.73);
  delta.setFromAxisAngle(up,-rad(11)*w*r.impactSide);
  turn.setFromAxisAngle(rightAxis,-rad(8)*w*lift);delta.multiply(turn);
  bank.setFromAxisAngle(front,rad(5)*w*r.impactSide);apply(r,delta.multiply(bank));
}
const up=new Vector3(0,1,0),rightAxis=new Vector3(1,0,0);
function aim(r,other,f,tick,live){
  const gain=live?strength(f):0;
  const settling=!gain&&live&&f.state==='idle'&&(r.yaw||r.pitch||r.roll);
  if(!gain&&!settling){if(f.state!=='attack'&&tick!==r.tick)strikeLean(r,f);
    r.yaw=r.pitch=r.roll=0;r.tick=tick;if(live)recoil(r,other,f);return;
  }
  const chest=r.neck.parent;chest.updateWorldMatrix(true,false);
  face.copy(front).applyQuaternion(r.head.quaternion).applyQuaternion(r.neck.quaternion);
  target.subVectors(other.point,r.point);
  const lane=target.x*f.facing/Math.max(.001,Math.hypot(target.x,target.z));
  target.transformDirection(inverseChest.copy(chest.matrixWorld).invert());
  const yaw=Math.atan2(face.x,face.z),pitch=Math.asin(clamp(face.y,-1,1));
  if(tick!==r.tick){
    const cone=smoothstep(target.z,-.06,.55)*smoothstep(face.dot(target),-.10,.52)*smoothstep(lane,-.12,.30);
    const error=Math.atan2(target.x,target.z)-yaw;
    const dy=Math.atan2(Math.sin(error),Math.cos(error)),dp=Math.asin(clamp(target.y,-1,1))-pitch;
    const follow=(a,b,step)=>{
      const next=a+clamp((settling?.40:.23)*(b-a),-step,step);
      return b===0&&Math.abs(next)<rad(.12)?0:next;
    };
    const yawCap=rad(f.state==='attack'?24:40),pitchCap=rad(f.state==='attack'?14:22);
    r.yaw=follow(r.yaw,gain*cone*clamp(.94*dy,-yawCap,yawCap),rad(4.5));
    r.pitch=follow(r.pitch,gain*cone*clamp(.90*dp,-pitchCap,pitchCap),rad(3));
    r.roll=follow(r.roll,cone*strikeLean(r,f),rad(1.6));r.tick=tick;
  }
  const y=yaw+bounded(yaw,r.yaw,rad(78)),p=pitch+bounded(pitch,r.pitch,rad(58));
  if(y===yaw && p===pitch && !r.roll)return;
  aimed.set(Math.sin(y)*Math.cos(p),Math.sin(p),Math.cos(y)*Math.cos(p));
  delta.setFromUnitVectors(face,aimed);
  // Bank about the corrected facial ray: the ear tilts toward the driving
  // limb without dragging the nose away from the opponent.
  bank.setFromAxisAngle(aimed,r.roll);apply(r,delta.premultiply(bank));
}

export function applyOpponentGaze(match){
  const [a,b]=match.sprites.map(rig);
  if(!a || !b)return;
  const live=match.phase==='fight' && !match.grasp && !match.freeze && !match.f.some(f=>f.hidden);
  // Read BOTH stock landmarks from this pose tick before modifying either rig.
  sample(a,match.f[0]);sample(b,match.f[1]);
  aim(a,b,match.f[0],match.pf,live);
  aim(b,a,match.f[1],match.pf,live);
}
