import {MathUtils, Quaternion, Vector3} from 'three';

// Model-space offsets as a fraction of standing height. Only these seated-blade
// bodies have been measured; don't opt a new equipment route in by accident.
const widths={rensei:.145,shogen:.214,sayo:.145,mitsue:.145,shizue:.145,yasurugi:.17,chihaya:.154};

export function freeMotion(f){
  if((f.game?.phase!=='fight'&&!(f.titleShowcase&&f.state==='idle'))||!f.grounded||f.hidden||f.disarmed||
    (f.state!=='idle'&&f.state!=='walk'))return false;
  // Holding away during an incoming strike uses the original guard.
  return !(f.intent?.x<0&&(f.game.f?.some(o=>o!==f&&o.state==='attack')||f.game.projectiles?.length||f.game.pillars?.length));
}

// With the scimitar in his right hand, the walk donor folds Tamotsu's empty
// left hand into his ribs. Unfold only that forearm toward his standing carry.
export function scimitarFreeArm(model,f,height){
  const fore=model.getObjectByName('LeftForeArm'), hand=model.getObjectByName('LeftHand');
  const elbow=new Vector3(), ray=new Vector3(), target=new Vector3();
  const parent=new Quaternion(), turn=new Quaternion(), swing=new Quaternion(), saved=new Quaternion();
  let applied=false;
  return {
    restore(){if(applied)fore.quaternion.copy(saved);applied=false;},
    apply(){
      if(!freeMotion(f))return;
      model.worldToLocal(fore.getWorldPosition(elbow));
      model.worldToLocal(hand.getWorldPosition(ray)).sub(elbow);
      const fold=MathUtils.smoothstep(ray.y/height,-.06,.055);
      if(!fold)return;
      target.copy(ray);
      // The menu's procedural idle holds the wrist farther across the ribs.
      target.x=Math.max(target.x,-(f.titleShowcase ? .035 : .055)*height);
      target.y=Math.min(target.y,-.07*height);
      parent.identity();for(let b=fore.parent;b&&b!==model;b=b.parent)parent.premultiply(b.quaternion);
      parent.invert();ray.normalize().applyQuaternion(parent);target.normalize().applyQuaternion(parent);
      saved.copy(fore.quaternion);applied=true;
      turn.identity().slerp(swing.setFromUnitVectors(ray,target),fold);
      fore.quaternion.premultiply(turn);
    },
  };
}

// A sheathed draw hand has no load to support. Keep a low elbow and wrist on
// their own side of the waist; leave the donor motion alone in front of it.
export function stowedArm(model, fighter, height, drawAmount) {
  const width=widths[fighter.def.id];
  if(!width)return null;
  const bone=n=>model.getObjectByName(n), upper=bone('RightArm'), fore=bone('RightForeArm');
  const wrist=bone('RightHand'), spine=bone('Spine1');
  const at=(b,p)=>model.worldToLocal(b.getWorldPosition(p));
  const center=new Vector3(), pivot=new Vector3(), tip=new Vector3(), axis=new Vector3();
  const parent=new Quaternion(), turn=new Quaternion(), savedUpper=new Quaternion(), savedFore=new Quaternion();
  let applied=false;
  function outside(joint,end,width) {
    at(joint,pivot); at(end,tip);
    const depth=Math.abs(tip.z-center.z)/height;
    const target=center.x-height*width*(1-MathUtils.smoothstep(depth,.095,.19));
    if(tip.x<=target || depth>=.19)return;
    const dx=tip.x-pivot.x, drop=pivot.y-tip.y, radius=Math.hypot(dx,drop);
    if(radius<1e-5 || drop<=0)return;
    const angle=Math.atan2(dx,drop)-Math.asin(MathUtils.clamp((target-pivot.x)/radius,-1,1));
    parent.identity();for(let b=joint.parent;b&&b!==model;b=b.parent)parent.premultiply(b.quaternion);
    axis.set(0,0,-1).applyQuaternion(parent.invert());
    joint.quaternion.premultiply(turn.setFromAxisAngle(axis,Math.min(angle,1.45)));
  }
  return {
    restore(){if(applied){upper.quaternion.copy(savedUpper);fore.quaternion.copy(savedFore);applied=false;}},
    apply(){
      const f=fighter;
      if(!freeMotion(f)||drawAmount()!==0)return;
      savedUpper.copy(upper.quaternion);savedFore.copy(fore.quaternion);applied=true;
      at(spine,center);outside(upper,fore,width);outside(fore,wrist,width+.009);
    },
  };
}
