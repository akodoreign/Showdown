import {MathUtils,Vector3,Quaternion,Matrix4} from 'three';
import {motionAvailable,legacyMotionAvailable,nativeRecord} from './local-motions.js';
import {bindNativeMotion} from './native-motion.js';
import {lowestSurface} from './impact-recovery.js';

// Native +Z is forward; a +90 degree yaw maps it to the fight axis and
// native -X to near (+Z). Facing reflects X only, never the near/far input.
const near='pro-longbow--standing-dodge-right', far='pro-longbow--standing-dodge-left';
const roll='downloads--running-dive-roll-b46b9a1f49';
const takes=new Set([near,far,roll]);
const v=()=>new Vector3();

// Carry a two-handed weapon with the grip the actor actually entered with.
// A bow sidestep or an empty-handed dive must not spread the two palms apart.
function twoHandCarry(player){
  const {visual,bones,byName}=player,{model,f}=visual;
  const yari=model.getObjectByName('Held_Yari');
  if(!yari&&!model.getObjectByName('Held_Tetsubo'))return;
  const arms=bones.filter(b=>/^(Left|Right)(Shoulder|Arm|ForeArm|Hand)/.test(b.name));
  const guard=arms.map(b=>b.quaternion.clone()), fitted=arms.map(b=>b.quaternion.clone());
  const joints=['Right','Left'].map(side=>['Arm','ForeArm','Hand','HandMiddle1'].map(n=>byName.get(side+n)));
  const joint=b=>b.getWorldPosition(v()), palm=([,,w,k])=>joint(w).lerp(joint(k),yari ? .76 : .72);
  let ready=false;
  function aim(bone,from,to){
    const p=bone.parent;
    p.worldToLocal(from).sub(bone.position).normalize();p.worldToLocal(to).sub(bone.position).normalize();
    bone.quaternion.premultiply(new Quaternion().setFromUnitVectors(from,to));bone.updateWorldMatrix(true,true);
  }
  function place([arm,elbow,hand],offset){
    const a=joint(arm),b=joint(elbow),c=joint(hand),long=b.distanceTo(a),short=c.distanceTo(b);
    const axis=c.clone().add(offset).sub(a),d=MathUtils.clamp(axis.length(),Math.abs(long-short)+.001,long+short-.001);
    axis.normalize();const pole=b.clone().sub(a);pole.addScaledVector(axis,-pole.dot(axis)).normalize();
    const along=(long*long-short*short+d*d)/(2*d),end=a.clone().addScaledVector(axis,d);
    const mid=a.clone().addScaledVector(axis,along).addScaledVector(pole,Math.sqrt(Math.max(0,long*long-along*along)));
    // Preserve the wrist frame about the two-bone reach, including reflected facing.
    const handFrame=new Matrix4().copy(hand.matrixWorld);
    aim(arm,b,mid);aim(elbow,joint(hand),end);
    hand.quaternion.setFromRotationMatrix(new Matrix4().extractRotation(new Matrix4().copy(elbow.matrixWorld).invert().multiply(handFrame)));
  }
  return {
    capture(){ready=false;arms.forEach((b,i)=>guard[i].copy(b.quaternion));},
    sample(){
      if(f.disarmed)return;
      if(!ready){
        arms.forEach((b,i)=>b.quaternion.copy(guard[i]));visual.root.updateMatrixWorld(true);
        const r=palm(joints[0]),l=palm(joints[1]),axis=l.clone().sub(r),gap=axis.length();
        if(gap>.001){
          const offset=axis.multiplyScalar((gap-(yari ? .27 : .22))/(2*gap));
          place(joints[0],offset);place(joints[1],offset.negate());
        }
        arms.forEach((b,i)=>fitted[i].copy(b.quaternion));ready=true;
      }else arms.forEach((b,i)=>b.quaternion.copy(fitted[i]));
    }
  };
}

