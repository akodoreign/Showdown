import {MathUtils,Quaternion,Vector3,Box3,Matrix4} from 'three';
import {motionAvailable,nativeRecord} from './local-motions.js';
import {bindNativeMotion} from './native-motion.js';

const folder='downloads--leg-sweep-1e185c8609';
const v=()=>new Vector3(),q=()=>new Quaternion(),Y=new Vector3(0,1,0);
const {lerp:mix,clamp,smoothstep:smooth}=MathUtils, tau=2*Math.PI;
const az=d=>Math.atan2(d.x,d.z), wrap=a=>Math.atan2(Math.sin(a),Math.cos(a));
const snapshot=ns=>ns.map(n=>[n.position.clone(),n.quaternion.clone()]);

// Swing each bone from its sampled donor frame, keeping its axial twist.
function aim(b,child,world){
  const target=b.parent.worldToLocal(world.clone()).sub(b.position).normalize();
  const current=child.position.clone().normalize().applyQuaternion(b.quaternion);
  b.quaternion.premultiply(q().setFromUnitVectors(current,target));b.updateWorldMatrix(false,true);
}
function placeChain(root,nodes,target,pole){
  const [a,b,c]=nodes, joint=n=>root.worldToLocal(n.getWorldPosition(v()));
  const start=joint(a),ray=target.clone().sub(start),A=b.position.length(),B=c.position.length();
  const d=clamp(ray.length(),Math.abs(A-B)+.001,(A+B)*.994);ray.normalize();
  const bend=pole.clone().sub(start);bend.addScaledVector(ray,-bend.dot(ray));
  if(bend.lengthSq()<1e-8){bend.set(0,0,1);bend.addScaledVector(ray,-bend.dot(ray));}bend.normalize();
  const k=(A*A-B*B+d*d)/(2*d),mid=start.clone().addScaledVector(ray,k).addScaledVector(bend,Math.sqrt(Math.max(0,A*A-k*k)));
  aim(a,b,root.localToWorld(mid));aim(b,c,root.localToWorld(start.addScaledVector(ray,d)));
}

