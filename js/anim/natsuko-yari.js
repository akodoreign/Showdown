// Presentation only: pose in model space, before the facing reflection. The
// stock player still owns the torso, feet, reactions and the projectile clock.
import {Vector3, Quaternion, Matrix4, MathUtils} from 'three';
import {mannequinStrike} from './hiruma-strike.js';
import {freeMotion} from './stowed-arm.js';
import {day57Throw} from './hiruma-day57.js';
import {strikeBeats,shaftAngles} from './universal-strikes.js';
import {polearmReference} from './polearm-reference.js';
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
    // The guide cradles the shaft, so its fingers approach from the opposite
    // end of their local channel. Its palm normal, not the wrist pivot, defines up.
    let cupFrame, cupGrip;
    if(i){
      const along=V().set(-.87209,-.46193,.16148).negate().normalize(), up=orthogonal(close.clone(),along);
      cupFrame=Q().setFromRotationMatrix(basis.makeBasis(along,up,tmp.crossVectors(along,up))).invert();
      cupGrip=V().set(.019,-.110023,.037861);
    }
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
    return {i,upper,lower,hand,grip,cupGrip,cupFrame,x,y,close,invGrip,links,knuckle,L:lower.position.length(),l:hand.position.length()};
  });
  // Set one absolute bone direction; the sampled pose supplies its initial roll.
  function aim(bone,local,desired) {
    relative(bone.parent,parent);
    from.copy(local).applyQuaternion(bone.quaternion).normalize();
    to.copy(desired).applyQuaternion(parent.invert()).normalize();
    bone.quaternion.premultiply(twist.setFromUnitVectors(from,to));
  }
  function place(h,weight,curl,guard,cupped=false,wrap=true,stabRoll=null) {
    const grip=cupped?h.cupGrip:h.grip;
    if(weight>0) {
      let sampledBend=0;
      point(h.upper,a);
      if(cupped){
        orthogonal(to.copy(Y),axis);
        handFrame.setFromRotationMatrix(basis.makeBasis(axis,to,normal.crossVectors(axis,to))).multiply(h.cupFrame);
        handFrame.premultiply(twist.setFromAxisAngle(axis,MathUtils.lerp(0.16,0.3,guard)));
      }else{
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
        let roll=freeRoll+guard*Math.atan2(Math.sin(shift),Math.cos(shift));
        if(stabRoll!==null)roll+=(1-guard)*Math.atan2(Math.sin(stabRoll-roll),Math.cos(stabRoll-roll));
        handFrame.premultiply(twist.setFromAxisAngle(axis,roll));
        // Turn the rear palm toward the butt as the shaft levels, not at idle.
        if(stabRoll!==null){
          const fromCarry=(f.move.name==='light'||f.move.name==='medium') && f.mf<=f.move.startup;
          handFrame.premultiply(twist.setFromAxisAngle(orthogonal(tmp.copy(h.y).applyQuaternion(handFrame),axis),Math.PI*(fromCarry?1:1-guard)));
        }
      }
      if(!h.i && neutral>0){
        // Build the relaxed arm from the shoulder down. The fist stays beside
        // the hip even as the shaft rotates or slides to meet the stage.
        const lift=MathUtils.clamp(axis.y,0,1);
        carryFore.set(-.21,-.96+.18*lift,.14+.44*lift).normalize();
        carryElbow.copy(a).addScaledVector(carryUpper,h.L);
        carryWrist.copy(carryElbow).addScaledVector(carryFore,h.l);
        across.copy(axis).negate();orthogonal(long.copy(carryFore),across);
        carryQ.setFromRotationMatrix(basis.makeBasis(across,long,normal.crossVectors(across,long))).multiply(h.invGrip);
      }
      long.copy(h.y).applyQuaternion(handFrame);
      goal.copy(station).sub(tmp.copy(grip).applyQuaternion(handFrame));
      if(!h.i && neutral>0){
        goal.lerp(carryWrist,neutral);
        if(returning){
          // Last attack and relaxed carry have opposing wraps. The guide
          // bears the shaft while the right fingers release, turn and close.
          bridgeGrip.copy(carryWrist).add(tmp.copy(grip).add(carrySocketOffset).applyQuaternion(carryQ)).lerp(exitGrip,1-neutral);
          handFrame.copy(exitHand).slerp(carryQ,smooth(transfer,.10,.90));
          goal.copy(bridgeGrip).sub(tmp.copy(grip).addScaledVector(carrySocketOffset,neutral).applyQuaternion(handFrame));
          goal.addScaledVector(orthogonal(tmp.copy(h.close).applyQuaternion(handFrame),axis),-.12*Math.sin(Math.PI*transfer)**.7);
        }else handFrame.slerp(carryQ,neutral);
        long.copy(h.y).applyQuaternion(handFrame);
      }
      if(weight<1) {
        // Approach from outside the palm; align the knuckles before the
        // last few centimetres. Interpolating three joint rotations instead
        // sends the open guide hand across the shaft on recapture.
        relative(h.hand,sourceHand);
        point(h.hand,goal).add(tmp.copy(grip).applyQuaternion(sourceHand));
        goal.lerp(station,weight).addScaledVector(tmp.copy(h.close).applyQuaternion(handFrame),-.085*Math.sin(Math.PI*weight));
        handFrame.slerp(sourceHand,1-smooth(weight,0,.76));
        goal.sub(tmp.copy(grip).applyQuaternion(handFrame));
        point(h.lower,sourceElbow);
        long.copy(h.y).applyQuaternion(handFrame);
      }
      // With open fingers the palm web is closer to the tube than in the
      // fitted wrap. Keep it clear while the fingers finish closing.
      if(h.i && curl<1)goal.addScaledVector(tmp.set(-.46,.86,.025).applyQuaternion(handFrame),.008*weight*(1-curl));
      if(cupped && curl<1){
        // Clear both the palm web and the opposing thumb as the grasp opens.
        goal.addScaledVector(tmp.copy(h.close).applyQuaternion(handFrame),-.012*weight*(1-curl));
        goal.addScaledVector(tmp.set(-.43,.89,.15).applyQuaternion(handFrame),.004*Math.sin(Math.PI*Math.sqrt(1-curl)));
      }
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
      orthogonal(pole,dir).applyAxisAngle(dir,(cupped?MathUtils.lerp(-0.5,-0.407,guard):(h.i?.25*guard:MathUtils.lerp(-.28*guard,.4,plant)))*weight);
      if(!h.i && returning)pole.copy(orthogonal(tmp.subVectors(exitElbow,a),dir));
      if(!h.i && neutral>0)pole.lerp(orthogonal(tmp.subVectors(carryElbow,a),dir),neutral).normalize();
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
      if(cupped)angle+=MathUtils.lerp(0.11,0.318,guard);
      else if(guard){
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
    if(wrap)for(const [b,q] of h.links) b.quaternion.slerp(q,curl);
  }
  const waist=byName('Spine');
  const guide=hands[1], chain=[guide.upper,guide.lower,guide.hand];
  const sampled=chain.map(Q), released=chain.map(Q);
  function placeGuide(support,thrust,handover,guideStation){
    const weight=smooth(support,0,.70), curl=smooth(support,.70,1), blend=curl===0?0:MathUtils.clamp(handover,0,1);
    // Once the grip opens, use the approved free-hand pose without correction.
    // Only the brief handover needs both endpoint solves; do not double-curl the digits.
    if(blend<1){
      if(blend>0)for(let i=0;i<chain.length;i++)sampled[i].copy(chain[i].quaternion);
      station.copy(spear.position).addScaledVector(axis,.301-.018*thrust);
      place(guide,weight,curl,1-thrust,false,blend===0);
      if(blend===0)return;
      for(let i=0;i<chain.length;i++){released[i].copy(chain[i].quaternion);chain[i].quaternion.copy(sampled[i]);}
    }
    // Keep the guide ahead of the drive hand, within its unextended reach.
    station.copy(spear.position).addScaledVector(axis,guideStation??MathUtils.lerp(.103,.119,thrust));
    place(guide,weight,curl,1-thrust,true);
    if(blend<1){
      for(let i=0;i<chain.length;i++)chain[i].quaternion.slerp(released[i],1-blend);
      // The transitioning palm must go around the tube, not through its center.
      point(guide.upper,a);point(guide.hand,w);relative(guide.upper.parent,parent).invert();
      const relief=.04*Math.sin(Math.PI*blend);
      tmp.copy(w).lerp(point(guide.knuckle,e),.76).sub(spear.position);
      orthogonal(tmp,axis);
      dir.subVectors(w,a);e.copy(dir).addScaledVector(tmp,relief).applyQuaternion(parent).normalize();
      guide.upper.quaternion.premultiply(twist.setFromUnitVectors(dir.applyQuaternion(parent).normalize(),e));
    }
  }
  function sampledPalm(h,out){return point(h.hand,out).lerp(point(h.knuckle,tmp),.76);}
  const strikeBody=mannequinStrike(model);
  const reference=polearmReference(), cueAxis=V(), cueRear=V();
  const carryUpper=V().set(-.32,-.94,-.22).normalize(),carryFore=V(),carryElbow=V(),carryWrist=V(),carryQ=Q();
  const carrySocketOffset=V().set(.00068,.00126,.00051);
  const exitAxis=V(),exitGrip=V(),exitElbow=V(),exitHand=Q(),bridgeGrip=V();
  let transfer=0;
  let plant=0,neutral=0,hasExit=false,returning=false;
  let applied=false, away=false, returnTick=-Infinity,wasBound=false,unbinding=false;
  return day57Throw(model,spear,f,() => {
    if(applied) for(const [b,q] of saved) b.quaternion.copy(q);
    strikeBody.restore();
    applied=false; play();
    spear.visible=!f.disarmed && !f.game.projectiles?.some(p=>p.owner===f && p.returnWeapon && !p.dead);
    if(!spear.visible){away=true;hasExit=false;return;}
    const tick=f.game.pf??0;
    if(away){returnTick=tick;away=false;}
    if(tick<returnTick || f.state==='intro')returnTick=-Infinity;
    model.updateWorldMatrix(true,false);inverse.copy(model.matrixWorld).invert();
    const move=f.state==='attack'?f.move:null, throwing=move?.name==='spearthrow';
    const sampled=reference(f.state,move,f.mf,tick,f.x,f.z??0);
    // A clinch frees the guide hand. Keep the existing fitted primary carry,
    // not the fallback two-palm axis (which would point through the opponent).
    const catchingBody=move?.normal && move.name==='throw';
    const bound=f.state==='graspHold' || f.state==='grasped',clinch=catchingBody || bound;
    if(wasBound && f.state==='idle')unbinding=true;
    if(f.state!=='idle' || f.sf>=8)unbinding=false;
    wasBound=bound;
    const directional=strikeBeats(move,f.mf);
    // Rising starts on the two-hand low guard; the sweep starts on idle carry.
    const fromLow=directional?.rising && f.mf<=move.startup;
    const pose=directional?[fromLow?0:1-directional.weight,fromLow?1:directional.weight,0,0,0,0]:clinch?[1,0,0,0,0,0]:sampled;
    if(!(f.grounded && (pose || guards.has(f.state) || strikes.has(move?.name) || throwing))) {
      hasExit=false;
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
    // The rear hand stays below the shoulder and advances on the existing
    // throw clock. The guide releases independently, before the projectile.
    const aiming=throwing && frameNo<move.startup;
    const release=aiming?smooth(frameNo,0,move.startup*.62):0;
    const thrust=aiming ? smooth(frameNo,0,move.startup) : move && !throwing ?
      smooth(frameNo,event*.28,event)*(1-smooth(frameNo,event+move.active-1,move.total-1)):0;
    const wind=move && !throwing ? smooth(frameNo,0,event*.30)*(1-smooth(frameNo,event*.30,event)):0;
    strikeBody.pose(move,frameNo);
    shoulders.copy(point(hands[0].upper,a)).lerp(point(hands[1].upper,e),.5);
    rear.copy(shoulders).add(tmp.set(-.18-.035*wind+.065*thrust,
      -.27+.015*thrust,.28-.075*wind+.075*thrust+.075*release));
    if(catching<1){
      point(hands[0].hand,tmp).add(socket.copy(hands[0].grip).applyQuaternion(relative(hands[0].hand,frame)));
      const outside=rear.x;
      rear.lerp(tmp,1-catching);rear.x=Math.min(rear.x,outside);
    }
    axis.set(.53,.39-.25*thrust,.88+.09*thrust).normalize();
    plant=neutral=0;returning=false;let guideWeight=1,spacing=0;
    const stab=move?.name==='light'||move?.name==='medium';
    const thrusting=stab||move?.name==='crLight'||move?.name==='crMedium';
    if(thrusting){
      const low=move.name.startsWith('cr'),medium=move.name.toLowerCase().includes('medium');
      // Draw the rear grip away from the guide before the two-hand contact.
      rear.add(tmp.set(low?.065:.025,low?.042:-.018,(low?-.26:-.16)+.055*thrust));
      rear.addScaledVector(axis,-(low?.76:.70)*thrust).add(tmp.set((low?.10:-.18)*thrust,(low?-.08:.03)*thrust,0));
      // Elevate each move from its own prior contact pitch, without turning
      // the shaft sideways. Crouch needs a separate lateral track to clear
      // the skinned right hip; moving the rear station carries both grips.
      const level=Math.hypot(.50,.89), priorY=low?-.20:medium?-.025:.08;
      const pitch=Math.atan2(priorY,level)+MathUtils.degToRad(20);
      axis.set(.50,level*Math.tan(pitch),.89).normalize();
      if(low)rear.add(tmp.set(-.86,0,.51).multiplyScalar(.28));
    }
    if(pose){
      const [oneHand,support,wide,back,groundedButt,rock]=pose;neutral=oneHand;plant=groundedButt;
      returning=hasExit && (f.state==='idle'||f.state==='walk') && neutral<1;
      if(f.state==='intro'||neutral===1)hasExit=false;
      transfer=returning?Math.min(1,neutral/.66):0;
      // Arc around the silhouette in model space, before facing reflection.
      // Do not lerp straight through the chest on the way behind the figure.
      const yaw=.55+2.93*back, pitch=MathUtils.lerp(-.21-.16*wide,.55,back);
      cueAxis.set(Math.sin(yaw)*Math.cos(pitch),Math.sin(pitch),Math.cos(yaw)*Math.cos(pitch));
      if(stab)cueAxis.copy(axis);
      if(directional){const [yaw,pitch]=shaftAngles(directional);
        cueAxis.lerp(tmp.set(Math.sin(yaw)*Math.cos(pitch),Math.sin(pitch),Math.cos(yaw)*Math.cos(pitch)),fromLow?directional.weight:1).normalize();}
      const pitchCarry=MathUtils.lerp(.82,-.045,rock);
      const carryAxis=tmp.set(.50,0,.89).normalize().multiplyScalar(Math.cos(pitchCarry));
      carryAxis.y=Math.sin(pitchCarry);carryAxis.lerp(Y,plant).normalize();
      if(clinch || unbinding){
        const tuck=unbinding?1-smooth(f.sf,0,8):catchingBody?smooth(frameNo,0,move.startup)*(1-smooth(frameNo,move.startup+move.active+7,move.total-1)):1;
        carryAxis.lerp(goal.set(-.54,.88,.26).normalize(),tuck).normalize();
      }
      axis.copy(returning?exitAxis:cueAxis).lerp(carryAxis,neutral).normalize();
      cueRear.copy(shoulders).add(tmp.set(-0.18-.02*wide-.29*back,-.20+.16*wide+.25*back,0.1-(f.state==='win'?.31:.16)*back));
      if(stab)cueRear.copy(rear);
      if(directional){const {rising,u,v}=directional;
        cueRear.lerp(tmp.set(-.34+.27*u+.08*v,rising?-.40+.24*u:-.39,(rising?.16:-.055)+(rising?.16:.375)*u).add(shoulders),fromLow?directional.weight:1);}
      rear.copy(cueRear);guideWeight=smooth(support, .12,.94)*(1-smooth(back,0,.72));spacing=.27+.03*wide;
    }
    if(directional && guideWeight>0){
      // Both hands share one rigid shaft. Move its rear station into the
      // cupped guide wrist's reachable sphere instead of stretching that arm.
      orthogonal(to.copy(Y),axis);
      handFrame.setFromRotationMatrix(basis.makeBasis(axis,to,normal.crossVectors(axis,to))).multiply(guide.cupFrame);
      handFrame.premultiply(twist.setFromAxisAngle(axis,.3));
      point(guide.upper,a).add(tmp.copy(guide.cupGrip).applyQuaternion(handFrame)).addScaledVector(axis,-spacing);
      dir.subVectors(rear,a).clampLength(0,guide.L+guide.l-.018);
      rear.lerp(end.copy(a).add(dir),guideWeight);
      // A direct interpolation between the loaded and forward hand goals
      // would drag the long butt through the waist halfway through the turn.
      const outside=normal.set(-axis.z,0,axis.x).normalize();
      point(waist,a);const clearance=tmp.subVectors(rear,a).dot(outside);
      rear.addScaledVector(outside,Math.max(0,.245-clearance)*directional.weight);
    }
    station.copy(rear);place(hands[0],1,returning?1-.65*Math.sin(Math.PI*transfer):1,1-thrust,false,true,thrusting?(stab?-3:-2):null);
    // One authoritative mount even on release: the free hand never steers it.
    const primary=hands[0];
    if(aiming){
      // Sweep the already-posed holding arm from the shoulder. The hand and
      // shaft turn together; the approved wrist, forearm roll and wrap stay local.
      const peak=move.startup*.43, load=smooth(frameNo,0,peak)*(1-smooth(frameNo,peak,move.startup-1));
      const turn=-1.65*load;
      primary.upper.quaternion.premultiply(twist.setFromAxisAngle(tmp.copy(Y).applyQuaternion(relative(primary.upper.parent,parent).invert()),turn));
      axis.applyAxisAngle(Y,turn);
    }
    point(primary.hand,spear.position).add(socket.copy(primary.grip).addScaledVector(carrySocketOffset,neutral).applyQuaternion(relative(primary.hand,frame)));
    if(returning){
      spear.position.copy(bridgeGrip);
      guideWeight=Math.max(guideWeight,1-smooth(neutral,.64,.94));
    }
    // Across the existing finger-opening/closure cue, turn progressively rather
    // than flipping from palm-up to the sampled free wrist in a single tick.
    const handover=Math.min((tick-returnTick-4)/3,aiming?1-frameNo/(move.startup*.30):1);
    if(pose){
      // Fit the butt to the arena floor by sliding the visible shaft along its
      // axis through the closed palm, not by moving the fighter or stretching an arm.
      // Blend the *upright* grip station, not an intersection of the tilted
      // shaft with the floor: that intersection diverges as the shaft tips.
      if(plant>0){
        const palmY=model.localToWorld(goal.copy(spear.position)).y;
        const unitY=model.localToWorld(end.copy(spear.position).add(Y)).y-palmY;
        const slide=(f.y-palmY)/unitY+(.86-.04)*spear.scale.y;
        spear.position.addScaledVector(axis,plant*slide);
      }
      station.copy(spear.position).addScaledVector(axis,spacing);
      // Standing guard data folds both arms in. Give the empty arm its own
      // relaxed silhouette in both stationary and travelling carries.
      if(neutral>0){
        const h=guide, weight=smooth(neutral,0,1);
        // Only the empty carry hand needs room past the hip. Keep the original
        // guide targets during a guard, a handover, a thrust or a clinch.
        const hipRoom=!guideWeight && freeMotion(f) && !unbinding ? .12*weight : 0;
        for(const [bone,child,x,y,z] of [[h.upper,h.lower,.15+hipRoom,-.98,-.06],[h.lower,h.hand,.08+hipRoom,-.96,.26]]){
          sourceHand.copy(bone.quaternion);
          // Align the bind ray rather than inheriting guard's forearm twist.
          relative(bone.parent,parent).invert();
          to.set(x,y,z).normalize().applyQuaternion(parent);
          frame.setFromUnitVectors(from.copy(child.position).normalize(),to);
          bone.quaternion.copy(sourceHand).slerp(frame,weight);
        }
        h.hand.quaternion.slerp(frame.identity(),weight);
        for(const [digit,curl] of h.links)digit.quaternion.slerp(twist.identity().slerp(curl,.20),weight);
      }
      // Free-hand poses retain their source fingers instead of closing on air.
      if(stab)placeGuide(guideWeight*catching,thrust,1,MathUtils.lerp(.29,.72,thrust));
      else if(guideWeight>0)place(guide,guideWeight*catching,guideWeight*catching,1,true);
      if(move?.name==='crHeavy' && frameNo<move.startup){
        // Both hands rendezvous on one rigid shaft. During the left-hand lead
        // its fitted cup carries the prop; the right arm returns to its sampled
        // free pose, then takes its own grip before the contact window.
        const lead=1-smooth(frameNo,move.startup*.69,move.startup);
        const transfer=lead*smooth(frameNo,3,8)*smooth(guideWeight,.65,1);
        if(transfer>0){
          goal.copy(guide.cupGrip).applyQuaternion(relative(guide.hand,frame));
          point(guide.hand,end).add(goal).addScaledVector(axis,-spacing);
          spear.position.lerp(end,transfer);
          // Guide the released wrist along one continuous model-space path.
          // Cross-fading unrelated arm rotations can send the hand through the pole.
          for(const [b,original] of saved)if(b.name.startsWith('Right'))b.quaternion.copy(original);
          station.copy(rear).addScaledVector(tmp.set(-.09,-.16,-.08),transfer);
          place(primary,1,1-transfer,1-thrust);
        }
      }
    }else placeGuide(catching*(1-release),thrust,handover,thrusting?MathUtils.lerp(.29,.60,thrust):undefined);
    spear.position.addScaledVector(axis,.04*spear.scale.x+(thrusting?.74*thrust:0));
    spear.quaternion.setFromUnitVectors(Y,axis);
    // The scalar reference controls do not encode a move's actual exit pitch
    // or position. Withdraw from the last mounted frame, not a default guard.
    if(stab||move?.name==='heavy'){
      relative(primary.hand,exitHand);exitAxis.copy(axis);
      exitGrip.copy(spear.position).addScaledVector(axis,-.04*spear.scale.x);
      point(primary.lower,exitElbow);hasExit=true;
    }else if(!returning)hasExit=false;
  });
}