// Equipment is mounted after skeleton playback (including the separate yari
// layer). Work on the final mounted geometry: pivot an arm, the two-hand chain,
// or a hanging scabbard rather than balancing a fighter on the end of a weapon.
function equipFit(player,carry,seat){
  const {visual}=player,{model,root,f}=visual;
  const saya=model.getObjectByName('Hip_Saya'), groups=[];
  model.traverse(prop=>{
    if(!/^(Held_|Hip_Saya)/.test(prop.name) || (saya&&prop!==saya))return;
    const parts=[];prop.traverse(m=>{if(m.isMesh)parts.push(m);});
    const pivot=prop===saya?saya:prop.parent.isBone?prop.parent.parent.parent:player.byName.get('Spine2');
    groups.push({prop,pivot,parts,external:prop.parent===model});
  });
  const socket=saya?.quaternion.clone(), sync=visual.syncEquipment;
  const low=v(), point=v(), pivotPos=v(), end=v(), ray=v(), aim=v();
  const rotation=new Quaternion(), delta=new Matrix4(), before=new Matrix4(), local=new Matrix4();
  let swung=false;
  function bottom(parts){
    let y=Infinity;
    for(const m of parts){
      const a=m.geometry.attributes.position,e=m.matrixWorld.elements;
      for(let i=0;i<a.count;i++){
        const x=a.getX(i),py=a.getY(i),z=a.getZ(i),wy=e[1]*x+e[5]*py+e[9]*z+e[13];
        if(wy<y){y=wy;low.set(x,py,z).applyMatrix4(m.matrixWorld);}
      }
    }
    return y;
  }
  visual.syncEquipment=(...args)=>{
    if(swung){saya.quaternion.copy(socket);swung=false;}
    sync?.(...args);
    if(!f.grounded || (f.state!=='roll' && f.state!=='dodge')){carry?.capture();return;}
    seat();
    for(let pass=0;pass<8;pass++){
      let changed=false;
      for(const {prop,pivot,parts,external} of groups){
        if(!prop.visible || bottom(parts)>=f.y+.002)continue;
        pivot.getWorldPosition(pivotPos);ray.subVectors(low,pivotPos);
        const radius=ray.length(),vertical=MathUtils.clamp(f.y+.006-pivotPos.y,-radius,radius);
        end.set(ray.x,0,ray.z);if(end.lengthSq()<1e-10)end.set(0,0,1);
        end.setLength(Math.sqrt(Math.max(0,radius*radius-vertical*vertical)));end.y=vertical;end.add(pivotPos);
        const parent=pivot.parent;
        parent.worldToLocal(aim.copy(end)).sub(pivot.position).normalize();
        parent.worldToLocal(point.copy(low)).sub(pivot.position).normalize();
        if(external)before.copy(pivot.matrixWorld).invert();
        pivot.quaternion.premultiply(rotation.setFromUnitVectors(point,aim));pivot.updateWorldMatrix(true,true);
        if(external){ // Both palms moved rigidly with the chest. Carry the mounted prop with them.
          delta.multiplyMatrices(pivot.matrixWorld,before);
          local.copy(model.matrixWorld).invert().multiply(delta).multiply(prop.matrixWorld);
          local.decompose(prop.position,prop.quaternion,prop.scale);prop.updateWorldMatrix(true,true);
        }else if(prop===saya){swung=true;sync?.(...args);} // seat the blade in its moving scabbard
        changed=true;
      }
      if(!changed)break;
      seat();
    }
  };
}

export function evasionPose(player,bank,entries,rules){
  const {visual,bones,hips}=player,{model,root,f}=visual, native=new Map();
  const nodes=[root,model,...bones], opposite=bones.map(b=>player.byName.get(b.name.replace(/^(Left|Right)/,s=>s==='Left'?'Right':'Left')));
  const mirrorAngles=bones.map(b=>b.quaternion.clone());
  const at=v();
  let surface;
  function seat(){
    // A tumbling body's support changes from palms to shoulders, back and feet.
    // Blended skin can extend below both of its nearest joint extrema.
    surface??=Array.from({length:player.body.geometry.attributes.position.count},(_,i)=>i);
    root.updateMatrixWorld(true);
    root.position.y+=f.y-lowestSurface(player.body,surface,at);root.updateMatrixWorld(true);
  }
  const carry=twoHandCarry(player);
  equipFit(player,carry,seat);
  let key='',previous=-1,binding;
  function load(rows){
    for(const row of rows)if(takes.has(row.folder)&&motionAvailable(row,f.def.id))
      nativeRecord(row,f.def.id).then(record=>native.set(row.folder,bindNativeMotion(model,record,{travel:false}))).catch(()=>{});
  }
  function apply(saved){
    const isRoll=f.state==='roll', positive=f.evadeDir!==-1;
    const slug=isRoll?roll:positive?near:far;
    // Never switch from the public sampler halfway through an action if a
    // request completes mid-move. Repeated renders sample the same frame.
    const id=slug+':'+f.evadeDir;
    if(id!==key||f.sf<previous){key=id;binding=native.get(slug);}
    previous=f.sf;
    const move=rules[f.state],last=Math.max(1,(move.duration??move.frames)-1),phase=MathUtils.clamp(f.sf/last,0,1);
    const weight=MathUtils.smoothstep(f.sf,0,3)*MathUtils.smoothstep(last-f.sf,0,4);
    if(!weight){carry?.sample();return;}
    if(binding){
      // Trim the run-in and trailing jog. Reverse the same shoulder turn for retreat.
      const t=isRoll?MathUtils.lerp(.18,1.55,positive?phase:1-phase):binding.clip.duration*phase;
      binding.sample(t);
    }else{
      // The final tucked revolution of Sprint_Roll_and_Flip, without its
      // approach or airborne root. Stand_Dodge has one outward-and-return beat.
      const entry=entries.get(isRoll?401:156);
      if(!entry||!legacyMotionAvailable(entry,f.def.id))return;
      if(player.entry!==entry)player.select(entry,bank.data);
      player.sample(isRoll?MathUtils.lerp(1.45,2.20,positive?phase:1-phase):MathUtils.lerp(.04,1.04,phase),false,false);
      if(!isRoll&&!positive){
        opposite.forEach((bone,i)=>mirrorAngles[i].copy(bone.quaternion));
        bones.forEach((b,i)=>{const q=mirrorAngles[i];b.quaternion.set(q.x,-q.y,-q.z,q.w);});
      }
    }
    root.position.set(f.x,f.y,f.z??0);root.scale.set(f.facing,1,1);root.quaternion.identity();
    model.rotation.set(0,Math.PI/2,0);model.position.set(0,0,0);
    // The sampled local hip rotation is the turn. Root travel has already
    // happened in the sim; do not accumulate the donor's displacement again.
    hips.position.x=player.rest.get('Hips').x;hips.position.z=player.rest.get('Hips').z;
    for(let i=0;i<nodes.length;i++){
      const n=nodes[i]; n.quaternion.slerp(saved[i][1],1-weight);n.position.lerp(saved[i][0],1-weight);
    }
    carry?.sample();
    root.position.x=f.x;root.position.z=f.z??0;
    root.updateMatrixWorld(true);
  }
  return {load,apply,reset(){key='';}};
}
