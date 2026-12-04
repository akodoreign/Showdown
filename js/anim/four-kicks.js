import {MathUtils, Vector3, Quaternion, Matrix4, QuaternionKeyframeTrack} from 'three';
import {legSweep} from './leg-sweep.js';
import {motionAvailable, nativeRecord} from './local-motions.js';

// Source seconds: pickup, first/last useful contact and release. These are not
// game frames. Each pair is a different FBX performance of the same action.
const routes={
  kick:{public:[206,'Left',.30,.535,.575,.88], native:['mma-kick','Right',.30,.647,.70,1.07],
    height:.45,pelvis:.49,reach:.93},
  crKick:{public:[103,'Left',.54,.79,.84,1.08], native:['downloads--kicking-2-97f5df12d5','Right',.37,.67,.735,.86],
    height:.15,pelvis:.365,reach:.83},
  heavyKick:{public:[215,'Right',.62,.993,1.022,1.24], native:['downloads--kicking-1a57d8c175','Left',.64,1.14,1.20,1.53],
    height:.625,pelvis:.49,reach:.92},

};
const v=()=>new Vector3(), smooth=MathUtils.smoothstep, mix=MathUtils.lerp, clamp=MathUtils.clamp;
const other=s=>s==='Left'?'Right':'Left';

// Sample only the kicking chain. Do not let FBX root travel, shoulder motion,
// weapon sockets or the source model size escape into the live fighter.
function publicChain(player,entry,data,side){
  const {thigh,shin}=player.kickSolver.legs[side], keys=[];
  for(let i=0;i<entry.count;i++){
    const offset=entry.offset+i*59, pos=offset+8+3*(side==='Left'?8:14);
    const dir=n=>v().set(data.getInt8(n),data.getInt8(n+1),data.getInt8(n+2)).normalize();
    keys.push([data.getUint32(offset,true)/1000,dir(pos).multiplyScalar(thigh).addScaledVector(dir(pos+3),shin)]);
  }
  return t=>{let i=1;while(i<keys.length-1 && t>keys[i][0])i++;
    const [a,x]=keys[i-1],[b,y]=keys[i];return x.clone().lerp(y,clamp((t-a)/(b-a),0,1));};
}
function privateChain(player,record,side){
  const {nodes:[,knee,foot]}=player.kickSolver.legs[side];
  const rotations=['Hips',side+'UpLeg',side+'Leg'].map(name=>{
    const t=record.clip.tracks.find(t=>t.name===name+'.quaternion');
    return new QuaternionKeyframeTrack(t.name,t.times,t.values).createInterpolant();
  });
  const q=new Quaternion(),local=new Quaternion();
  return t=>{q.fromArray(rotations[0].evaluate(t)).multiply(local.fromArray(rotations[1].evaluate(t))).normalize();
    const span=knee.position.clone().applyQuaternion(q);
    return span.add(foot.position.clone().applyQuaternion(q.multiply(local.fromArray(rotations[2].evaluate(t))).normalize()));};
}
function take(spec,sample){
  const [,side,start,first,last,end]=spec,mid=sample((first+last)/2);
  return {side,start,first,last,end,sample,mid,radiusSq:mid.x*mid.x+mid.z*mid.z};
}

