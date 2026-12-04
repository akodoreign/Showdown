// Source seconds on the installed Tamotsu takes: gather, first active, last active, return.
// The combo's third overhead is the planted single hit; don't play its travelling entry or second hit.
import {Quaternion, Vector3, MathUtils} from 'three';
import {localMotions,nativeRecord} from './local-motions.js';
import {bindNativeMotion} from './native-motion.js';
const inward=['stable-sword-inward-slash',.98,1.183333,1.24,1.40,.8];
const outward=['stable-sword-outward-slash',.59,.90,.97,1.18,.44];
const overhead=['one-hand-sword-combo',2.64,3.016667,3.10,3.78,.55];
// Fixed palm-frame calibration for these donors, not keyed swing directions. Split roll
// onto the forearm about its own long axis; the mounted GLB and grip socket stay put.
const fit=new Map([[inward,[.82,.555,-.006,.549]],[outward,[0,.229,.011,.239]],[overhead,[0,.05,.12,.08]]]);
const routes={light:inward,crLight:inward,jLight:inward,medium:outward,crMedium:outward,
 heavy:overhead,crHeavy:overhead,jHeavy:overhead};
const V=()=>new Vector3(),Q=()=>new Quaternion(),Y=new Vector3(0,1,0);
const lerp=MathUtils.lerp, smooth=MathUtils.smoothstep;
export function tamotsuSwordClips({model,f}) {
  const bones=model.getObjectByName('Body_Base').skeleton.bones, get=n=>model.getObjectByName(n), hips=get('Hips');
  const saved=bones.map(b=>b.quaternion.clone()), savedHips=hips.position.clone();
  const takes=new Map(),hand=get('RightHand'),fore=get('RightForeArm'),twistAxis=hand.position.clone().normalize();
  localMotions().then(rows=>{for(const spec of [inward,outward,overhead]){
    const row=rows.find(e=>e.folder===spec[0]);if(!row)continue;
    nativeRecord(row,f.def.id).then(record=>takes.set(spec,bindNativeMotion(model,record,{travel:false}))).catch(()=>{});
  }});
  // All fitting is in model coordinates: the arena reflection and jump/step belong to Match.
  const pos=b=>model.worldToLocal(b.getWorldPosition(V()));
  function rot(b){const q=Q();for(;b&&b!==model;b=b.parent)q.premultiply(b.quaternion);return q;}
  function aim(b,child,to){const at=pos(b),ray=pos(child).sub(at).normalize();
    const turn=Q().setFromUnitVectors(ray,to.clone().sub(at).normalize());
    b.quaternion.copy(rot(b.parent).invert().multiply(turn).multiply(rot(b)));}
  const legs=['Left','Right'].map(s=>['UpLeg','Leg','Foot','ToeBase'].map(n=>get(s+n)));
  // Use the installed model's actual hilt and curved cutting edge. These are clearance
  // probes only; none defines a swing direction. Keep Match's own root and the palm mount.
  const sword=get('Held_Scimitar');let steel;sword.traverse(n=>{if(n.isMesh&&!steel)steel=n;});
  const attr=steel.geometry.attributes.position,axis0=V().set(-.53553582,-.84343346,.04267781),grip0=V().set(.58011088,.59870151,.02270549);
  const sections=Array.from({length:14},()=>({sum:V(),count:0}));
  for(let i=0;i<attr.count;i++){const p=V().fromBufferAttribute(attr,i),u=p.clone().sub(grip0).dot(axis0);
    const sec=sections[MathUtils.clamp(Math.floor((u+.5)/.2),0,sections.length-1)];sec.sum.add(p);sec.count++;}
  const steelPoints=sections.filter(s=>s.count).map(s=>hand.worldToLocal(steel.localToWorld(s.sum.divideScalar(s.count))));
  const volumes=[['Hips','Spine1',.225],['Spine1','Spine2',.255],['Spine2','Neck',.19],['Neck','Head',.14],
    ['LeftArm','LeftForeArm',.09],['LeftForeArm','LeftHand',.145],['LeftHand','LeftHandMiddle2',.077],
    ['LeftUpLeg','LeftLeg',.19],['RightUpLeg','RightLeg',.115],['RightLeg','RightFoot',.075]].map(([a,b,r])=>({a:get(a),b:get(b),r}));
  const arm=get('RightArm');
  function clearSteel(){
    const shoulder=pos(arm),elbow=pos(fore),wrist=pos(hand),orient=rot(hand),upper=fore.position.length(),lower=hand.position.length();
    const samples=steelPoints.map(p=>p.clone().applyQuaternion(orient).add(wrist));
    const capsules=volumes.map(({a,b,r})=>{const o=pos(a),d=pos(b).sub(o);return {o,d,r,inv:1/Math.max(1e-8,d.lengthSq())};});
    const floor=model.worldToLocal(V().set(f.x,f.y,f.z??0)).y;
    const delta=V(),normal=V(),sep=V();
    for(let i=0;i<6;i++){
      let depth=0;for(const {o,d,r,inv} of capsules)for(const pt of samples){
        sep.copy(pt).add(delta).sub(o);sep.addScaledVector(d,-MathUtils.clamp(sep.dot(d)*inv,0,1));
        const length=sep.length(),inside=r+.046-length;
        if(inside>depth&&length>1e-5){depth=inside;normal.copy(sep).divideScalar(length);}}
      if(depth<=.0001)break;delta.addScaledVector(normal,Math.min(.09,depth));
    }
    if(delta.lengthSq()>1e-8){
      const target=wrist.clone().add(delta.clampLength(0,.26)),dir=target.clone().sub(shoulder);
      const reach=MathUtils.clamp(dir.length(),Math.abs(upper-lower)+.001,upper+lower-.001);dir.normalize();
      const x=(upper*upper+reach*reach-lower*lower)/(2*reach),bend=elbow.sub(shoulder).projectOnPlane(dir).normalize();
      aim(arm,fore,shoulder.clone().addScaledVector(dir,x).addScaledVector(bend,Math.sqrt(Math.max(0,upper*upper-x*x))));
      aim(fore,hand,target);hand.quaternion.copy(rot(fore).invert().multiply(orient));
    }
    // The last combo stroke pitches below a crouching body. Lift the *tip* about the
    // palm, rather than lifting the hilt up through the free elbow during that return.
    const tip=steelPoints.at(-1).clone().applyQuaternion(orient),base=pos(hand);
    if(base.y+tip.y<floor+.09){
      const flat=tip.clone();flat.y=0;const horizontal=flat.length();
      if(horizontal>.001){const target=Math.asin(MathUtils.clamp((floor+.09-base.y)/tip.length(),-1,1));
        const tilt=Q().setFromAxisAngle(flat.cross(Y).normalize(),target-Math.atan2(tip.y,horizontal));
        hand.quaternion.copy(rot(fore).invert().multiply(tilt).multiply(orient));}
    }
  }
  let applied=false,action=null,anchors,entryY,chosenMove,chosenSpec;
  return {
    restore(){if(applied){bones.forEach((b,i)=>b.quaternion.copy(saved[i]));hips.position.copy(savedHips);applied=false;}},
    route(){const spec=!f.disarmed&&!f.hidden&&f.state==='attack'&&f.move?.normal&&!f.move.kick&&routes[f.move.name];
      if(!spec){action=null;chosenMove=null;return null;}
      // A late local fetch may serve the next input, never splice a take into an ongoing cut.
      if(chosenMove!==f.move){chosenMove=f.move;chosenSpec=takes.has(spec)?spec:null;}
      return chosenSpec;},
    sample(spec){
      const [_,start,event,finish,end,yaw]=spec, m=f.move,k=f.mf,first=m.startup+1,last=m.startup+m.active;
      const time=k<=first?lerp(start,event,k/first):k<=last?lerp(event,finish,(k-first)/Math.max(1,last-first)):
        lerp(finish,end,(k-last)/Math.max(1,m.total-1-last));
      const weight=smooth(k,0,Math.max(2,first*.62))*(1-smooth(k,last+1,m.total-1));
      const base=legs.map(([a,b,c,d])=>({hip:rot(a),knee:pos(b),ankle:pos(c),foot:rot(c),toe:d.quaternion.clone()}));
      if(action!==m){action=m;anchors=base.map(x=>x.ankle.clone());entryY=null;}
      bones.forEach((b,i)=>saved[i].copy(b.quaternion));savedHips.copy(hips.position);applied=true;
      takes.get(spec).sample(time);hips.quaternion.premultiply(Q().setFromAxisAngle(Y,yaw));
      entryY??=hips.position.y;
      const low=m.name.startsWith('cr'),air=!f.grounded;
      const height=low||air?savedHips.y+.65*(hips.position.y-entryY):hips.position.y;
      hips.position.copy(savedHips);hips.position.y=lerp(savedHips.y,height,weight);
      bones.forEach((b,i)=>b.quaternion.slerp(saved[i],1-weight));
      const [roll,rx,ry,rz]=fit.get(spec),axis=new Vector3(rx,ry,rz),angle=axis.length();
      fore.quaternion.multiply(Q().setFromAxisAngle(twistAxis,weight*roll));
      hand.quaternion.multiply(Q().setFromAxisAngle(axis.normalize(),weight*angle));
      // Refit the source knees about the live stance. Both boots retain their world rotation;
      // airborne attacks keep the jumping leg shape rather than grounding an FBX in mid-air.
      legs.forEach(([a,b,c,d],i)=>{
        const g=base[i];if(air){a.quaternion.copy(rot(a.parent).invert().multiply(g.hip));
          b.quaternion.copy(saved[bones.indexOf(b)]);}
        else{
          const start=pos(a),ankle=anchors[i],axis=ankle.clone().sub(start),dist=Math.max(1e-6,axis.length());axis.divideScalar(dist);
          const thigh=b.position.length(),shin=c.position.length(),reach=MathUtils.clamp(dist,Math.abs(thigh-shin)+1e-5,thigh+shin-1e-5);
          const along=(thigh*thigh+reach*reach-shin*shin)/(2*reach),height=Math.sqrt(Math.max(0,thigh*thigh-along*along));
          const pole=g.knee.clone().lerp(pos(b),.38*weight).sub(start).projectOnPlane(axis).normalize();
          aim(a,b,start.clone().addScaledVector(axis,along).addScaledVector(pole,height));aim(b,c,ankle);
        }
        c.quaternion.copy(rot(c.parent).invert().multiply(g.foot));d.quaternion.copy(g.toe);
      });
      clearSteel();
      // The retarget puts axial pronation on the wrist. Redistribute its twist without
      // changing the sampled wrist position, hand world rotation or mounted blade.
      const q=hand.quaternion,sign=q.w<0?-1:1;
      const twist=2*Math.atan2(sign*(q.x*twistAxis.x+q.y*twistAxis.y+q.z*twistAxis.z),sign*q.w);
      const share=Q().setFromAxisAngle(twistAxis,.70*twist*weight);
      fore.quaternion.multiply(share);hand.quaternion.premultiply(share.invert());
    }
  };
}
