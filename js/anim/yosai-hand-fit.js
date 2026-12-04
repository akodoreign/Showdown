import {MathUtils,Quaternion,Vector3} from 'three';

const opening=MathUtils.degToRad(15);

// Render-only fit: do not let presentation transforms enter the next native
// sample (in particular, the guard captured by grounded kicks on entry).
export function yosaiHandFit({f,model}) {
  if(f.def.id!=='yosai')return null;
  const arms=['Left','Right'].map(side=>{
    const hand=model.getObjectByName(side+'Hand');
    const elbow=hand.parent;
    return {hand,elbow,scale:hand.scale.clone(),rotation:elbow.quaternion.clone(),
      upper:elbow.position.clone().normalize(),lower:hand.position.clone().normalize(),reach:hand.position.length()};
  });
  const chest=model.getObjectByName('Spine2');
  const distal=new Vector3(),axis=new Vector3(),forward=new Vector3(),turn=new Quaternion();
  let opened=false;
  return {
    restore(){
      for(const {hand,elbow,scale,rotation} of arms){
        hand.scale.copy(scale);
        if(opened)elbow.quaternion.copy(rotation);
      }
    },
    apply(){
      opened=f.game?.phase==='fight' && f.grounded && !f.hidden &&
        (f.state==='idle' || (f.state==='attack' && f.move?.normal && f.move.name==='heavyKick'));
      for(const {hand,elbow,scale,rotation,upper,lower,reach} of arms){
        scale.copy(hand.scale);hand.scale.multiplyScalar(1.06);
        if(!opened)continue;
        rotation.copy(elbow.quaternion);
        // Extend in the sampled elbow plane, in upper-arm space (before facing reflection).
        distal.copy(lower).applyQuaternion(rotation);
        axis.crossVectors(distal,upper);
        if(axis.lengthSq()>1e-12)elbow.quaternion.premultiply(
          turn.setFromAxisAngle(axis.normalize(),Math.min(opening,distal.angleTo(upper))));
        // The fallback sometimes folds the trailing palm into the ribs. Only
        // for a tucked wrist, swing the forearm around the upper-arm ray
        // toward chest-forward. This preserves the fitted elbow angle.
        turn.identity();
        for(let joint=elbow.parent;joint && joint!==chest;joint=joint.parent)turn.premultiply(joint.quaternion);
        forward.set(0,0,1).applyQuaternion(turn.invert());
        const depth=elbow.position.dot(forward)/reach+distal.dot(forward);
        const tuck=1-MathUtils.smoothstep(depth,.30,.75);
        if(tuck){
          distal.copy(lower).applyQuaternion(elbow.quaternion);
          const steer=MathUtils.clamp(2*axis.crossVectors(distal,forward).dot(upper),-1,1);
          elbow.quaternion.premultiply(turn.setFromAxisAngle(upper,steer*opening*tuck));
        }
      }
    }
  };
}