export function fourKicks(player,bank,entries){
  const {visual,kickSolver:ik,hips,height:h}=player,{model,root,f}=visual;
  const sweep=legSweep(player,bank,entries.get(213));
  const fallback=new Map(),installed=new Map();
  for(const [name,{public:spec}] of Object.entries(routes)){
    fallback.set(name,take(spec,publicChain(player,entries.get(spec[0]),bank.data,spec[1])));
  }
  const guardNodes=[model,hips,...player.bones.filter(b=>/Spine|Neck|Head|Shoulder|Arm|Hand/.test(b.name))];
  const spine=player.byName.get('Spine'), pelvicLift={shogen:.48,tamotsu:.55,yosai:.10}[f.def.id]??0;
  const legs=Object.values(ik.legs).flatMap(l=>l.nodes);
  const poseNodes=[root,...guardNodes,...legs];
  const transforms=()=>poseNodes.map(n=>[n.position.clone(),n.quaternion.clone()]);
  const recoveryBase=transforms();
  let run;
  // The polearm fitters run outside combatPlayback. Their entry palms and the
  // model-mounted spear are only final at equipment sync, not at updateBase.
  const pole=model.getObjectByName('Held_Yari')??model.getObjectByName('Held_Bo');
  if(pole){
    const sync=visual.syncEquipment,chest=player.byName.get('Spine2');
    const arms=guardNodes.filter(n=>/^(Left|Right)(Shoulder|Arm|ForeArm|Hand)/.test(n.name));
    const carry=arms.map(b=>b.quaternion.clone()), socket=new Matrix4(), local=new Matrix4();
    const yari=pole.name==='Held_Yari',hand=player.byName.get('RightHand'),knuckle=player.byName.get('RightHandMiddle1');
    const palm=v(),world=v();let returning=false,ready=false;
    visual.syncEquipment=(...args)=>{
      sync?.(...args);
      if(!pole.visible || f.disarmed){ready=false;returning=false;return;}
      if(run)returning=true;else if(!['idle','crouch'].includes(f.state))returning=false;
      if(!run){
        arms.forEach((b,i)=>carry[i].copy(b.quaternion));
        if(pole.parent===model){pole.updateWorldMatrix(true,false);chest.updateWorldMatrix(true,false);
          socket.copy(chest.matrixWorld).invert().multiply(pole.matrixWorld);}
        ready=true;
      }else if(ready){
        arms.forEach((b,i)=>b.quaternion.copy(carry[i]));root.updateMatrixWorld(true);
        if(pole.parent===model){local.copy(model.matrixWorld).invert().multiply(chest.matrixWorld).multiply(socket);
          local.decompose(pole.position,pole.quaternion,pole.scale);pole.updateWorldMatrix(false,true);}
      }
      // Some neutral/crouch layers finish after the model-mounted yari pose.
      // Keep a detached shaft on the actual final primary palm, including
      // the handoff back to guard. Leave the authored grip offset alone
      // while the mount remains inside the physical palm.
      if(yari && returning){hand.getWorldPosition(palm).lerp(knuckle.getWorldPosition(world),.8);
        if(pole.getWorldPosition(world).distanceTo(palm)>.06*h){pole.position.copy(model.worldToLocal(palm));pole.updateWorldMatrix(false,true);}}
    };
  }
  const shaft=pole??model.getObjectByName('Held_Tetsubo');
  if(shaft){const sync=visual.syncEquipment;visual.syncEquipment=(...args)=>{
    sync?.(...args);if(run?.sweep){root.updateMatrixWorld(true);sweep.clearGear(shaft);}
  };}
  return {
    load(manifest){sweep.load(manifest);for(const [name,{native:spec}] of Object.entries(routes)){
      const entry=manifest.find(e=>e.folder===spec[0]);if(!entry||!motionAvailable(entry,f.def.id))continue;
      nativeRecord(entry,f.def.id).then(record=>installed.set(name,take(spec,privateChain(player,record,spec[1])))).catch(()=>{});
    }},
    // Capture the actual visible guard and feet before updateBase replaces them.
    // Pin the donor for this move: a load completing during hitstop cannot pop it.
    begin(stepSide){
      const move=f.grounded && f.state==='attack' && f.move?.normal && (f.move.name==='sweep'||Object.hasOwn(routes,f.move.name)) && f.move;
      if(!move){run=undefined;return false;}
      if(move.name==='sweep'){if(run?.move!==move)run={move,sweep:sweep.begin()};return true;}
      if(run?.move!==move){
        const source=installed.get(move.name)??fallback.get(move.name),stance=ik.stance(true);
        // A traveling step already has a free leg. Mirror the donor rather
        // than planting that raised foot and lifting the bearing one instead.
        const side=stepSide??source.side;
        if(stepSide)stance.feet[side].ankle.y=ik.legs[side].nodes[2].getWorldPosition(v()).y-f.y;
        run={move,source,stance,side,guard:guardNodes.map(n=>n.quaternion.clone()),entry:transforms()};
      }
      return true;
    },
    apply(){
      if(run.sweep){sweep.apply(run.sweep);return;}
      const {move,source:s,side,stance,guard,entry}=run, rule=routes[move.name], frame=f.mf;
      const first=move.startup+1,last=move.startup+move.active;
      const startup=clamp(frame/first,0,1), recovery=clamp((frame-last)/Math.max(1,move.recovery),0,1);
      const t=frame<first?mix(s.start,s.first,startup):frame<=last?mix(s.first,s.last,(frame-first)/Math.max(1,last-first)):mix(s.last,s.end,recovery);
      const load=smooth(startup,0,.86)*(1-smooth(recovery,.18,.96));
      const release=smooth(recovery,.60,1);
      if(release)poseNodes.forEach((n,i)=>{recoveryBase[i][0].copy(n.position);recoveryBase[i][1].copy(n.quaternion);});
      guardNodes.forEach((n,i)=>n.quaternion.copy(guard[i]));
      root.quaternion.identity();root.position.set(f.x,f.y,f.z??0);root.scale.set(f.facing,1,1);
      // Standing HK: turn the entered guard and hips together. The donor still
      // times the lift and extension; the shin travels around, not straight out.
      const roundhouse=move.name==='heavyKick', sign=side==='Right'?1:-1;
      const across=clamp((frame-first)/Math.max(1,last-first),0,1);
      const settle=1-smooth(recovery,.10,.84);
      const yaw=roundhouse?sign*(.57*smooth(startup,.28,1)+.21*smooth(across,0,1))*settle:0;
      const upAxis=v().set(0,1,0);
      if(roundhouse)model.quaternion.premultiply(new Quaternion().setFromAxisAngle(upAxis,yaw));
      root.updateMatrixWorld(true);
      // These two native hip creases stretch when the entire left-leg lift
      // hinges at the femur. Share the lift with the pelvis, before fitting
      // either leg. Counterrotate the spine to retain the entered weapon guard.
      if(side==='Left' && move.name==='heavyKick' && pelvicLift){
        const before=hips.quaternion.clone();
        hips.rotateX(-pelvicLift*load);
        if(f.def.id==='shogen')hips.rotateZ(.40*load);
        spine.quaternion.premultiply(hips.quaternion.clone().invert().multiply(before));
        hips.updateWorldMatrix(true,true);
      }
      const support=other(side),plant=stance.feet[support], swing=stance.feet[side];
      const pelvis=stance.hips.clone();
      pelvis.x=mix(pelvis.x,plant.ankle.x+.045*h,.75*load);
      pelvis.z=mix(pelvis.z,plant.ankle.z,.70*load);pelvis.y=mix(pelvis.y,rule.pelvis*h,load);
      function setPelvis(){hips.position.copy(hips.parent.worldToLocal(root.localToWorld(pelvis.clone())));hips.updateWorldMatrix(true,true);}
      setPelvis();const leg=ik.legs[support],up=root.worldToLocal(leg.nodes[0].getWorldPosition(v()));
      const dy=Math.sqrt(Math.max(0,(.988*(leg.thigh+leg.shin))**2-(up.x-plant.ankle.x)**2-(up.z-plant.ankle.z)**2));
      pelvis.y-=Math.max(0,up.y-plant.ankle.y-dy);setPelvis();
      const limb=ik.legs[side],hip=root.worldToLocal(limb.nodes[0].getWorldPosition(v())),span=s.sample(t);
      // Project onto the sampled contact heading, not a clamped Euler yaw.
      // A loading foot passes behind the hip: wrapping +/-pi there would
      // jump across the entire width of the stance in one simulation tick.
      const forward=Math.max(.09,(span.x*s.mid.x+span.z*s.mid.z)/s.radiusSq);
      const cross=(span.x*s.mid.z-span.z*s.mid.x)/s.radiusSq;
      const offset=v().set(forward,0,cross*(side==='Right'?1:-1)).clampLength(0,1.07);
      if(roundhouse){
        const angle=sign*(.70-.46*smooth(startup,.54,1)-.66*smooth(across,0,1));
        const radius=clamp(Math.hypot(forward,cross),.09,1.02);
        offset.set(radius*Math.cos(angle),0,radius*Math.sin(angle));
      }
      const heading=offset.clone().normalize();
      const ankle=hip.clone().addScaledVector(offset,rule.reach*(limb.thigh+limb.shin));
      ankle.y=Math.max(limb.ankleHeight,(rule.height*h)+(span.y-s.mid.y));
      ankle.lerp(swing.ankle,1-load);
      // Turn the instep across the lane with the shin, rather than pointing
      // the toes straight at the opponent like a front kick.
      if(roundhouse)heading.applyAxisAngle(upAxis,sign*.80);
      const toe=swing.toe.clone().lerp(heading,load).normalize();
      let plantedToe=plant.toe,plantedAnkle=plant.ankle;
      if(roundhouse){
        // Pivot the heel about the ball of the planted foot as the hip turns.
        plantedToe=plant.toe.clone().applyAxisAngle(upAxis,yaw*.40);
        const restToe=leg.rest[3].clone().sub(leg.rest[2]);
        plantedAnkle=plant.ankle.clone().addScaledVector(plant.toe.clone().sub(plantedToe),Math.hypot(restToe.x,restToe.z));
        // Set the support foot back before loading it, not while the kick lands.
        const step=smooth(startup,0,.47);
        plantedAnkle.x-=.017*h*step*(1-smooth(recovery,.50,.96));
        plantedAnkle.y+=.006*h*Math.sin(Math.PI*step);
      }
      ik.solve(support,plantedAnkle,plantedToe,0);ik.solve(side,ankle,toe,load*(roundhouse?.34:.18));
      // Crossfade IK orientation, not just endpoints, at both boundaries.
      const enter=smooth(startup,0,.42);
      if(enter<1||release){poseNodes.forEach((n,i)=>{
        if(enter<1){n.quaternion.slerp(entry[i][1],1-enter);if(n!==root)n.position.lerp(entry[i][0],1-enter);}
        if(release){n.quaternion.slerp(recoveryBase[i][1],release);n.position.lerp(recoveryBase[i][0],release);}
      });}
      root.updateMatrixWorld(true);if(load>0)ik.seatSoles();
    }
  };
}