export function legSweep(player,bank,entry){
  const {visual,kickSolver:ik,hips,height:h,byName}=player,{root,model,f}=visual;
  const nodes=[model,...player.bones],joint=b=>root.worldToLocal(b.getWorldPosition(v()));
  const leg=ik.legs,arm=s=>['Arm','ForeArm','Hand'].map(n=>byName.get(s+n));
  const left=leg.Left.nodes,right=leg.Right.nodes,arms={Left:arm('Left'),Right:arm('Right')};
  const limb=leg.Right.thigh+leg.Right.shin;
  const yaw=()=>az(joint(left[0]).sub(joint(right[0])));
  const compact=new Set(['shogen','sachiko','tamotsu','yasurugi','chihaya']).has(f.def.id);
  const trunk=nodes.filter(b=>/^(Spine|Head|Neck|LeftShoulder|RightShoulder)/.test(b.name));
  const sole={Left:[],Right:[]},mesh=player.body,attr=mesh.geometry.attributes,pt=v();
  for(let i=0;i<attr.position.count;i++){
    if(attr.position.getY(i)>mesh.geometry.boundingBox.min.y+.13*h)continue;
    let j=0;for(let k=1;k<4;k++)if(attr.skinWeight.getComponent(i,k)>attr.skinWeight.getComponent(i,j))j=k;
    const name=mesh.skeleton.bones[attr.skinIndex.getComponent(i,j)].name;
    if(/Leg|Foot|Toe/.test(name))sole[name.startsWith('Left')?'Left':'Right'].push(i);
  }
  const floor=side=>{let y=Infinity;for(const i of sole[side]){mesh.getVertexPosition(i,pt);y=Math.min(y,pt.applyMatrix4(mesh.matrixWorld).y);}return y-f.y;};
  function adjustAnkle(nodes,delta){const end=joint(nodes[2]).add(delta),frame=nodes[2].matrixWorld.clone();
    placeChain(root,nodes,end,joint(nodes[1]));const rel=nodes[1].matrixWorld.clone().invert().multiply(frame);
    nodes[2].quaternion.setFromRotationMatrix(rel.extractRotation(rel));nodes[2].updateWorldMatrix(false,true);}
  // The final staff/spear/club mount is evaluated after body playback. Clear
  // the actual shaft by carrying BOTH wrists together; don't raise the root,
  // edit the prop, or straighten the sweeping torso to clear a weapon tip.
  let corners;
  function clearGear(prop){
    if(!prop?.visible || f.disarmed)return;
    const inv=root.matrixWorld.clone().invert(),pm=inv.clone().multiply(prop.matrixWorld);
    if(!corners){const box=new Box3(),toProp=prop.matrixWorld.clone().invert();
      prop.traverse(m=>{if(!m.isMesh)return;const mat=toProp.clone().multiply(m.matrixWorld),pos=m.geometry.attributes.position;
        for(let j=0;j<pos.count;j++)box.expandByPoint(v().fromBufferAttribute(pos,j).applyMatrix4(mat));});
      corners=[];for(const x of [box.min.x,box.max.x])for(const y of [box.min.y,box.max.y])for(const z of [box.min.z,box.max.z])corners.push(v().set(x,y,z));}
    const pts=corners.map(p=>p.clone().applyMatrix4(pm)),fy=f.y-root.position.y;
    if(Math.min(...pts.map(p=>p.y))>=fy+.004)return;
    const chains=[arms.Left,arms.Right],wrists=chains.map(a=>joint(a[2])),center=wrists[0].clone().lerp(wrists[1],.5);
    const along=v().set(0,1,0).transformDirection(pm),horizontal=along.clone();horizontal.y=0;
    if(horizontal.lengthSq()<1e-8)horizontal.set(1,0,0);horizontal.normalize();
    const flat=q().setFromUnitVectors(along,horizontal),rot=q(),offset=v(),around=p=>p.clone().sub(center).applyQuaternion(rot).add(center).add(offset);
    function fit(fraction){rot.identity().slerp(flat,fraction);offset.set(0,0,0);
      offset.y=clamp(fy+.009-Math.min(...pts.map(p=>around(p).y)),0,.055*h);
      for(let pass=0;pass<5;pass++)for(let j=0;j<2;j++){
        const chain=chains[j],d=around(wrists[j]).sub(joint(chain[0])),max=.98*(chain[1].position.length()+chain[2].position.length());
        if(d.length()>max)offset.addScaledVector(d,max/d.length()-1);
      }
      return Math.min(...pts.map(p=>around(p).y))-fy;
    }
    // Full flattening is unnecessary if a small rotation clears the tip.
    let lo=0,hi=1;for(let k=0;k<7;k++){const u=(lo+hi)/2;if(fit(u)>=.005)hi=u;else lo=u;}fit(hi);
    for(let j=0;j<2;j++){const chain=chains[j],hand=chain[2];const old=q().setFromRotationMatrix(new Matrix4().extractRotation(inv.clone().multiply(hand.matrixWorld)));
      placeChain(root,chain,around(wrists[j]),around(joint(chain[1])));
      const parent=q().setFromRotationMatrix(new Matrix4().extractRotation(inv.clone().multiply(hand.parent.matrixWorld)));
      hand.quaternion.copy(parent.invert().multiply(rot).multiply(old));hand.updateWorldMatrix(false,true);
    }
    if(prop.parent===model){const pos=v(),ori=q(),sc=v();pm.decompose(pos,ori,sc);
      const world=root.matrixWorld.clone().multiply(new Matrix4().compose(around(pos),ori.premultiply(rot),sc));
      model.matrixWorld.clone().invert().multiply(world).decompose(prop.position,prop.quaternion,prop.scale);prop.updateWorldMatrix(false,true);}
  }
  let native;
  return {
    clearGear,
    load(manifest){const row=manifest.find(e=>e.folder===folder);if(!row||!motionAvailable(row,f.def.id))return;
      nativeRecord(row,f.def.id).then(record=>{native=bindNativeMotion(model,record,{travel:false});}).catch(()=>{});},
    begin(){const stance=ik.stance(true),feet=stance.feet;
      return {native,entry:snapshot(nodes),root:root.position.clone(),stance,heading:yaw(),toeYaw:az(feet.Left.toe),
        pivot:joint(left[3]), ankle:joint(left[2]),rightStart:joint(right[2])};},
    apply(run){
      const m=f.move,frame=f.mf,first=m.startup+1,last=m.startup+m.active;
      const u=clamp(frame/first,0,1),a=clamp((frame-first)/Math.max(1,last-first),0,1),r=clamp((frame-last)/m.recovery,0,1);
      const priv=!!run.native, t0=priv?.956:.69,t1=priv?1.14:.782,duration=priv?run.native.clip.duration:entry.duration;
      const pickup=priv?.62:.47;
      const wind=u<.38?mix(0,pickup,u/.38):mix(pickup,t0,(u-.38)/.62);
      const t=frame<first?wind:frame<=last?mix(t0,t1,a):(priv?mix(t1,duration,r):r<.48?mix(t1,1.04,r/.48):mix(1.04,duration,(r-.48)/.52));
      const low=smooth(u,.20,.90)*(1-smooth(r,.12,.86));
      const enter=smooth(u,0,.36), leave=smooth(r,.68,1),base=leave?snapshot(nodes):null;
      const baseRoot=root.position.clone(),baseToe=joint(left[3]);
      if(priv)run.native.sample(t);
      else{if(player.entry!==entry)player.select(entry,bank.data);player.sample(t,false,false);}
      if(compact){for(const b of trunk){const angle=q().angleTo(b.quaternion);if(angle>.001){
        const limit=/Head|Neck/.test(b.name)?.19:.24;
        b.quaternion.slerp(q(),1-limit*Math.tanh(angle/limit)/angle);
      }}}
      root.position.set(f.x,f.y,f.z??0);root.scale.set(f.facing,1,1);root.quaternion.identity();model.position.set(0,0,0);
      const startYaw=priv?.40:1.57,finishYaw=priv?-3.69:7.70;
      const start=run.heading-startYaw,impact=start+wrap((priv?1.65:2.34)-start);
      const end=run.heading+(priv?-tau:tau)-finishYaw;
      const turn=mix(mix(start,impact,smooth(u,.12,.95)),end,smooth(r,.08,.91));
      model.quaternion.setFromAxisAngle(Y,turn);root.updateMatrixWorld(true);
      const L=left.map(joint),R=right.map(joint),sourceHips=joint(hips),support=run.ankle.clone();
      const horizontal=d=>{d.y=0;return d.normalize();};
      const sampledRay=horizontal(R[2].clone().sub(R[0]));
      // Near the pivot the source ankle passes almost under the hip. Its yaw
      // is undefined there: continue the circular sweep instead of whipping
      // a fully extended foot across the actor in one frame.
      const arc=(priv?1:-1)*(-2.35*(1-smooth(u,.04,1))+.54*(a-.5)+2.65*smooth(r,0,.82));
      const swingRay=v().set(Math.cos(arc),0,Math.sin(arc)).lerp(sampledRay,.15).normalize();
      // Rotate the loaded sole around its ball rather than sliding a flat foot.
      // The shin and hip keep turning; unload the heel on windup and release.
      const toeAngle=run.toeYaw+(priv?-1:1)*(.48*Math.sin(u*Math.PI)+.35*a)*(1-smooth(r,.15,.92));
      const toe=v().set(Math.sin(toeAngle),0,Math.cos(toeAngle));
      const bindToe=leg.Left.rest[3].clone().sub(leg.Left.rest[2]);
      const toeLength=Math.hypot(bindToe.x,bindToe.z);
      support.copy(run.pivot).addScaledVector(toe,-toeLength);support.y=leg.Left.ankleHeight;
      const load=smooth(u,0,.86)*(1-smooth(r,.30,.95));
      const center=run.stance.hips.clone();
      const sourceOffset=sourceHips.clone().sub(L[2]);
      center.x=mix(center.x,support.x+.32*sourceOffset.x,load);
      center.z=mix(center.z,support.z+.32*sourceOffset.z,load);
      center.y=mix(center.y,(f.def.id==='shogen'?.27:f.def.id==='haruki'?.265:.24)*h,load);
      // The shipped retarget keeps the source quarter-stance too upright.
      // Tip around its moving anatomical hip line, not a fixed camera axis.
      const across=L[0].clone().sub(R[0]).applyAxisAngle(Y,-turn);across.y=0;across.normalize();
      const up=joint(byName.get('Head')).sub(sourceHips).applyAxisAngle(Y,-turn).normalize();
      const pitch=Math.atan2(up.dot(across.clone().cross(Y)),up.y);
      const tilt=clamp(1.32-pitch,-.65,1.75)*low;
      const share=['shogen','tamotsu'].includes(f.def.id)?.70:1;
      const total=q().setFromAxisAngle(across,tilt).multiply(hips.quaternion);
      hips.quaternion.premultiply(q().setFromAxisAngle(across,tilt*share));
      byName.get('Spine').quaternion.premultiply(hips.quaternion.clone().invert().multiply(total));
      hips.position.copy(hips.parent.worldToLocal(root.localToWorld(center)));hips.updateWorldMatrix(true,true);
      const hip=joint(right[0]),ankle=run.rightStart.clone();
      const y=Math.max(leg.Right.ankleHeight+.025*h,.094*h+(R[2].y-L[2].y)*.14);
      const radius=Math.sqrt(Math.max(0,(.989*limb)**2-(hip.y-y)**2));
      const target=hip.clone().addScaledVector(swingRay,radius);target.y=y;
      const strike=smooth(u,.28,.96)*(1-smooth(r,.10,.81));ankle.lerp(target,strike);
      // Keep the donor knee plane; adapt endpoints to this rig rather than
      // rotating a straight bind leg through a changing world-space hinge.
      const front=horizontal(L[0].clone().sub(R[0])).cross(Y);
      const donorPole=L[1].clone().sub(L[0]);donorPole.y=0;
      const supportPole=joint(left[0]).addScaledVector(front,.21*h).addScaledVector(donorPole,.5);
      const swingPole=hip.clone().addScaledVector(swingRay,.19*h).addScaledVector(front,.08*h);
      swingPole.y+=.09*h;
      placeChain(root,left,support,supportPole);placeChain(root,right,ankle,swingPole);
      // A deep bend does not require winding the thigh around the femur:
      // remove the excess twist without changing the knee, ankle or support.
      const [thigh,knee]=left,old=thigh.quaternion.clone(),ray=knee.position.clone().normalize();
      const minimal=q().setFromUnitVectors(ray,ray.clone().applyQuaternion(old));
      thigh.quaternion.slerp(minimal,.78*load);knee.quaternion.premultiply(thigh.quaternion.clone().invert().multiply(old));
      thigh.updateWorldMatrix(true,true);
      function foot(side,dir){const l=leg[side],b=l.nodes[2],ray=l.rest[3].clone().sub(l.rest[2]);
        const goal=q().setFromAxisAngle(Y,az(dir)-az(ray)-turn),parent=q();
        for(let p=b.parent;p&&p!==model;p=p.parent)parent.premultiply(p.quaternion);
        b.quaternion.copy(parent.invert().multiply(goal));b.updateWorldMatrix(false,true);}
      foot('Left',toe);foot('Right',swingRay);
      const two=!f.disarmed && ['bo','yari','tetsubo'].includes(f.def.weapon);
      if(two){for(const s of ['Left','Right'])for(const b of player.bones)if(b.name.startsWith(s)&&/Shoulder|Arm|Hand/.test(b.name))b.quaternion.copy(run.entry[nodes.indexOf(b)][1]);}
      else{
        // Free guide hand reaches the floor at contact. Let the rear arm follow
        // the capture; only limit its descent to keep fingers out of the floor.
        for(const side of ['Left','Right']){const chain=arms[side],hand=joint(chain[2]),shoulder=joint(chain[0]),elbow=joint(chain[1]);
          const goal=hand.clone();goal.y=side==='Left'?mix(hand.y,.125*h,low):Math.max(hand.y,.115*h);
          if(side==='Left'){const armReach=chain[1].position.length()+chain[2].position.length(),dy=goal.y-shoulder.y;
            const along=goal.clone().sub(shoulder);along.y=0;along.clampLength(0,Math.sqrt(Math.max(0,(.95*armReach)**2-dy*dy)));goal.x=shoulder.x+along.x;goal.z=shoulder.z+along.z;}
          placeChain(root,chain,goal,elbow);}
      }
      if(enter<1||leave){nodes.forEach((n,i)=>{if(enter<1){n.position.lerp(run.entry[i][0],1-enter);n.quaternion.slerp(run.entry[i][1],1-enter);}
        if(leave){n.position.lerp(base[i][0],leave);n.quaternion.slerp(base[i][1],leave);}});}
      if(enter<1)root.position.lerp(run.root,1-enter);if(leave)root.position.lerp(baseRoot,leave);
      root.updateMatrixWorld(true);
      // Local quaternion blending does not preserve positions. Finish the
      // entry/release with a world-space ball constraint and a flat sole.
      if((enter<1 || leave) && frame>0){
        const ball=joint(left[3]),goal=run.pivot.clone().lerp(baseToe,leave);
        adjustAnkle(left,v().set(goal.x-ball.x,-floor('Left'),goal.z-ball.z));
      }
      // Weight belongs on the left sole. A penetrating swing foot is lifted
      // at its own joints; never balance the whole body on the swinging toes.
      root.position.y-=floor('Left');root.updateMatrixWorld(true);
      const sink=floor('Right');if(sink<-.0001)adjustAnkle(right,v().set(0,-sink+.001,0));
    }
  };
}

