// Presentation only: pose in model space, before the facing reflection. The
// stock player still owns the torso, feet, reactions and the projectile clock.
import {Vector3, Quaternion, Matrix4, MathUtils} from 'three';
const V = () => new Vector3(), Q = () => new Quaternion(), Y = new Vector3(0,1,0);
const smooth = MathUtils.smoothstep;
const strikes = new Set(['light','medium','heavy','crLight','crMedium','crHeavy']);
const guards = new Set(['intro','idle','walk','crouch','blockstun']);
// Native metacarpal opposition/splay, in wrist-local rotation vectors
// (radians). Distinct hands: the fitted mesh and digit rays are asymmetric.
const knuckles = [
  {Thumb:[.245,-.061,-.149],Index:[-.023,-.326,.129],Middle:[.460,.208,-.121],Ring:[.379,-.172,-.038],Pinky:[.031,-.120,-.069]},
  {Thumb:[0,0,0],Index:[-.022,-.010,-.135],Middle:[.030,-.118,.158],Ring:[.174,.065,.026],Pinky:[.004,.005,.001]},
];

export function natsukoYariPose(model, spear, f, play) {
  const byName = name => model.getObjectByName(name);
  const saved = [];
  const watch = bone => { saved.push([bone,Q()]); return bone; };
  const inverse = new Matrix4(), basis = new Matrix4();
  const a=V(), e=V(), w=V(), goal=V(), end=V(), dir=V(), pole=V(), elbow=V();
  const long=V(), across=V(), normal=V(), tmp=V(), from=V(), to=V();
  const axis=V(), rear=V(), station=V(), shoulders=V(), socket=V(), sourceElbow=V();
  const frame=Q(), parent=Q(), twist=Q(), handFrame=Q(), sourceHand=Q();
  const relative = (bone,out) => {
    out.identity();
    for(let n=bone;n && n!==model;n=n.parent) out.premultiply(n.quaternion);
    return out;
  };
  const point = (bone,out) => {
    bone.updateWorldMatrix(true,false);
    return out.setFromMatrixPosition(bone.matrixWorld).applyMatrix4(inverse);
  };
  const orthogonal = (v,n) => v.addScaledVector(n,-v.dot(n)).normalize();
  const hands = ['Right','Left'].map((side,i) => {
    const bone=n=>byName(side+n), upper=watch(bone('Arm')), lower=watch(bone('ForeArm')), hand=watch(bone('Hand'));
    const root=d=>bone('Hand'+d+'1').position;
    const y=root('Middle').clone().normalize();
    const x=orthogonal(root('Index').clone().sub(root('Pinky')),y);
    const z=x.clone().cross(y), close=z.clone().multiplyScalar(Math.sign(z.z));
    // Wrist-local barrel through the curled fingers, fitted to this native
    // hand's posed surface (not a line through its middle metacarpal).
    const grip=i?V().set(.019,-.11508,.03604):V().set(-.024,-.11681,.03238);
    const barrel=(i?V().set(-.8514,-.5044,.1440):V().set(.8234,-.5281,.2075)).normalize();
    const tangent=orthogonal(y.clone(),barrel);
    const invGrip=Q().setFromRotationMatrix(basis.makeBasis(barrel,tangent,tmp.crossVectors(barrel,tangent))).invert();
    const links=[];
    for(const digit of ['Index','Middle','Ring','Pinky','Thumb']) {
      const thumb=digit==='Thumb';
      const closing=thumb?close.clone().multiplyScalar(.6).addScaledVector(x,-.8).normalize():close;
      for(let j=1;j<=3;j++) {
        const joint=watch(bone('Hand'+digit+j));
        const hinge=bone('Hand'+digit+(j+1)).position.clone().cross(closing).normalize();
        const q=Q().setFromAxisAngle(hinge,(thumb?[.48,.63,.42]:[.85,1.03,.79])[j-1]);
        if(j===1){
          const v=V().fromArray(knuckles[i][digit]), angle=v.length();
          if(angle)q.premultiply(Q().setFromAxisAngle(v.normalize(),angle));
        }
        links.push([joint,q]);
      }
    }
    const knuckle=bone('HandMiddle1');
    return {i,upper,lower,hand,grip,x,y,close,invGrip,links,knuckle,L:lower.position.length(),l:hand.position.length()};
  });
  // Set one absolute bone direction; the sampled pose supplies its initial roll.
  function aim(bone,local,desired) {
    relative(bone.parent,parent);
    from.copy(local).applyQuaternion(bone.quaternion).normalize();
    to.copy(desired).applyQuaternion(parent.invert()).normalize();
    bone.quaternion.premultiply(twist.setFromUnitVectors(from,to));
  }
  function place(h,weight,curl,guard) {
    if(weight>0) {
      let sampledBend=0;
      point(h.upper,a);
      across.copy(axis);
      // Opposed grips: the rear knuckles approach across the belt and the
      // supporting hand comes up from its own elbow, not from inside the pole.
      long.set(h.i?-.74:.83,h.i?.69:.30,h.i?.50:.08);
      orthogonal(long,across);
      normal.crossVectors(across,long);
      handFrame.setFromRotationMatrix(basis.makeBasis(across,long,normal)).multiply(h.invGrip);
      // Swivel about the shaft, not through it. Pick the closest roll that
      // puts a straight wrist's predicted elbow on the upper-arm sphere.
      from.copy(h.grip).addScaledVector(h.y,h.l).applyQuaternion(handFrame);
      to.subVectors(station,a);
      const required=(from.lengthSq()+to.lengthSq()-h.L*h.L)/2-from.dot(axis)*to.dot(axis);
      from.addScaledVector(axis,-from.dot(axis));to.addScaledVector(axis,-to.dot(axis));
      const phi=Math.atan2(tmp.crossVectors(from,to).dot(axis),from.dot(to));
      const arc=Math.acos(MathUtils.clamp(required/Math.max(1e-8,from.length()*to.length()),-1,1));
      // In guard, favour the photographed palm approach over a perfectly
      // straight wrist: the latter drives excessive forearm rotation.
      const freeRoll=phi-(phi<0?-arc:arc), shift=(h.i?.95:-1.08)-freeRoll;
      const roll=freeRoll+guard*Math.atan2(Math.sin(shift),Math.cos(shift));
      handFrame.premultiply(twist.setFromAxisAngle(axis,roll));
      long.copy(h.y).applyQuaternion(handFrame);
      goal.copy(station).sub(tmp.copy(h.grip).applyQuaternion(handFrame));
      if(weight<1) {
        // Approach from outside the palm; align the knuckles before the
        // last few centimetres. Interpolating three joint rotations instead
        // sends the open guide hand across the shaft on recapture.
        relative(h.hand,sourceHand);
        point(h.hand,goal).add(tmp.copy(h.grip).applyQuaternion(sourceHand));
        goal.lerp(station,weight).addScaledVector(tmp.copy(h.close).applyQuaternion(handFrame),-.085*Math.sin(Math.PI*weight));
        handFrame.slerp(sourceHand,1-smooth(weight,0,.76));
        goal.sub(tmp.copy(h.grip).applyQuaternion(handFrame));
        point(h.lower,sourceElbow);
        long.copy(h.y).applyQuaternion(handFrame);
      }
      // With open fingers the palm web is closer to the tube than in the
      // fitted wrap. Keep it clear while the fingers finish closing.
      if(h.i && curl<1)goal.addScaledVector(tmp.set(-.46,.86,.025).applyQuaternion(handFrame),.008*weight*(1-curl));
      if(weight<1) sampledBend=point(h.hand,tmp).sub(sourceElbow).angleTo(from.copy(h.y).applyQuaternion(sourceHand));
      dir.subVectors(goal,a);
      if(h.i && weight===1) {
        // At the furthest turn of the torso the guide can run out of arm.
        // Slide along the handle, rather than clipping the wrist goal off
        // the shaft or stretching the chain.
        const reach=h.L+h.l-.001, over=dir.lengthSq()-reach*reach, forward=dir.dot(axis);
        if(over>0 && forward>0) {
          goal.addScaledVector(axis,Math.max(-.08,Math.sqrt(Math.max(0,forward*forward-over))-forward));
          dir.subVectors(goal,a);
        }
      }
      const d=MathUtils.clamp(dir.length(),Math.abs(h.L-h.l)+.001,h.L+h.l-.001);
      dir.normalize(); end.copy(a).addScaledVector(dir,d);
      pole.copy(end).addScaledVector(long,-h.l);
      if(weight<1)pole.lerp(sourceElbow,1-weight);
      pole.sub(a);
      orthogonal(pole,dir).applyAxisAngle(dir,(h.i?.25:-.28)*guard*weight);
      const along=(h.L*h.L-h.l*h.l+d*d)/(2*d);
      elbow.copy(a).addScaledVector(dir,along).addScaledVector(pole,Math.sqrt(Math.max(0,h.L*h.L-along*along)));
      aim(h.upper,h.lower.position,e.subVectors(elbow,a));
      aim(h.lower,h.hand.position,w.subVectors(end,elbow));
      // Carry axial orientation on the forearm. The wrist only bends from
      // the forearm's bind ray to the final hand frame.
      relative(h.lower,frame);
      dir.subVectors(end,elbow).normalize();
      orthogonal(from.copy(h.x).applyQuaternion(frame),dir);
      orthogonal(to.copy(h.x).applyQuaternion(handFrame),dir);
      let angle=Math.atan2(tmp.crossVectors(from,to).dot(dir),from.dot(to));
      if(guard){
        // Allow a small residual wrist roll instead of twisting the entire
        // forearm to force an exactly square palm.
        orthogonal(from.subVectors(a,elbow),dir);
        angle+=guard*MathUtils.clamp(Math.atan2(tmp.crossVectors(to,from).dot(dir),to.dot(from)),-.285,.285);
      }
      h.lower.quaternion.multiply(twist.setFromAxisAngle(tmp.copy(h.hand.position).normalize(),angle*weight));
      if(weight<1) {
        // The interpolation must not bend the wrist farther than either
        // endpoint just to meet an intermediate arm target.
        from.copy(h.y).applyQuaternion(handFrame);
        const bend=from.angleTo(dir), excess=Math.max(0,bend-Math.max(sampledBend,weight*bend));
        if(excess>1e-5)handFrame.premultiply(twist.setFromAxisAngle(tmp.crossVectors(from,dir).normalize(),excess));
      }
      h.hand.quaternion.copy(relative(h.lower,parent).invert()).multiply(handFrame);
    }
    for(const [b,q] of h.links) b.quaternion.slerp(q,curl);
  }
  function sampledPalm(h,out){return point(h.hand,out).lerp(point(h.knuckle,tmp),.76);}
  let applied=false, away=false, returnTick=-Infinity;
  return () => {
    if(applied) for(const [b,q] of saved) b.quaternion.copy(q);
    applied=false; play();
    spear.visible=!f.disarmed && !f.game.projectiles?.some(p=>p.owner===f && p.returnWeapon && !p.dead);
    if(!spear.visible){away=true;return;}
    const tick=f.game.pf??0;
    if(away){returnTick=tick;away=false;}
    if(tick<returnTick || f.state==='intro')returnTick=-Infinity;
    model.updateWorldMatrix(true,false);inverse.copy(model.matrixWorld).invert();
    const move=f.state==='attack'?f.move:null, throwing=move?.name==='spearthrow';
    if(!(f.grounded && (guards.has(f.state) || strikes.has(move?.name) || throwing))) {
      // Outside the authored states preserve the original sampled mount.
      sampledPalm(hands[0],spear.position);sampledPalm(hands[1],axis).sub(spear.position);
      if(axis.lengthSq()>1e-6)spear.quaternion.setFromUnitVectors(Y,axis.normalize());
      return;
    }
    for(const [b,q] of saved)q.copy(b.quaternion);
    applied=true;
    // A point-blank shot can spawn and hit inside a single simulation step:
    // no hidden render is observed, but its guide hand still has to return.
    if(throwing && f.mf===move.startup)returnTick=tick;
    const catching=smooth(tick-returnTick,0,7);
    const frameNo=f.mf, event=move?move.startup+1:1;
    const thrust=move && !throwing ? smooth(frameNo,event*.28,event)*(1-smooth(frameNo,event+move.active-1,move.total-1)):0;
    const wind=move && !throwing ? smooth(frameNo,0,event*.30)*(1-smooth(frameNo,event*.30,event)):0;
    const lift=throwing && frameNo<move.startup?smooth(frameNo,0,move.startup*.62):0;
    const send=throwing && frameNo<move.startup?smooth(frameNo,move.startup*.54,move.startup):0;
    shoulders.copy(point(hands[0].upper,a)).lerp(point(hands[1].upper,e),.5);
    rear.copy(shoulders).add(tmp.set(-.18-.035*wind+.065*thrust,
      -.27+.015*thrust,.28-.075*wind+.075*thrust));
    if(lift) {
      // Wind outside the shoulder, not through the shoulder pivot. Use the
      // authored torso's turn; the throwing hand leads the guide hand away.
      const arc=Math.sin(Math.PI*lift), fireArc=Math.sin(Math.PI*send);
      point(hands[0].upper,tmp).add(socket.set(-.19+.30*send-.10*fireArc,.16+.09*fireArc,-.18+.66*send));
      rear.lerp(tmp,lift).x-=.20*arc;
    }
    if(catching<1){
      point(hands[0].hand,tmp).add(socket.copy(hands[0].grip).applyQuaternion(relative(hands[0].hand,frame)));
      const outside=rear.x;
      rear.lerp(tmp,1-catching);rear.x=Math.min(rear.x,outside);
    }
    axis.set(.53-.26*lift,.39-.25*thrust-.29*lift,.88+.09*thrust).normalize();
    // Support slides back during extension, forward into its guard station.
    station.copy(rear);place(hands[0],1,1,(1-thrust)*(1-lift));
    // One authoritative mount even on release: the free hand never steers it.
    const primary=hands[0];
    point(primary.hand,spear.position).add(socket.copy(primary.grip).applyQuaternion(relative(primary.hand,frame)));
    station.copy(spear.position).addScaledVector(axis,.301-.018*thrust);
    const support=catching*(1-lift);
    place(hands[1],smooth(support,0,.70),smooth(support,.70,1),(1-thrust)*(1-lift));
    spear.position.addScaledVector(axis,.04*spear.scale.x);
    spear.quaternion.setFromUnitVectors(Y,axis);
  };
}
