// Natsuko alone. Work in the fighter root's unreflected fight lane (+X forward,
// +Z near camera). Leave the stock trunk and planted legs alone.
import {MathUtils,Vector3,Quaternion,Matrix4,Object3D} from 'three';
const V=(x=0,y=0,z=0)=>new Vector3(x,y,z), Q=()=>new Quaternion(), S=MathUtils.smoothstep;
const X=V(1,0,0),Y=V(0,1),Z=V(0,0,1),TAU=2*Math.PI;
// Half-turn of finger passes fitted on the native skinned right hand (the
// cylinder repeats after 180°). Columns: shaft slope, pad offset in metres,
// then [opening, splay, knuckle tilt] for thumb/index/middle/ring/pinky.
const passes=[
  [0.212,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
  [0.12,0,0,0,0,0.25,0,0,0,0,0,0,0,0,0.5,0,0],
  [0.12,0,0,0,0,0.25,0,0,0,0,0,0,0,0,0.5,0,0],
  [0.12,0,0,0,0,0.5,0,0,0,0,0,0,0,0,0.5,0,0],
  [0,0,0.25,0,0,0.5,0,0,0,0,0,0,0,0,0.5,0,0],
  [0,0,0.25,0,0,0.5,0,0,0,0,0,0,0,0,0.5,0,0],
  [0,0,0.25,0,0,0.5,0,0,0,0,0,0,0,0,0.25,0,0],
  [0.12,0,0,0,0.35,0.75,0.28,0,0,0,0,0,0,0,0,0,0],
  [0,0,0.25,0,0,0.75,0,0,0,0,0,0,0,0,0,0,0],
  [0,0,0.25,0.28,0,0.75,0,0,0,0,0,0,0,0,0,0,0],
  [0,0,0.25,0.28,0,0.75,0,0,0,0,0,0,0,0,0,0,0],
  [0,0,0.25,0.28,0,0.75,0,0,0,0,0,0,0,0,0,0,0],
  [-0.12,0,0.25,0.28,0,0,0,0,0,0,0,0,0,0,0,0,0],
  [-0.12,0,0,0.28,0,0,0,0,0,0,0,0,0,0,0,0,0],
  [0,0,0,0.28,0.35,0,0,0,0,0,0,0,0,0,0.25,0,0],
  [0.12,0,0,0.28,0.35,0,0,0,0,0,0,0.25,0,0,0.25,0,0.35],
  [0.12,0,0,0.55,0.35,0,0,0,0,0,0,0.25,0,0,0.25,0,0.35],
  [0.12,0,0,0.55,0.35,0,0,0,0,0,0,0.25,0,0,0.5,0,0.35],
  [0.12,0,0,0.55,0.35,0,0,0,0,0,0,0.25,0,0,0.5,0,0.35],
  [0.12,0,0,0.55,0.35,0,0,0,0.25,0,0,0.25,0.28,0,0.75,0,0.35],
  [0.12,0,0,0.55,0,0,0,0,0,0.28,0,0,-0.28,0,0.75,0.28,0.35],
  [0.12,0.003,0,0.55,0,0,0,0,0.25,0.28,0,0,-0.28,0,0.75,0.28,0.35],
  [0.12,0.003,1,-0.55,0.35,0,0,0,0.5,0.28,0,0,-0.28,0,1,0.28,0.35],
  [0.12,0.003,1,-0.55,0.35,0,0,0,0.5,0.28,0,0,-0.28,0,1,0.28,0.35],
  [0.12,0.003,1,-0.55,0.35,0,0,0,0.75,0.28,0,0,-0.28,0,1,0.55,0.35],
  [0.12,0.003,1,-0.55,0.35,0,0,0,1,0,0,0,-0.28,0,1,0.55,0.35],
  [0.12,0.003,0.75,-0.55,0.35,0,0,0,1,0,0,0,0,0,1,0.55,0.35],
  [0.12,0.006,0.75,-0.55,0,0,0,0,0.5,0,0.35,0,0,0,1,0.55,0.35],
  [0.24,0.006,0.75,-0.55,0,0,0,0,0.75,0,0.35,0,0,0,1,0.55,0.35],
  [0.24,0.006,1,-0.28,0,0,0,0,0.75,0,0.35,0,0,0,1,0.55,0.35],
  [0.24,0.006,0.75,-0.28,0,0,0,0,0.5,-0.28,0.35,0,0,0,0.5,-0.55,-0.35],
  [0.24,0.003,0.5,-0.28,0,0,0,0,0.5,-0.55,0,0.25,0,0,0.5,-0.55,-0.35],
  [0.24,0.003,0.25,-0.28,0,0,0.28,0,0.75,-0.28,0,0,0.28,0,0.5,-0.55,-0.35],
  [0.24,0.003,0.25,0,0,0,0,0,0.5,-0.28,0,0.25,0.28,0,0.5,-0.55,0],
  [0.24,0,0,0,0,0,0,0,0.25,-0.28,0,0.5,0.28,0,0.5,-0.55,0],
  [0.24,0,0,0,0,0,0,0,0,-0.28,0,0.25,0.55,0,0.5,-0.55,0],
  [0.12,0,0,0,0,0,0,0,0.25,0,0,0.5,0.28,0.35,0.5,-0.55,0],
  [0.12,0,0,0,0,0,0,0,0,0,0,0.75,0,0.35,0.5,-0.55,0],
  [0.12,0,0,0,0,0,0,0,0,0,0,0.75,0,0.35,0.5,-0.55,0],
  [0.12,0.003,0,0,0,0,0,0,0,0,0,0.75,0,0.35,0.5,-0.55,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.75,0,0.35,0.5,-0.28,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.5,-0.28,0.35,0.5,-0.28,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.5,0,0.35,0.25,-0.28,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.5,0,0.35,0.25,0,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.25,0,0.35,0.25,0,0],
  [0.12,0.003,0,0,0.35,0,0,0,0,0,0,0.25,0,0.35,0,0,0],
  [0,0.003,0,0.28,0.35,0,0,0,0.25,0,0,0.25,0,0,0,0,0],
  [-0.24,0.003,0,0.28,0,0,0,0,0,0,0,0,0,0,0,0,0],
];
// Integral of a ramp / constant velocity / ramp. Never interpolate spin endpoints.
function turn(t,a,b){const u=MathUtils.clamp((t-a)/(b-a),0,1),r=.14;
  return (u<r?u*u/(2*r):u>1-r?1-r-(1-u)**2/(2*r):u-r/2)/(1-r);}
export function natsukoFlourish(model,prop,f,play){
  if(f.def.id!=='natsuko')return play;
  const root=model.parent,get=n=>model.getObjectByName(n), watched=[],saved=[];
  function watch(n){const b=get(n);watched.push(b);saved.push(Q());return b;}
  const arm=side=>({upper:watch(side+'Arm'),lower:watch(side+'ForeArm'),hand:watch(side+'Hand')});
  const right=arm('Right'), grip=V(-.024,-.11681,.03238); // fitted barrel in the actual right wrist
  const digits=[];for(const name of ['Thumb','Index','Middle','Ring','Pinky'])for(let j=1;j<=3;j++)digits.push(watch('RightHand'+name+j));
  const tmp=V(),ray=V(),dest=V(),shoulder=V(),elbow=V(),wrist=V(),bend=V(),goal=V(),socket=V();
  const base=V(),axis=V(),baseAxis=V(),offset=V(),along=V(),tangent=V(),normal=V(),basis=new Matrix4();
  const delta=Q(),parent=Q(),frame=Q(),targetFrame=Q(),q=Q(),startHand=Q(),identity=Q();
  const localAxis=V(),stockLocal=V(),rollGrip=grip.clone(),pure=V(),blended=V();
  const stockRel=Q(),seatQ=Q(),spinQ=Q(),tiltQ=Q(),pivot=new Object3D();
  pivot.name='Natsuko_YariSpinPivot';right.hand.add(pivot);pivot.position.copy(grip);
  const shaft=prop.getObjectByName('shaft');shaft.geometry.computeBoundingBox();
  const mid=prop.worldToLocal(shaft.localToWorld(shaft.geometry.boundingBox.getCenter(V()))).y;
  const catchStation=-.04; // original fitted drive-hand station, inside primary_wrap
  const rotation=(b,out)=>{out.identity();for(let n=b;n&&n!==root;n=n.parent)out.premultiply(n.quaternion);return out;};
  const point=(b,out)=>root.worldToLocal(b.getWorldPosition(out));
  const barrel=V(.8234,-.5281,.2075).normalize(), fingers=get('RightHandMiddle1').position.clone().projectOnPlane(barrel).normalize();
  const socketFrame=Q().setFromRotationMatrix(basis.makeBasis(barrel,fingers,tmp.crossVectors(barrel,fingers))).invert();
  function aim(b,child,dir,untwist){
    if(untwist)b.quaternion.slerp(identity,untwist);
    rotation(b.parent,parent).invert();ray.copy(child.position).applyQuaternion(b.quaternion).normalize();
    dest.copy(dir).applyQuaternion(parent).normalize();b.quaternion.premultiply(delta.setFromUnitVectors(ray,dest));
  }
  // Two rigid links: solve rotations, never translate a bone or stretch to a target.
  function reach(h,target,pole,weight,untwist=0){
    point(h.upper,shoulder);point(h.lower,elbow);point(h.hand,wrist);
    const a=shoulder.distanceTo(elbow),b=elbow.distanceTo(wrist);
    wrist.lerp(target,weight).sub(shoulder);const d=MathUtils.clamp(wrist.length(),Math.abs(a-b)+.002,a+b-.004);
    wrist.normalize();bend.copy(elbow).sub(shoulder).lerp(pole,weight).projectOnPlane(wrist).normalize();
    const k=(a*a-b*b+d*d)/(2*d);elbow.copy(wrist).multiplyScalar(k).addScaledVector(bend,Math.sqrt(Math.max(0,a*a-k*k)));
    aim(h.upper,h.lower,elbow,untwist);aim(h.lower,h.hand,wrist.multiplyScalar(d).sub(elbow),untwist);
  }
  // One forearm-local hand pose for the whole reach. The spin pivot, not
  // the wrist or its IK target, owns all shaft turns.
  const foreRay=right.hand.position.clone().normalize();
  const padRay=get('RightHandMiddle1').position.clone().normalize();
  const roundHand=Q().setFromUnitVectors(padRay,foreRay);
  const padUp=Z.clone().applyQuaternion(roundHand).projectOnPlane(foreRay).normalize();
  roundHand.premultiply(Q().setFromAxisAngle(V().crossVectors(padUp,foreRay).normalize(),0.43));
  const left=arm('Left'),head=watch('Head'),hip=get('LeftUpLeg');
  const leftPole=V(-.13,-.20,-.38),pole=V(-.16,-.28,-.20),caught=V(),park=V();
  // Wall stands: erect salute / goblin in a hat: cheeky back tilt /
  // scouting: point the blade up the lane, eyes already on the horizon.
  const fingerRay=get('LeftHandMiddle1').position.clone().normalize(),palmNormal=Z.clone().projectOnPlane(fingerRay).normalize();
  const hipFrame=Q().setFromRotationMatrix(basis.makeBasis(fingerRay,palmNormal,tmp.crossVectors(fingerRay,palmNormal))).invert();
  const hipDown=V(.26,-.96,.02).normalize(),hipIn=Z.clone().projectOnPlane(hipDown).normalize();
  hipFrame.premultiply(Q().setFromRotationMatrix(basis.makeBasis(hipDown,hipIn,tmp.crossVectors(hipDown,hipIn))));
  const finishes=[.10,-.55,1.06],nod=[-.09,.22,-.16],cock=[.05,-.27,.14];
  const freeX=[-.10,-.16,.04],freeY=[-.40,-.30,-.46];
  // KO110 simultaneously changes the stock stance and starts the round line.
  // Keep its entry hand/mount inverse during pickup instead of following the
  // unrelated palm-up rear victory grip as it turns over underneath the wheel.
  const pickup=[right.upper,right.lower,right.hand,...digits],original=pickup.map(Q);
  const entryQ=Q(),entryOffset=V();let entryCue=null,applied=false;
  return ()=>{
    if(applied)watched.forEach((b,i)=>b.quaternion.copy(saved[i]));applied=false;play();
    const cue=f.emoteCue;if(!cue||!f.grounded||!prop.visible)return;
    const intro=f.state==='intro'&&cue.kind==='intro'&&(cue.index===0||cue.index===1);
    const round=f.state==='win'&&cue.kind==='roundWin',final=f.state==='win'&&cue.kind==='win'&&Number.isInteger(cue.index)&&cue.index>=0&&cue.index<3;
    if(!intro&&!round&&!final)return;
    const age=f.sf-cue.startFrame,remaining=(f.side===1&&f.game.replyFrame?f.game.replyFrame:f.game.fightFrame)-f.game.pf;
    // The reply is selected immediately before its first fighter update (+1 sf).
    if(round&&age===0){entryCue=cue;pickup.forEach((b,i)=>original[i].copy(b.quaternion));
      rotation(right.hand,q).invert();entryQ.copy(q).multiply(rotation(prop,parent));
      entryOffset.copy(point(prop,tmp)).sub(point(right.hand,socket)).applyQuaternion(q);
    }
    const duration=Math.min(64,age+remaining);if(!(age>0)||intro&&(age<=1||!(age<duration)))return;
    const u=intro?age/duration:0,weight=intro?S(u,0,.22)*(1-S(u,.78,1)):S(age,0,7);
    const reverse=intro&&cue.index===1;
    const roll=round?Math.max(0,age-5)*TAU/32:final?TAU*turn(age,10,50):(reverse?-1:1)*TAU*turn(u,.22,.78);
    const lock=final?S(age,50,63):0;
    const catchAngle=final?finishes[cue.index]*lock:0,angle=roll+catchAngle;
    watched.forEach((b,i)=>saved[i].copy(b.quaternion));applied=true;
    const seeded=round&&entryCue===cue;
    if(seeded)pickup.forEach((b,i)=>b.quaternion.copy(original[i]));
    rotation(right.hand,startHand);point(right.hand,socket);
    if(seeded){base.copy(entryOffset).applyQuaternion(startHand).add(socket);q.copy(startHand).multiply(entryQ);}
    else{point(prop,base);rotation(prop,q);}
    baseAxis.copy(Y).applyQuaternion(q);stockRel.copy(startHand).invert().multiply(q);
    socket.add(tmp.copy(grip).applyQuaternion(startHand));
    offset.subVectors(base,socket);
    // A baton rolls in the fingers; don't corkscrew the wrist through a revolution.
    // Keep the palm on the near side of the silhouette and the steel clear of the stage.
    axis.set(Math.sin(angle),Math.cos(angle),0).applyAxisAngle(Y,reverse?.24+.08*Math.sin(angle):.08*Math.sin(angle));
    if(final){
      const x=.50+.33*Math.sin(roll),y=.61*Math.sin(2*roll);
      axis.set(x,y,-Math.sqrt(1-x*x-y*y));
      caught.set(Math.sin(catchAngle),Math.cos(catchAngle),0);
      axis.lerp(caught,lock).normalize();
      // During pickup, raise through the outside vertical before turning into the crossing.
      axis.lerp(Y,1-S(age,4,10)).normalize();
    }

    stockLocal.copy(baseAxis).applyQuaternion(q.copy(startHand).invert());
    // The stock win moves from a palm-down carry to a palm-up rear pose.
    // A round cue starts in the former; don't switch gripping ends mid-wheel.
    const sign=round?-1:stockLocal.dot(barrel)<0?-1:1;
    // Independent wrist-local spin channel. On the wheel the axis crosses
    // the pads; on the eight it fans through the web as the blade rolls.
    // Keep the approved pickup; seat the wheel farther out, with the palm
    // turned toward the forearm rather than folded back across the ribs.
    const openRound=round?S(age,4,8):0;
    const phase=final?-.36*Math.sin(roll):-roll+.645*openRound;
    spinQ.setFromAxisAngle(Z,phase);pure.copy(barrel).multiplyScalar(sign).applyQuaternion(spinQ);
    const step=phase*passes.length/Math.PI,whole=Math.floor(step),i=MathUtils.euclideanModulo(whole,passes.length),j=(i+1)%passes.length,t=step-whole;
    const pad=k=>MathUtils.lerp(passes[i][k],passes[j][k],t);
    const slope=MathUtils.lerp(passes[i][0],(j===0?-1:1)*passes[j][0],t)*(Math.floor(whole/passes.length)%2?-1:1);
    localAxis.copy(pure);localAxis.z=sign*slope*Math.hypot(pure.x,pure.y);localAxis.normalize();
    tiltQ.setFromUnitVectors(pure,localAxis); // small elevation, not the spin
    if(final){
      along.copy(axis).multiplyScalar(sign);
      tangent.set(.68,-.05,.85).projectOnPlane(along).normalize();
      targetFrame.setFromRotationMatrix(basis.makeBasis(along,tangent,normal.crossVectors(along,tangent))).multiply(socketFrame);
      targetFrame.multiply(q.copy(tiltQ).multiply(spinQ).invert());
    }else{
      // Roll on the same side of the palm throughout the wheel. The
      // longitudinal passage uses the finger pads instead of the closed wrap.
      const bank=reverse?.24+.08*Math.sin(angle):.08*Math.sin(angle);
      along.copy(localAxis);
      normal.copy(Z).projectOnPlane(along).normalize();
      q.setFromRotationMatrix(basis.makeBasis(along,tangent.crossVectors(normal,along),normal)).invert();
      normal.copy(Z).applyAxisAngle(Y,bank);
      if(round)normal.set(0,0,1).applyAxisAngle(Y,MathUtils.lerp(bank,.112-bank,openRound)).projectOnPlane(axis).normalize();
      targetFrame.setFromRotationMatrix(basis.makeBasis(axis,tangent.crossVectors(normal,axis),normal)).multiply(q);
    }
    along.copy(barrel).multiplyScalar(sign);normal.copy(Z).projectOnPlane(along).normalize();
    seatQ.setFromRotationMatrix(basis.makeBasis(tangent.crossVectors(along,normal),along,normal));
    frame.copy(startHand).slerp(targetFrame,weight);
    rollGrip.copy(grip);
    rollGrip.z+=pad(1)*weight;
    if(weight===1)blended.copy(localAxis);
    else blended.copy(stockLocal).applyQuaternion(q.identity().slerp(delta.setFromUnitVectors(stockLocal,localAxis),weight));
    pivot.position.copy(rollGrip);
    pivot.quaternion.copy(tiltQ).multiply(spinQ).multiply(q.copy(stockRel).slerp(seatQ,weight));
    if(final)pivot.quaternion.multiply(q.setFromAxisAngle(Y,roll));
    // Fade the original attachment offset, never the unwrapped rotation.
    if(weight<1)pivot.quaternion.premultiply(delta.setFromUnitVectors(tmp.copy(Y).applyQuaternion(pivot.quaternion),blended));
    point(right.upper,goal).add(tmp.set(sign*.12+.035*Math.sin(angle),(intro?-.16:-.07)+.045*Math.cos(angle),.33));
    
    if(reverse)goal.add(tmp.set(-.035,.105,.015).multiplyScalar((1-Math.cos(roll))*.5));
    if(final){
      // The crossing lies out in front of her shoulder: the blade goes across
      // the camera plane and the butt stays on the audience side of the torso.
      point(right.upper,goal).add(tmp.set(.38+.03*Math.sin(roll),-.12+.035*Math.sin(2*roll),.30));
      goal.add(tmp.set(-.22,.055,.01).multiplyScalar(lock));
    }
    if(final)pole.set(-.24,-.31,.12);else if(round)pole.set(.22,-.27,-.18).lerp(tmp.set(.285,-1,-.886),openRound);else pole.set(-sign*.30,-.17,-.20);
    if(round){
      // Shoulder-relative start and end keep the arm line intact in either facing.
      const t=S(age,6,58),ext=S(age,5,16);
      goal.add(tmp.set(.002,.075,.075).multiplyScalar(openRound)).sub(tmp.copy(rollGrip).applyQuaternion(frame));
      goal.lerp(point(right.upper,shoulder).add(tmp.set(MathUtils.lerp(.10,0.477,t),MathUtils.lerp(-.14,-0.123,t),MathUtils.lerp(.35,-0.07,t)+0.14*Math.sin(Math.PI*t))),ext);
      pole.lerp(tmp.set(-0.03,-.48,0.5),ext);
      reach(right,goal,pole,weight,weight);
      right.hand.quaternion.copy(rotation(right.lower,parent).invert()).multiply(frame);
      if(ext){
        // Roll the forearm toward the clear, audience-facing plane as the arm
        // extends. Hand and forearm move together, independently of shaft angle.
        const fore=point(right.hand,wrist).sub(point(right.lower,elbow)).normalize();
        rotation(right.lower,frame);startHand.copy(frame).multiply(roundHand);
        normal.copy(Z).applyQuaternion(startHand).projectOnPlane(fore).normalize();
        tangent.set(MathUtils.lerp(0.35,0.8,t),0.32,1).projectOnPlane(fore)
          .addScaledVector(tmp.crossVectors(fore,Y),2*(1-S(age,16,38))).normalize();
        const twist=Math.atan2(tmp.crossVectors(normal,tangent).dot(fore),normal.dot(tangent));
        delta.setFromAxisAngle(fore,twist*ext);frame.premultiply(delta);
        right.lower.quaternion.copy(rotation(right.upper,parent).invert()).multiply(frame);
        right.hand.quaternion.slerp(roundHand,ext);
      }
    }else{
      goal.sub(tmp.copy(rollGrip).applyQuaternion(frame));reach(right,goal,pole,weight);
      right.hand.quaternion.copy(rotation(right.lower,parent).invert()).multiply(frame);
    }
    for(let d=0;d<5;d++){
      const k=2+3*d,open=weight*pad(k);for(let n=0;n<3;n++)digits[3*d+n].quaternion.slerp(identity,open);
      digits[3*d].quaternion.premultiply(q.setFromAxisAngle(Z,weight*pad(k+1))).premultiply(q.setFromAxisAngle(X,weight*(pad(k+2)+(final&&d===0?.40*Math.min(1,Math.abs(phase)*9):0))));
    }
    
    if(!intro){
      // Counterbalance with a low, open free arm. Don't inherit a speech
      // take's overhead wave into the spinning blade or shrug through it.
      const settle=final?S(age,63,80):0;
      point(left.upper,park).add(tmp.set(final?freeX[cue.index]:-.08,final?freeY[cue.index]:-.43,-.17));
      if(settle)park.lerp(point(hip,tmp).add(dest.set(.012,.145,-.12)),settle);
      reach(left,park,leftPole,weight);left.hand.quaternion.slerp(identity,.84*weight);
      if(settle)left.hand.quaternion.slerp(rotation(left.lower,parent).invert().multiply(hipFrame),settle);
    }
    if(final){
      const attitude=S(age,58,77);
      if(attitude){
        head.rotateX(nod[cue.index]*attitude);head.rotateZ(cock[cue.index]*attitude);
      }
    }

    // Child Of + inverse: the prop stays in its original scene parent, with
    // scale and mesh origins intact. Copy the pivot's complete orientation;
    // translating by the inverse grip station leaves its shaft seated.
    prop.quaternion.copy(rotation(model,parent).invert()).multiply(rotation(pivot,q));
    axis.copy(Y).applyQuaternion(prop.quaternion);
    const slide=offset.dot(baseAxis);
    const station=MathUtils.lerp(-slide/prop.scale.y,MathUtils.lerp(mid,catchStation,lock),weight);
    point(pivot,socket).addScaledVector(offset.addScaledVector(baseAxis,-slide),1-weight);
    prop.position.copy(model.worldToLocal(root.localToWorld(socket))).addScaledVector(axis,-station*prop.scale.y);
  };
}
