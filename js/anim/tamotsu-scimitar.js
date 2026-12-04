// Guard and packaged (missing local record) cuts in actor space: +X opponent, +Z camera.
// Each key gives the upper-arm, forearm and blade directions; the fitted limb
// lengths, palm socket and native trunk/feet carry the movement between them.
import {Vector3,Quaternion,Matrix4,MathUtils} from 'three';
import {tamotsuSwordClips} from './tamotsu-sword-clips.js';
const v=(x,y,z)=>new Vector3(x,y,z).normalize();
const key=(upper,fore,blade)=>[v(...upper),v(...fore),v(...blade)];
const guard=key([.55,-.57,.62],[.76,.34,-.38],[.64,.73,.24]);
const lowLoad=key([.10,-.91,.40],[.51,.18,-.70],[.42,-.68,.64]);
const lift=key([.89,-.37,.24],[.52,.60,-.17],[.98,-.12,.13]);
const liftEnd=key([.85,-.15,.50],[.45,.44,-.74],[.84,.53,-.10]);
const sideLoad=key([-.35,-.60,.70],[.55,.78,-.30],[-.53,.44,.72]);
const cross=key([.83,-.42,.35],[.52,.70,.12],[.97,.12,.24]);
const crossEnd=key([.76,-.59,.26],[.45,.86,.22],[.91,.02,-.41]);
const highLoad=key([-.29,.48,.83],[.20,.95,-.23],[-.70,.62,.34]);
const chop=key([.86,.20,.46],[.62,.22,-.75],[.89,.43,.13]);
const chopEnd=key([.74,-.63,.23],[.60,.76,-.22],[.89,-.45,-.08]);
const cuts={light:[lowLoad,lift,liftEnd],medium:[sideLoad,cross,crossEnd],heavy:[highLoad,chop,chopEnd]};
const normalCut={light:'light',crLight:'light',jLight:'light',medium:'medium',crMedium:'medium',heavy:'heavy',crHeavy:'heavy',jHeavy:'heavy'};

const guardStates=new Set(['intro','idle','walk','dash','crouch','blockstun']);

export function tamotsuScimitarPose(visual,play) {
  const {f,model,root}=visual, bone=name=>model.getObjectByName('Right'+name);
  const arm=bone('Arm'), fore=bone('ForeArm'), hand=bone('Hand');
  const upperRest=fore.position.clone().normalize(), lowerRest=hand.position.clone().normalize();
  const grip=bone('HandThumb1').position.clone().sub(bone('HandPinky1').position).normalize();
  const matrix=new Matrix4(), across=new Vector3(), normal=new Vector3(), localEdge=new Vector3();
  const upperQ=new Quaternion(), foreQ=new Quaternion(), invFore=new Quaternion();
  function basis(long,guide,out) {
    across.copy(guide).projectOnPlane(long).normalize(); normal.crossVectors(long,across);
    return out.setFromRotationMatrix(matrix.makeBasis(long,across,normal));
  }
  const upperBind=basis(upperRest,lowerRest,new Quaternion()).invert();
  const foreBind=basis(lowerRest,grip,new Quaternion()).invert();
  const minAngle=lowerRest.angleTo(grip)-MathUtils.degToRad(34);
  const maxDot=Math.cos(minAngle), transverse=Math.sin(minAngle);
  const rays=guard.map(ray=>ray.clone());
  const joints=[arm,fore,hand], saved=joints.map(b=>b.quaternion.clone());
  const parentQ=new Quaternion();
  const native=tamotsuSwordClips(visual);
  let posed=false;
  return ()=>{
    native.restore();
    if(posed)joints.forEach((b,i)=>b.quaternion.copy(saved[i]));
    posed=false; play();
    if(f.hidden || f.disarmed) return;
    const move=f.state==='attack' && f.move;
    const cut=move?.normal && !move.kick && cuts[normalCut[move.name]];
    if(!cut && !guardStates.has(f.state))return;
    let from=guard,to=guard,t=0;
    const take=native.route();
    if(cut && !take){ // Native takes use only the guard as their blend endpoint.
      const [load,hit,finish]=cut, frame=f.mf;
      const first=move.startup+1,last=move.startup+move.active, wind=Math.max(1,Math.round(move.startup*.65));
      if(frame<=wind){to=load;t=MathUtils.smoothstep(frame,0,wind);}
      else if(frame<=first){from=load;to=hit;t=MathUtils.smoothstep(frame,wind,first);}
      else if(frame<=last){from=hit;to=finish;t=MathUtils.smoothstep(frame,first,last);}
      else if(cut===cuts.medium){
        // Lower the elbow as the cross-cut returns, outside the face.
        const clear=last+move.recovery*.54;
        if(frame<clear){from=finish;to=lowLoad;t=MathUtils.smoothstep(frame,last,clear);}
        else{from=lowLoad;t=MathUtils.smoothstep(frame,clear,move.total-1);}
      }else {from=finish;t=MathUtils.smoothstep(frame,last+move.recovery*.1,move.total-1);}
    }
    // Interpolate the limb rays before fitting twist: a shortest-path axial
    // quaternion blend can otherwise swing the returning hilt through the face.
    joints.forEach((b,i)=>{saved[i].copy(b.quaternion);rays[i].lerpVectors(from[i],to[i],t).normalize();});
    const [upper,lower,edge]=rays;
    // Share the load with the forearm when a near-parallel reach would fold the wrist.
    if(lower.dot(edge)>maxDot)lower.projectOnPlane(edge).setLength(transverse).addScaledVector(edge,maxDot);
    basis(upper,lower,upperQ).multiply(upperBind);
    basis(lower,edge,foreQ).multiply(foreBind);
    parentQ.identity();
    for(let b=arm.parent;b&&b!==root;b=b.parent)parentQ.premultiply(b.quaternion);
    arm.quaternion.copy(parentQ.invert()).multiply(upperQ);
    fore.quaternion.copy(upperQ).invert().multiply(foreQ);
    localEdge.copy(edge).applyQuaternion(invFore.copy(foreQ).invert());
    hand.quaternion.setFromUnitVectors(grip,localEdge);
    posed=true;
    if(take)native.sample(take);
  };
}
