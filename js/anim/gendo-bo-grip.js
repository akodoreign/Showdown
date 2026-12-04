// Gendo's native right hand and primary binding, fitted on the posed skin.
// Wrist-local rotations only: the inverse wrist rotation on the original socket
// cancels the correction in prop world space, including on the mirrored fighter.
import { Quaternion } from 'three';

const wrap = { // proximal / middle / distal flexion and knuckle spread, radians
  Thumb:  [.44332, .50702, .27550, .30870],
  Index:  [1.64070, .88962, .22700, .20817],
  Middle: [1.50096, .36133, .26226, .27090],
  Ring:   [1.34506, 1.05987, .76336, .18165],
  Pinky:  [1.17984, .60382, .45928, .25252],
};

export function gendoBoGrip(staff) {
  const hand = staff.parent, digit = (name,j) => hand.getObjectByName('RightHand'+name+j);
  const long = digit('Middle',1).position.clone().normalize();
  const across = digit('Index',1).position.clone().sub(digit('Pinky',1).position).projectOnPlane(long).normalize();
  const close = across.clone().cross(long); close.multiplyScalar(Math.sign(close.z));
  const thumb = close.clone().multiplyScalar(.55).addScaledVector(across,-.85).normalize();
  const joints = [];
  for (const [d,angles] of Object.entries(wrap)) {
    for (let j=0;j<3;j++) {
      const bone=digit(d,j+1), axis=digit(d,j+2).position.clone().cross(d==='Thumb'?thumb:close).normalize();
      const pose=new Quaternion().setFromAxisAngle(axis,angles[j]);
      if (j===0) pose.premultiply(new Quaternion().setFromAxisAngle(close,angles[3]));
      joints.push({bone,pose,saved:new Quaternion()});
    }
  }
  const turn=new Quaternion(.17252360,.00717850,-.15058252,.97340073).normalize();
  const inverse=turn.clone().invert(), wrist=new Quaternion();
  const socket=staff.position.clone(), socketQ=staff.quaternion.clone();
  let applied=false;
  return {
    apply() {
      if (!staff.visible || applied) return;
      wrist.copy(hand.quaternion);socket.copy(staff.position);socketQ.copy(staff.quaternion);
      hand.quaternion.multiply(turn);
      staff.position.applyQuaternion(inverse);staff.quaternion.premultiply(inverse);
      for(const {bone,pose,saved} of joints){saved.copy(bone.quaternion);bone.quaternion.copy(pose);}
      hand.updateWorldMatrix(true,true);
      applied=true;
    },
    restore() {
      if (!applied) return;
      hand.quaternion.copy(wrist);staff.position.copy(socket);staff.quaternion.copy(socketQ);
      for(const {bone,saved} of joints)bone.quaternion.copy(saved);
      hand.updateWorldMatrix(true,true);
      applied=false;
    },
  };
}
