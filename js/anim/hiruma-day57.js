// Hand-drawn Day 57 throw. Directions are in the unreflected fight lane:
// +X is screen-forward, +Y is up, +Z is toward camera. Gameplay owns the root.
import {Vector3, Quaternion, Matrix4, MathUtils} from 'three';
const V=()=>new Vector3(), Q=()=>new Quaternion(), S=MathUtils.smoothstep;
const Z=new Vector3(0,0,1);

export function day57Throw(model,held,f,sample){
  const root=model.parent, get=n=>model.getObjectByName(n);
  const spine=get('Spine'), chest=get('Spine2'), right=get('RightArm'), hand=get('RightHand'),
    left=get('LeftArm'), lower=get('LeftForeArm'), free=get('LeftHand'),
    thigh=get('LeftUpLeg'), shin=get('LeftLeg'), foot=get('LeftFoot'), toe=get('LeftToeBase'),
    frontThigh=get('RightUpLeg'), frontShin=get('RightLeg'), frontFoot=get('RightFoot');
  const affected=[spine,chest,right,left,lower,free,thigh,shin,foot,frontThigh,frontShin,frontFoot], previous=affected.map(Q);
  const grip=new Matrix4(), local=new Matrix4(), relative=Q(), rot=Q(), delta=Q(), roll=Q();
  const p=V(), v=V(), target=V(), pole=V(), projected=V(), cross=V(), scratch=V(), ray=V();
  let applied=false, returnFrame=-Infinity, wasAway=false;
  const laneQ=b=>{relative.identity();for(let n=b;n&&n!==root;n=n.parent)relative.premultiply(n.quaternion);return relative;};
  const at=(b,out)=>root.worldToLocal(b.getWorldPosition(out));
  function turn(b,q,w){ // absolute lane rotation, weighted in the parent's frame
    laneQ(b.parent); rot.copy(relative).invert().multiply(q).multiply(relative);
    b.quaternion.premultiply(roll.identity().slerp(rot,w));
  }
  function aim(b,tip,x,y,z,w){
    if(w<=0)return;
    at(tip,v).sub(at(b,p)).normalize();target.set(x,y,z).normalize();
    turn(b,delta.setFromUnitVectors(v,target),w);
  }
  // First align one ray of the fitted chain, then swivel around it to match
  // the other ray's projection. Neither operation changes the local grip.
  function orientArm(from,to,second,guide,weight){
    delta.setFromUnitVectors(from,to);projected.copy(second).applyQuaternion(delta);
    projected.addScaledVector(to,-projected.dot(to)).normalize();
    guide.addScaledVector(to,-guide.dot(to)).normalize();
    const swivel=Math.atan2(cross.crossVectors(projected,guide).dot(to),projected.dot(guide));
    delta.premultiply(rot.setFromAxisAngle(to,swivel));turn(right,delta,weight);
  }
  // Take up the front step during the draw; as the stock body travels over
  // it, yield to the stock leg. The sampled bend plane and sole orientation
  // are retained; no scaling, root motion, or reach beyond the two links.
  const hip=V(), knee=V(), ankle=V(), bend=V(), line=V(), sole=Q();
  function frontStep(distance,lift){
    if(distance<=0)return;
    sole.copy(laneQ(frontFoot));at(frontThigh,hip);at(frontShin,knee);at(frontFoot,ankle);
    const upper=knee.distanceTo(hip),lower=knee.distanceTo(ankle);
    ankle.x+=distance;ankle.y+=lift;line.subVectors(ankle,hip);
    const d=MathUtils.clamp(line.length(),Math.abs(upper-lower)+.001,upper+lower-.001);
    line.normalize();bend.subVectors(knee,hip).projectOnPlane(line).normalize();
    const along=(upper*upper-lower*lower+d*d)/(2*d);
    bend.multiplyScalar(Math.sqrt(Math.max(0,upper*upper-along*along))).addScaledVector(line,along);
    aim(frontThigh,frontShin,bend.x,bend.y,bend.z,1);
    line.multiplyScalar(d).sub(bend);aim(frontShin,frontFoot,line.x,line.y,line.z,1);
    frontFoot.quaternion.copy(laneQ(frontFoot.parent)).invert().multiply(sole);
  }
  return ()=>{
    if(applied)affected.forEach((b,i)=>b.quaternion.copy(previous[i]));
    applied=false;sample();
    if(f.state!=='attack'||f.move?.name!=='spearthrow'||!f.grounded||f.disarmed){wasAway=false;returnFrame=-Infinity;return;}
    const t=f.mf, launch=f.move.startup, u=t/launch, post=t-launch;
    if(!held.visible)wasAway=true;
    else if(wasAway || post===0){returnFrame=t;wasAway=false;}
    if(t===0)returnFrame=-Infinity;
    affected.forEach((b,i)=>previous[i].copy(b.quaternion));applied=true;
    // Pin the already-fitted palm/prop transform before changing any ancestor.
    if(held.visible){held.updateWorldMatrix(true,false);hand.updateWorldMatrix(true,false);
      grip.copy(hand.matrixWorld).invert().multiply(held.matrixWorld);}
    const gather=S(u,0,.35), drive=S(u,.67,1.15), settle=1-S(t,launch+7,f.move.total-3),
      load=gather*(1-drive), follow=drive*settle;
    const tilt=.30*load-.53*follow;
    turn(spine,delta.setFromAxisAngle(Z,tilt*.62),1);turn(chest,delta.setFromAxisAngle(Z,tilt*.38),1);
    frontStep(.16*load,.035*Math.sin(Math.PI*gather));
    // Long rear leg, rather than the stock tucked-up running heel.
    aim(thigh,shin,-.45,-.89,-.06,follow);aim(shin,foot,-.78,-.62,-.05,follow);
    aim(foot,toe,.65,-.76,0,follow);
    const catchWeight=held.visible&&post>=0 ? 1-S(t-returnFrame,0,7) : 1;
    const armWeight=(post<0?gather:settle)*catchWeight;
    const over=S(u,.47,.84), swing=S(u,.74,.97), drop=S(post,0,6);
    const mix=MathUtils.lerp;
    // The aiming arm and the spear hand move in opposition. After the high
    // passing pose they fall on opposite sides of the leaning figure.
    aim(left,lower,mix(.94,.23,drive),mix(.26,-.96,drive),-.12,armWeight);
    aim(lower,free,mix(.94,.42,drive),mix(.31,-.90,drive),-.04,armWeight);
    free.quaternion.slerp(rot.identity(),armWeight);
    const angle=mix(.34,-1.36,drop);
    if(held.visible && armWeight>0){
      // Keep the validated forearm, wrist and finger angles. Rotate the entire
      // closed chain at the shoulder, cueing both the wrist ray and shaft pitch.
      at(hand,v).sub(at(right,p)).normalize();
      local.multiplyMatrices(hand.matrixWorld,grip);ray.set(0,1,0).transformDirection(local);
      root.updateWorldMatrix(true,false);ray.transformDirection(local.copy(root.matrixWorld).invert());
      if(u<.5){
        // The shaft leads the draw. Swivel the elbow under it on a continuous
        // arc rather than projecting two nearly collinear directions.
        pole.set(mix(.93,.35,gather),mix(.35,.30,gather),mix(.01,-.89,gather)).normalize();
        target.set(0,-1,0).addScaledVector(pole,pole.y).normalize()
          .applyAxisAngle(pole,mix(-.61,1.16,S(u,.08,.35)));
        orientArm(ray,pole,v,target,1);
      }else{
        // Pass above the head, then sweep ahead of the body. When the prop
        // returns, preserve the wrap as the lowered arm yields to recapture.
        if(post<0){
          target.set(mix(mix(-.60,.04,over),.94,swing),mix(mix(-.22,.95,over),.38,swing),mix(-.85,.29,swing));
          pole.set(mix(.68,.94,over),mix(.45,.33,swing),mix(-.71,.12,swing));
        }else{target.set(Math.cos(angle),Math.sin(angle),.45);pole.set(.94,-.14,.32);}
        orientArm(v,target.normalize(),ray,pole,armWeight);
      }
    }else if(!held.visible){
      aim(right,hand,Math.cos(angle),Math.sin(angle),.45,armWeight);
    }
    if(held.visible){hand.updateWorldMatrix(true,false);model.updateWorldMatrix(true,false);
      local.copy(model.matrixWorld).invert().multiply(hand.matrixWorld).multiply(grip);
      local.decompose(held.position,held.quaternion,scratch);}
  };
}
