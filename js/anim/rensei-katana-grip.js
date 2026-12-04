// Fitted to Rensei's posed skin and his finite katana. All translations in
// the small reach solver are targets: arm, forearm and wrist lengths stay native.
import {MathUtils,Matrix4,Quaternion,Vector3} from 'three';
// Post-rotations of the stock closed digit pose, not replacement bind rotations.
const turns={
  RightHand: [-0.09023826, 0.18341578, 0.15152737, 0.96708591],
  RightHandPinky1: [0.69749759, 0.18289280, 0.10368766, 0.68505197],
  RightHandPinky2: [0.31493970, 0.27653191, 0.08525498, 0.90392183],
  RightHandPinky3: [0.13315489, 0.34886068, 0.08529305, 0.92373757],
  RightHandRing1: [0.46561620, 0.50871265, 0.17473048, 0.70276757],
  RightHandRing2: [-0.38151549, 0.05650920, 0.24441724, 0.88967008],
  RightHandRing3: [0.02513350, -0.19703352, 0.04848038, 0.97887474],
  RightHandMiddle1: [0.55605294, -0.33925064, 0.54082113, 0.53219042],
  RightHandMiddle2: [0.42627794, 0.15705799, 0.12484799, 0.88206172],
  RightHandMiddle3: [0.13189271, 0.22164398, -0.03872215, 0.96539052],
  RightHandIndex1: [0.31358015, -0.67856877, 0.12384794, 0.65258992],
  RightHandIndex2: [0.42992810, -0.39911350, 0.09819239, 0.80388339],
  RightHandIndex3: [0.25083149, 0.08257799, -0.03991707, 0.96367581],
  RightHandThumb1: [0.40067371, 0.42754649, 0.33887632, 0.73608927],
  RightHandThumb2: [-0.13174895, -0.67570511, -0.38576614, 0.61420624],
  RightHandThumb3: [-0.49120941, -0.15015877, -0.29633044, 0.80520428],
};
const channelShift=new Vector3(-0.010767669,-0.038362006,0.001965143); // authored blade coordinates, fully drawn
export function renseiKatanaGrip(sword,gripFingers){
  const hand=sword.parent,elbow=hand.parent,arm=elbow.parent,space=arm.parent;
  const joints=Object.entries(turns).map(([name,q])=>({bone:hand.getObjectByName(name),turn:new Quaternion(...q).normalize(),saved:new Quaternion()}));
  const oldShoulder=new Quaternion(),oldArm=new Quaternion(),oldElbow=new Quaternion(),oldHand=new Quaternion(),delta=new Quaternion(),parent=new Quaternion(),identity=new Quaternion();
  const held=sword.position.clone(),heldQ=sword.quaternion.clone(),invHeld=heldQ.clone().invert();
  const wristOnHilt=held.clone().negate().applyQuaternion(invHeld).divide(sword.scale).add(channelShift);
  const closeQ=new Quaternion(),align=new Quaternion();
  for(const j of joints){const f=gripFingers.find(f=>f.bone===j.bone);if(f)j.closed=new Quaternion().setFromAxisAngle(f.axis,f.angle).multiply(j.turn);}
  const socket=sword.position.clone(),socketQ=sword.quaternion.clone(),socketScale=sword.scale.clone(),bladeWorld=new Matrix4(),local=new Matrix4();
  const offset=new Vector3();
  const a=new Vector3(),e=new Vector3(),w=new Vector3(),target=new Vector3(),elbowGoal=new Vector3(),line=new Vector3(),pole=new Vector3(),v=new Vector3(),u=new Vector3();
  const at=(joint,out)=>space.worldToLocal(joint.getWorldPosition(out));let applied=false;
  return {
    restore(){
      if(!applied)return;
      space.quaternion.copy(oldShoulder);arm.quaternion.copy(oldArm);elbow.quaternion.copy(oldElbow);
      for(const j of joints)j.bone.quaternion.copy(j.saved);
      sword.position.copy(socket);sword.quaternion.copy(socketQ);sword.scale.copy(socketScale);applied=false;
    },
    apply(weight){
      if(!weight||!sword.visible)return;
      // Track the moving socket only once the hand is close enough to capture
      // the hilt. A distant seated/drawing sword must not pull the hand to the hip.
      const separation=sword.position.distanceTo(held);
      // Preshape the digits over the draw blend, separately from tracking the
      // approaching hilt. A single distance gate would snap the fingers shut.
      const follow=1-MathUtils.smoothstep(separation,.025,.105),shape=MathUtils.smoothstep(weight,.005,.90);
      weight=shape*(.24+.76*follow);
      if(!weight)return;
      v.copy(channelShift).multiply(sword.scale).applyQuaternion(heldQ);
      offset.copy(wristOnHilt).multiply(sword.scale).applyQuaternion(sword.quaternion).add(sword.position).lerp(v,1-follow);
      // Approach around the guard rim; omit this offset once fully captured.
      v.copy(sword.position).negate().applyQuaternion(closeQ.copy(sword.quaternion).invert());v.y=0;
      if(v.lengthSq()>1e-12)offset.addScaledVector(v.normalize().applyQuaternion(sword.quaternion),.032*4*follow*(1-follow));
      align.slerpQuaternions(identity,closeQ.copy(sword.quaternion).multiply(invHeld),follow);      socket.copy(sword.position);socketQ.copy(sword.quaternion);socketScale.copy(sword.scale);
      sword.updateWorldMatrix(true,false);bladeWorld.copy(sword.matrixWorld);
      oldShoulder.copy(space.quaternion);oldArm.copy(arm.quaternion);oldElbow.copy(elbow.quaternion);oldHand.copy(oldArm).multiply(oldElbow).multiply(hand.quaternion);
      for(const j of joints)j.saved.copy(j.bone.quaternion);
      at(arm,a);at(elbow,e);at(hand,w);
      target.copy(offset).applyQuaternion(oldHand).multiplyScalar(weight).add(w);
      const l1=a.distanceTo(e),l2=e.distanceTo(w);
      // When the native elbow is already straight, rotate the clavicle just
      // enough to make the requested hand target reachable; never lengthen a bone.
      const span=target.length(),clavicle=a.length();
      if(a.distanceTo(target)>l1+l2-.0001 && span>1e-6 && clavicle>1e-6){
        u.copy(target).normalize();v.copy(a).normalize();const theta=v.angleTo(u);
        const limit=Math.acos(Math.max(-1,Math.min(1,(span*span+clavicle*clavicle-(l1+l2-.0001)**2)/(2*span*clavicle))));
        if(theta>limit && theta>1e-6){
          delta.setFromUnitVectors(v,u).slerp(identity,limit/theta);space.quaternion.multiply(delta);
          delta.invert();target.applyQuaternion(delta);oldHand.premultiply(delta);
        }
      }
      line.subVectors(target,a);const d=line.length();line.normalize();
      const radius=Math.min(l1+l2-1e-7,Math.max(Math.abs(l1-l2)+1e-7,d));
      target.copy(a).addScaledVector(line,radius);
      const along=(l1*l1-l2*l2+radius*radius)/(2*radius);
      pole.subVectors(e,a);pole.addScaledVector(line,-pole.dot(line));
      if(pole.lengthSq()>1e-12){
        elbowGoal.copy(a).addScaledVector(line,along).addScaledVector(pole.normalize(),Math.sqrt(Math.max(0,l1*l1-along*along)));
        arm.quaternion.premultiply(delta.setFromUnitVectors(v.subVectors(e,a).normalize(),u.subVectors(elbowGoal,a).normalize()));
        at(hand,w);at(elbow,e);parent.copy(arm.quaternion).invert();
        elbow.quaternion.premultiply(delta.setFromUnitVectors(v.subVectors(w,e).normalize().applyQuaternion(parent),u.subVectors(target,e).normalize().applyQuaternion(parent)));
      }
      // Counter the reach at the wrist, then apply the fitted local wrap.
      hand.quaternion.copy(parent.copy(arm.quaternion).multiply(elbow.quaternion).invert()).multiply(oldHand);
      for(const j of joints){
        if(j.closed)j.bone.quaternion.slerp(j.closed,shape);
        else j.bone.quaternion.multiply(delta.slerpQuaternions(identity,closeQ.copy(align).multiply(j.turn),weight));
      }
      hand.updateWorldMatrix(true,false);local.copy(hand.matrixWorld).invert().multiply(bladeWorld);
      local.decompose(sword.position,sword.quaternion,sword.scale);applied=true;
    },
  };
}

