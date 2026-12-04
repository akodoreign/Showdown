// Visual blocking from the silver-mannequin reference. Model-local transforms
// only: the fight clock and the position of the gameplay actor stay untouched.
import {MathUtils,Vector3,Quaternion} from 'three';
const v=()=>new Vector3(),q=()=>new Quaternion(),S=MathUtils.smoothstep;
export function mannequinStrike(model){
  const bone=n=>model.getObjectByName(n),hip=bone('Hips'),spine=bone('Spine'),chest=bone('Spine1');
  const legs=['Left','Right'].map(side=>['UpLeg','Leg','Foot'].map(n=>bone(side+n)));
  const parts=[hip,spine,chest,...legs.flat()],saved=parts.map(()=>q()),pos=v();let applied=false;
  // Capture the ankles after the base animator has placed the actor. Its
  // root offset and grounding change during a stab: local pins would slide.
  const plant=legs.map(()=>v()),plantQ=legs.map(()=>q());let lastMove=null,lastFrame=-1;
  const localP=b=>model.worldToLocal(b.getWorldPosition(v()));
  function localQ(b){const a=q();for(let n=b;n&&n!==model;n=n.parent)a.premultiply(n.quaternion);return a;}
  function turn(b,axis,angle){const direction=axis.clone().applyQuaternion(localQ(b.parent).invert());b.quaternion.premultiply(q().setFromAxisAngle(direction,angle));}
  function aim(b,child,end){const goal=b.parent.worldToLocal(model.localToWorld(end.clone())).sub(b.position).normalize();b.quaternion.premultiply(q().setFromUnitVectors(child.position.clone().applyQuaternion(b.quaternion).normalize(),goal));}
  return {restore(){if(!applied)return;hip.position.copy(pos);parts.forEach((b,i)=>b.quaternion.copy(saved[i]));applied=false;},
    pose(m,f){if(!m?.normal||!['light','medium','crLight','crMedium'].includes(m.name)){lastMove=null;return;}
      if(m!==lastMove||f<lastFrame){
        legs.forEach(([, ,foot],i)=>{foot.getWorldPosition(plant[i]);plantQ[i].multiplyQuaternions(model.quaternion,localQ(foot));});
      }
      lastMove=m;lastFrame=f;
      const low=m.name.startsWith('cr'), firm=m.name.toLowerCase().includes('medium');
      const contact=m.startup+1,end=contact+m.active-1;
      const drive=S(f,0,contact)*(1-S(f,end,m.total-1)), gather=S(f,0,contact*.34)*(1-S(f,contact*.34,contact));
      if(!drive&&!gather)return;applied=true;pos.copy(hip.position);parts.forEach((b,i)=>saved[i].copy(b.quaternion));
      const from=legs.map(chain=>chain.map(localP)),footQ=legs.map(l=>localQ(l[2]));
      // The arena's forward axis expressed in the actor's pre-reflection space.
      const forward=v().set(.51,0,.86).normalize(), across=v().set(0,1,0).cross(forward).normalize();
      const bodyDrive=(firm?.235:.175)*drive;
      const center=localP(hip).addScaledVector(forward,bodyDrive*.45-.022*gather);center.y-=(low?0.070:0.099)*drive;
      hip.position.copy(hip.parent.worldToLocal(model.localToWorld(center)));
      turn(spine,across,(firm?.21:.14)*drive-.07*gather);turn(chest,v().set(0,1,0),-.13*drive+.09*gather);
      // Finish the advancing step on the final startup tick; the torso and tip continue into contact.
      const release=S(f,end,m.total-1),swing=S(f,0,contact-1),returnPhase=MathUtils.clamp((f-end)/(m.total-1-end),0,1);
      // The light stab has a short recovery: spread the longer return across all its ticks.
      const step=swing*(1-MathUtils.lerp(returnPhase,release,firm?.65:0));
      // Return to the sampled stance only as its own donor lunge finishes.
      // An earlier blend slides the support ankle while the other foot is up.
      const settle=S(release,.78,1);
      for(let i=0;i<2;i++){
        const [thigh,calf,foot]=legs[i],start=localP(thigh);
        const target=model.worldToLocal(plant[i].clone()).lerp(from[i][2],settle);
        if(i===0){ // Anatomical left swings; the right bears weight in either facing.
          // Advance along arena X from the ankle's own lane, not the yawed model axis.
          const facing=Math.sign(forward.clone().transformDirection(model.matrixWorld).x);
          model.localToWorld(target).x+=facing*(low?(firm?.71:.635):(firm?.75:.65))*step;
          model.worldToLocal(target);
          target.y+=.059*Math.sin(Math.PI*swing)+.036*Math.sin(Math.PI*release);
        }
        const orientation=model.quaternion.clone().invert().multiply(plantQ[i]).slerp(footQ[i],settle);
        const ray=target.clone().sub(start),A=calf.position.length(),B=foot.position.length(),d=MathUtils.clamp(ray.length(),Math.abs(A-B)+.001,A+B-.001);ray.normalize();
        const pole=from[i][1].clone().sub(from[i][0]).projectOnPlane(ray);if(pole.lengthSq()<1e-8)pole.copy(forward).projectOnPlane(ray);pole.normalize();
        if(i===0 && step>0){
          // Carry the knee toward the plant instead of inheriting the donor's folded knee.
          const lead=forward.clone().projectOnPlane(ray).normalize();
          const swivel=Math.atan2(ray.dot(pole.clone().cross(lead)),pole.dot(lead));
          pole.applyAxisAngle(ray,swivel*step);
        }
        const along=(A*A+d*d-B*B)/(2*d);aim(thigh,calf,start.clone().addScaledVector(ray,along).addScaledVector(pole,Math.sqrt(Math.max(0,A*A-along*along))));
        aim(calf,foot,start.addScaledVector(ray,d));foot.quaternion.copy(localQ(foot.parent).invert().multiply(orientation));
      }
    }};
}
