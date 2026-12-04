// Fits selected only by the paused Training motion browser. Never bind these
// to combat states or mutate the cached bank/record. Each call follows a fresh sample.
import {Quaternion, Vector3, MathUtils} from 'three';

const identity = new Quaternion();
const auTarget = '2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf';
const auSource = 'a9d73cf43450ea066ac8604d5d7ff18f29e0eb9772c5c3fc0bbffff0ce40c2a2';
const vec = () => new Vector3();
const quat = () => new Quaternion();

// Solve in the shoulder-parent frame: it remains right-handed even when the
// actor faces left. Keep the sampled elbow plane and complete wrist orientation.
function palmConstraint(model, side) {
  const [arm, elbow, wrist] = ['Arm','ForeArm','Hand'].map(n => model.getObjectByName(side+n));
  const target=vec(), u=vec(), l=vec(), aim=vec(), bend=vec(), mid=vec(), end=vec();
  const first=quat(), second=quat(), hand=quat(), oldUpper=quat(), oldLower=quat();
  return {
    capture() { wrist.getWorldPosition(target); },
    solve() {
      oldUpper.copy(arm.quaternion).normalize(); oldLower.copy(oldUpper).multiply(elbow.quaternion).normalize();
      hand.copy(oldLower).multiply(wrist.quaternion).normalize();
      u.copy(elbow.position).applyQuaternion(oldUpper); l.copy(wrist.position).applyQuaternion(oldLower);
      end.copy(target); arm.parent.worldToLocal(end); end.sub(arm.position);
      const a=u.length(), b=l.length(), reach=MathUtils.clamp(end.length(),Math.abs(a-b)+1e-8,a+b-1e-8);
      aim.copy(end).normalize(); bend.copy(u).addScaledVector(aim,-u.dot(aim));
      if(bend.lengthSq()<1e-12) { bend.copy(l).addScaledVector(aim,-l.dot(aim)); }
      if(bend.lengthSq()<1e-12) { bend.set(Math.abs(aim.x)<.8?1:0,Math.abs(aim.x)<.8?0:1,0);bend.addScaledVector(aim,-bend.dot(aim)); }
      const along=(a*a-b*b+reach*reach)/(2*reach);
      mid.copy(aim).multiplyScalar(along).addScaledVector(bend.normalize(),Math.sqrt(Math.max(0,a*a-along*along)));
      end.copy(aim).multiplyScalar(reach).sub(mid);
      first.setFromUnitVectors(u.normalize(),mid.normalize()).multiply(oldUpper).normalize();
      second.setFromUnitVectors(l.normalize(),end.normalize()).multiply(oldLower).normalize();
      arm.quaternion.copy(first); elbow.quaternion.copy(first.invert()).multiply(second);
      wrist.quaternion.copy(second.invert()).multiply(hand);
    }
  };
}

function fitCartwheel(visual) {
  const {model,root}=visual, [a,b,c]=['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n));
  const palms=['Left','Right'].map(s=>palmConstraint(model,s)), composed=quat(),share=quat();
  return seconds=>{
    palms.forEach(p=>p.capture());
    composed.copy(a.quaternion).multiply(b.quaternion).multiply(c.quaternion).normalize();
    share.identity().slerp(composed,1/3);
    // The two arms reach closest to full extension during the first inversion.
    // Ease the torso fit back there instead of stretching either arm to the old palm.
    const tick=seconds*60;
    const inversion=MathUtils.smoothstep(tick,55,74)*(1-MathUtils.smoothstep(tick,79,87));
    a.quaternion.normalize().slerp(share,.57-.42*inversion);
    b.quaternion.normalize().slerp(share,.94-.54*inversion);
    c.quaternion.copy(a.quaternion).multiply(b.quaternion).invert().multiply(composed);
    root.updateMatrixWorld(true); palms.forEach(p=>p.solve()); root.updateMatrixWorld(true);
  };
}

export function bindPreviewFit(visual,entry,record) {
  if(!entry.folder && entry.id===311 && entry.name==='Stand_Talking_Angry') {
    // The reconstructed head nearly points backward/down in this spoken gesture.
    // Retain the signed rotations and their original timing, including the nods.
    const neck=visual.model.getObjectByName('Neck'), head=visual.model.getObjectByName('Head');
    return ()=>{neck.quaternion.slerp(identity,.58);head.quaternion.slerp(identity,.54);visual.root.updateMatrixWorld(true);};
  }
  if(entry.folder==='capoeira--au' && entry.id===2584354937 && visual.f.def.id==='yasurugi' &&
    record?.targetSha256===auTarget && record.source?.sha256===auSource) return fitCartwheel(visual);
  return null;
}
