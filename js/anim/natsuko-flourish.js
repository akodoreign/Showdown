// Natsuko alone. Work in the fighter root's unreflected fight lane (+X forward,
// +Z near camera); only the authored spear and anatomical arms are overridden.
import {MathUtils,Vector3,Quaternion,Matrix4} from 'three';
const V=(x=0,y=0,z=0)=>new Vector3(x,y,z), Q=()=>new Quaternion(), S=MathUtils.smoothstep;
const Y=V(0,1), Z=V(0,0,1), TAU=2*Math.PI;
export function natsukoFlourish(model,prop,f,play){
  const root=model.parent,get=n=>model.getObjectByName(n), watched=[],saved=[];
  function watch(n){const b=get(n);watched.push(b);saved.push(Q());return b;}
  const arm=side=>({upper:watch(side+'Arm'),lower:watch(side+'ForeArm'),hand:watch(side+'Hand')});
  const right=arm('Right'), grip=V(-.024,-.11681,.03238); // fitted barrel in the actual right wrist
  const digits=[];for(const name of ['Index','Middle','Ring','Pinky','Thumb'])for(let j=1;j<=3;j++)digits.push(watch('RightHand'+name+j));
  const tmp=V(),ray=V(),dest=V(),shoulder=V(),elbow=V(),wrist=V(),bend=V(),goal=V(),socket=V();
  const base=V(),axis=V(),baseAxis=V(),offset=V(),along=V(),tangent=V(),normal=V(),basis=new Matrix4();
  const delta=Q(),parent=Q(),frame=Q(),q=Q(),startHand=Q(),identity=Q();
  const rotation=(b,out)=>{out.identity();for(let n=b;n&&n!==root;n=n.parent)out.premultiply(n.quaternion);return out;};
  const point=(b,out)=>root.worldToLocal(b.getWorldPosition(out));
  const barrel=V(.8234,-.5281,.2075).normalize(), fingers=get('RightHandMiddle1').position.clone().projectOnPlane(barrel).normalize();
  const socketFrame=Q().setFromRotationMatrix(basis.makeBasis(barrel,fingers,tmp.crossVectors(barrel,fingers))).invert();
  function aim(b,child,dir){
    rotation(b.parent,parent).invert();ray.copy(child.position).applyQuaternion(b.quaternion).normalize();
    dest.copy(dir).applyQuaternion(parent).normalize();b.quaternion.premultiply(delta.setFromUnitVectors(ray,dest));
  }
  // Two rigid links: solve rotations, never translate a bone or stretch to a target.
  function reach(h,target,pole,weight){
    point(h.upper,shoulder);point(h.lower,elbow);point(h.hand,wrist);
    const a=shoulder.distanceTo(elbow),b=elbow.distanceTo(wrist);
    wrist.lerp(target,weight).sub(shoulder);const d=MathUtils.clamp(wrist.length(),Math.abs(a-b)+.002,a+b-.004);
    wrist.normalize();bend.copy(elbow).sub(shoulder).lerp(pole,weight).projectOnPlane(wrist).normalize();
    const k=(a*a-b*b+d*d)/(2*d);elbow.copy(wrist).multiplyScalar(k).addScaledVector(bend,Math.sqrt(Math.max(0,a*a-k*k)));
    aim(h.upper,h.lower,elbow);aim(h.lower,h.hand,wrist.multiplyScalar(d).sub(elbow));
  }
  const left=arm('Left'),head=watch('Head'),hip=get('LeftUpLeg');
  const leftPole=V(-.13,-.20,-.38),pole=V(-.24,-.31,.13),caught=V(),park=V();
  // Wall stands: erect salute / goblin in a hat: cheeky back tilt /
  // scouting: point the blade up the lane, eyes already on the horizon.
  const finishes=[.10,-.55,1.06],nod=[-.09,.22,-.16],cock=[.05,-.27,.14];
  let applied=false;
  return ()=>{
    if(applied)watched.forEach((b,i)=>b.quaternion.copy(saved[i]));applied=false;play();
    const cue=f.emoteCue;if(!cue||!f.grounded||!prop.visible)return;
    const intro=f.state==='intro'&&cue.kind==='intro'&&(cue.index===0||cue.index===1);
    const round=f.state==='win'&&cue.kind==='roundWin',final=f.state==='win'&&cue.kind==='win'&&Number.isInteger(cue.index)&&cue.index>=0&&cue.index<3;
    if(!intro&&!round&&!final)return;
    const age=f.sf-cue.startFrame,remaining=(f.side===1&&f.game.replyFrame?f.game.replyFrame:f.game.fightFrame)-f.game.pf;
    // The reply is selected immediately before its first fighter update (+1 sf).
    const duration=Math.min(64,age+remaining);if(!(age>0)||intro&&!(age<duration))return;
    const u=intro?age/duration:age/34,weight=intro?S(u,0,.22)*(1-S(u,.78,1)):S(age,0,7);
    const reverse=intro&&cue.index===1;
    const roll=final?TAU*S(age,10,50):(reverse?-1:1)*TAU*S(u,.13,.87);
    const lock=final?S(age,50,63):0;
    const catchAngle=final?finishes[cue.index]*lock:round?.42*S(u,.77,1):0,angle=roll+catchAngle;
    watched.forEach((b,i)=>saved[i].copy(b.quaternion));applied=true;
    point(prop,base);rotation(prop,q);baseAxis.copy(Y).applyQuaternion(q);
    rotation(right.hand,startHand);point(right.hand,socket).add(tmp.copy(grip).applyQuaternion(startHand));
    offset.subVectors(base,socket);
    // A baton rolls in the fingers; don't corkscrew the wrist through a revolution.
    // Keep the palm on the near side of the silhouette and the steel clear of the stage.
    along.set(Math.sin(.52*Math.sin(roll)-catchAngle),-Math.cos(.52*Math.sin(roll)-catchAngle),0);
    tangent.set(.82,-.05,.47).projectOnPlane(along).normalize();
    frame.setFromRotationMatrix(basis.makeBasis(along,tangent,normal.crossVectors(along,tangent))).multiply(socketFrame);
    q.copy(frame);frame.copy(startHand).slerp(q,weight);
    point(right.upper,goal).add(tmp.set(.18+.035*Math.sin(angle),(intro?-.16:-.07)+.045*Math.cos(angle),.33));
    if(final){
      // The crossing lies out in front of her shoulder: the blade goes across
      // the camera plane and the butt stays on the audience side of the torso.
      point(right.upper,goal).add(tmp.set(.38+.03*Math.sin(roll),-.12+.035*Math.sin(2*roll),.30));
      goal.add(tmp.set(-.22,.055,.01).multiplyScalar(lock));
    }
    goal.sub(tmp.copy(grip).applyQuaternion(frame));reach(right,goal,pole,weight);
    right.hand.quaternion.copy(rotation(right.lower,parent).invert()).multiply(frame);
    const open=weight*(.16+.65*Math.sin(angle)**2);
    for(const b of digits)b.quaternion.slerp(identity,open);
    axis.set(Math.sin(angle),Math.cos(angle),0).applyAxisAngle(Y,reverse?.24+.08*Math.sin(angle):.08*Math.sin(angle));
    if(final){
      const x=.50+.33*Math.sin(roll),y=.61*Math.sin(2*roll);
      axis.set(x,y,-Math.sqrt(1-x*x-y*y));
      caught.set(Math.sin(catchAngle),Math.cos(catchAngle),0);
      axis.lerp(caught,lock).normalize();
      // During pickup, raise through the outside vertical before turning into the crossing.
      axis.lerp(Y,1-S(age,4,10)).normalize();
      const attitude=S(age,58,77);
      if(attitude){
        point(hip,park).add(tmp.set(.012,.145,-.13));
        reach(left,park,leftPole,attitude);
        left.hand.quaternion.slerp(identity,.84*attitude);
        head.rotateX(nod[cue.index]*attitude);head.rotateZ(cock[cue.index]*attitude);
      }
    }
    // Blend only the stock-to-upright difference; the actual spin is unwrapped.
    axis.applyQuaternion(q.identity().slerp(delta.setFromUnitVectors(Y,baseAxis),1-weight));
    point(right.hand,socket).add(tmp.copy(grip).applyQuaternion(rotation(right.hand,q)));
    root.localToWorld(socket.addScaledVector(offset,1-weight));model.worldToLocal(socket);prop.position.copy(socket);
    axis.applyQuaternion(rotation(model,parent).invert());prop.quaternion.setFromUnitVectors(Y,axis);
  };
}
