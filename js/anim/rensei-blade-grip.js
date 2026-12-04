import {MathUtils,Quaternion,Vector3} from 'three';

// Post-playback, model-space clearance for the lowered free arm on Rensei.
export function renseiBladeClearance(model,fighter,saya){
  const arm=model.getObjectByName('LeftArm'),elbow=model.getObjectByName('LeftForeArm'),hand=model.getObjectByName('LeftHand');
  const wrist=new Vector3(),belt=new Vector3(),pivot=new Vector3(),axis=new Vector3(),parent=new Quaternion(),turn=new Quaternion();
  const pos=(bone,v)=>model.worldToLocal(bone.getWorldPosition(v));
  function rotate(bone,x,y,z,angle){
    parent.identity();for(let p=bone.parent;p&&p!==model;p=p.parent)parent.premultiply(p.quaternion);
    axis.set(x,y,z).applyQuaternion(parent.invert());bone.quaternion.premultiply(turn.setFromAxisAngle(axis,angle));
  }
  const smooth=MathUtils.smoothstep,clamp=MathUtils.clamp;
  let returning=false;
  return ()=>{
    const heavy=fighter.state==='attack'&&fighter.move?.normal&&fighter.move.name==='heavy';
    if(fighter.game?.phase!=='fight'||fighter.disarmed||!fighter.grounded){returning=false;return;}
    if(heavy||fighter.state==='walk')returning=true;
    else if(fighter.state!=='idle'||!returning){returning=false;return;}
    pos(hand,wrist);pos(saya,belt);pos(arm,pivot);
    const low=1-smooth(wrist.y-belt.y,.04,.24),rear=1-smooth(wrist.z-belt.z,.07,.228);
    if(!low||!rear){if(fighter.state==='idle')returning=false;return;}
    const dx=wrist.x-pivot.x,dy=pivot.y-wrist.y;
    const target=belt.x+.095-pivot.x;
    const angle=clamp(Math.asin(clamp(target/Math.max(.001,Math.hypot(dx,dy)),-1,1))-Math.atan2(dx,dy),0,.40);
    rotate(arm,0,0,1,angle*rear*low);
    // Ease in front of the pommel where the free wrist enters and leaves the belt line.
    rotate(elbow,-1,0,0,(.25*Math.sin(Math.PI*Math.sqrt(rear))+.10*rear)*low);
  };
}

