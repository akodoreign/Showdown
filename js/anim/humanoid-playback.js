import { bindNativeMotion } from './native-motion.js';
import { fitGroundKO } from './ko-body-fit.js';
import { sachikoRibFit } from './sachiko-rib-fit.js';
import { sachikoStrikeSupport } from './sachiko-strike-support.js';
import { fourKicks } from './four-kicks.js';
import { evasionPose } from './evasion-pose.js';
import { EVADE } from '../evasion.js';
import { localMotions, nativeRecord, nativePose } from './local-motions.js';
import * as THREE from 'three';
import { ImpactRecovery, lowestSurface, supportSurface } from './impact-recovery.js';

let pending;
export function loadMotionLibrary() {
  if (!pending) {
    const read = async (file, method) => {
      const response = await fetch(new URL(file, import.meta.url));
      if (!response.ok) throw new Error('Could not load ' + file);
      return response[method]();
    };
    pending = Promise.all([read('humanoid-motions.json','json'), read('humanoid-motions.bin','arrayBuffer')])
      .then(([entries, buffer]) => {
        const data = new DataView(buffer);
        for (const e of entries) {
          if (e.count < 2 || e.duration <= 0 || e.offset + e.count * 59 > buffer.byteLength)
            throw new Error('Invalid motion ' + e.id);
        }
        return {entries, data};
      }).catch(error => { pending = undefined; throw error; });
  }
  return pending;
}

const vec = () => new THREE.Vector3();
const quat = () => new THREE.Quaternion();

const localY = new THREE.Vector3(0,1,0);

function basis(x, up) {
  const z = vec().crossVectors(x, up);
  if (z.lengthSq() < 1e-6) return quat();
  z.normalize();
  const y = vec().crossVectors(z, x).normalize();
  return quat().setFromRotationMatrix(new THREE.Matrix4().makeBasis(x, y, z));
}

const groundedKicks = new Map([
  [103, {side:'Left', contact:.388, reach:.34, rise:-.045}],
  [213, {side:'Right', contact:.361, reach:.37, rise:-.26}],
  [215, {side:'Right', contact:.50, reach:.34, rise:.07}],
]);

// Reconstruct the supporting leg and the kicking leg in actor space. The motion
// bank records segment directions and cannot encode either knee twist or a fixed sole.
class GroundedKick {
  constructor(player, floor) {
    this.player=player;
    this.legs={};
    for (const side of ['Left','Right']) {
      const nodes=['UpLeg','Leg','Foot','ToeBase'].map(n=>player.byName.get(side+n));
      const rest=nodes.map(n=>player.rest.get(n.name));
      this.legs[side]={nodes, rest, thigh:rest[0].distanceTo(rest[1]), shin:rest[1].distanceTo(rest[2]),
        ankleHeight:rest[2].y-floor, ballHeight:rest[3].y-floor};
    }
    this.height=player.height;
    this.mesh=player.visual.model.getObjectByName('Body_Base');
    const positions=this.mesh.geometry.attributes.position;
    const bins=new Map(),cell=.022*this.height;
    for(let i=0;i<positions.count;i++){
      const y=positions.getY(i);
      if(y>floor+.015*this.height)continue;
      const key=Math.floor(positions.getX(i)/cell)+','+Math.floor(positions.getZ(i)/cell);
      const previous=bins.get(key);
      if(previous===undefined || positions.getY(previous)>y)bins.set(key,i);
    }
    this.soleVertices=[...bins.values()];this.solePoint=vec();
    // Weight, not camera side or bind X sign, identifies each skinned sole.
    // Near-floor blended calf vertices matter as much as rigid foot vertices.
    const {skinIndex,skinWeight}=this.mesh.geometry.attributes;
    const labels=this.mesh.skeleton.bones.map(b=>b.name.startsWith('Left')?1:b.name.startsWith('Right')?-1:0);
    this.soles={Left:[],Right:[]};
    for(let i=0;i<positions.count;i++){
      if(positions.getY(i)>floor+.03*this.height)continue;
      let vote=0;
      for(let j=0;j<4;j++)vote+=labels[skinIndex.getComponent(i,j)]*skinWeight.getComponent(i,j);
      if(vote)this.soles[vote>0?'Left':'Right'].push(i);
    }
  }

  seatSoles() {
    // The bare sole also receives calf weights. Confirm contact on the skinned
    // surface after the joints are placed, especially in a deep lateral stride.
    let low=Infinity;
    for(const i of this.soleVertices){
      this.mesh.getVertexPosition(i,this.solePoint);
      low=Math.min(low,this.solePoint.applyMatrix4(this.mesh.matrixWorld).y);
    }
    const {root,f}=this.player.visual;
    if(Number.isFinite(low)){
      root.position.y+=THREE.MathUtils.clamp(f.y-low,-.008*this.height,.008*this.height);
      root.updateMatrixWorld(true);
    }
  }

  soleY(side){
    let y=Infinity;
    for(const i of this.soles[side]){
      this.mesh.getVertexPosition(i,this.solePoint);
      y=Math.min(y,this.solePoint.applyMatrix4(this.mesh.matrixWorld).y);
    }
    return y;
  }

  stance(live, f=this.player.visual.f) {
    const h=this.height;
    const location=bone=>{
      const v=bone.getWorldPosition(vec());
      return v.set((v.x-f.x)*f.facing,v.y-f.y,v.z-(f.z??0));
    };
    const hips=live ? location(this.player.hips) : vec().set(0,.47*h,0);
    const feet={};
    for (const [side,leg] of Object.entries(this.legs)) {
      const sign=side==='Left'?1:-1;
      const ankle=live ? location(leg.nodes[2]) : vec().set(sign*.105*h,leg.ankleHeight,-sign*.075*h);
      const toe=live ? location(leg.nodes[3]).sub(ankle) : vec().set(.86,0,.5);
      toe.y=0;toe.normalize();ankle.y=leg.ankleHeight;
      feet[side]={ankle,toe};
    }
    return {hips,feet};
  }

  apply(move, phase, stance, recovery) {
    const {visual,hips}=this.player, {root,model,f}=visual, h=this.height;
    if(recovery && phase>.72) {
      const mix=THREE.MathUtils.smoothstep(phase,.72,1);
      const feet={};
      for(const side of ['Left','Right']) {
        const from=stance.feet[side],to=recovery.feet[side];
        feet[side]={ankle:from.ankle.clone().lerp(to.ankle,mix),toe:from.toe.clone().lerp(to.toe,mix).normalize()};
      }
      stance={hips:stance.hips.clone().lerp(recovery.hips,mix),feet};
    }
    const support=move.side==='Left'?'Right':'Left';
    const planted=stance.feet[support],swing=stance.feet[move.side];
    const ease=(x,a,b)=>THREE.MathUtils.smoothstep(x,a,b);
    const contact=move.contact, chamber=.57*contact, retract=contact+(1-contact)*.32, land=.90;
    const loaded=ease(phase,0,chamber)*(1-ease(phase,retract,1));
    root.position.set(f.x,f.y,f.z??0);root.quaternion.identity();root.scale.set(f.facing,1,1);
    hips.quaternion.slerp(quat(),.72);
    root.updateMatrixWorld(true);

    const local=bone=>root.worldToLocal(bone.getWorldPosition(vec()));
    const setHips=position=>{
      hips.position.copy(hips.parent.worldToLocal(root.localToWorld(position.clone())));
      hips.updateWorldMatrix(true,true);
    };
    const pelvis=stance.hips.clone();
    pelvis.x=THREE.MathUtils.lerp(pelvis.x,planted.ankle.x,loaded*.78);
    pelvis.z=THREE.MathUtils.lerp(pelvis.z,planted.ankle.z,loaded*.85);
    pelvis.y-=loaded*(move.rise<-.2?.085:.020)*h;
    setHips(pelvis);
    const supportLeg=this.legs[support];
    const upper=local(supportLeg.nodes[0]);
    const base=planted.ankle;
    const horizontal=(upper.x-base.x)**2+(upper.z-base.z)**2;
    // Keep enough bend for an unambiguous knee plane without stretching the support leg.
    const maxHeight=Math.sqrt(Math.max(0,(.988*(supportLeg.thigh+supportLeg.shin))**2-horizontal));
    pelvis.y-=Math.max(0,upper.y-base.y-maxHeight);
    setHips(pelvis);
    const hip=local(this.legs[move.side].nodes[0]),forward=vec().set(.995,0,.10).normalize();
    const chambered=hip.clone().addScaledVector(forward,.105*h);
    const floorHeight=this.legs[move.side].ankleHeight;
    chambered.y=Math.max(floorHeight+.075*h,chambered.y-h*(move.rise<-.2?.30:.20));
    const extended=hip.clone().addScaledVector(forward,move.reach*h);extended.y=Math.max(floorHeight+.055*h,extended.y+move.rise*h);
    const ankle=swing.ankle.clone();
    if(phase<chamber) ankle.lerp(chambered,ease(phase,.08*contact,chamber));
    else if(phase<contact) ankle.copy(chambered).lerp(extended,ease(phase,chamber,contact));
    else if(phase<retract) ankle.copy(extended).lerp(chambered,ease(phase,contact,retract));
    else ankle.copy(chambered).lerp(swing.ankle,ease(phase,retract,land));

    const swingToe=swing.toe.clone().lerp(forward,loaded).normalize();
    this.solve(support,base,planted.toe,0);
    this.solve(move.side,ankle,swingToe,loaded*.18);
  }

  solve(side, target, toe, pitch) {
    const {visual}=this.player, {root}=visual;
    const {nodes,rest,thigh,shin}=this.legs[side];
    const [hip,knee,ankle]=nodes;
    const start=root.worldToLocal(hip.getWorldPosition(vec()));
    const span=target.clone().sub(start);
    const length=THREE.MathUtils.clamp(span.length(),Math.abs(thigh-shin)+.001,(thigh+shin)*.995);
    span.normalize();
    const pole=toe.clone();pole.y=.55;pole.addScaledVector(span,-pole.dot(span)).normalize();
    const along=(thigh*thigh+length*length-shin*shin)/(2*length);
    const mid=start.clone().addScaledVector(span,along).addScaledVector(pole,Math.sqrt(Math.max(0,thigh*thigh-along*along)));
    const end=start.clone().addScaledVector(span,length);
    // Orient both segments around the same hinge. Swing-only alignment can leave
    // the kneecap or calf twisted even when the three joint positions are correct.
    const axis=span.clone().cross(pole).normalize();
    const rootInverse=root.matrixWorld.clone().invert();
    function orient(bone,rotation){
      const relative=rootInverse.clone().multiply(bone.parent.matrixWorld);
      const parentQ=quat().setFromRotationMatrix(new THREE.Matrix4().extractRotation(relative));
      bone.quaternion.copy(parentQ.invert().multiply(rotation));
      bone.updateWorldMatrix(false,true);
    }
    function legFrame(direction,hinge) {
      const y=direction.clone().negate().normalize(),x=hinge.clone().addScaledVector(y,-hinge.dot(y)).normalize();
      return quat().setFromRotationMatrix(new THREE.Matrix4().makeBasis(x,y,x.clone().cross(y)));
    }
    const refAxis=vec().set(-1,0,0);
    orient(hip,legFrame(mid.clone().sub(start),axis).multiply(legFrame(rest[1].clone().sub(rest[0]),refAxis).invert()));
    orient(knee,legFrame(end.clone().sub(mid),axis).multiply(legFrame(rest[2].clone().sub(rest[1]),refAxis).invert()));
    const bindToe=rest[3].clone().sub(rest[2]);
    const yaw=Math.atan2(toe.x,toe.z)-Math.atan2(bindToe.x,bindToe.z);
    const foot=quat().setFromAxisAngle(localY,yaw).multiply(quat().setFromAxisAngle(vec().set(1,0,0),-pitch));
    orient(ankle,foot);
  }
}

class WalkingFeet {
  constructor(player, f=player.visual.f) {
    this.player=player;
    this.stance=player.kickSolver.stance(true,f);
    this.facing=f.facing;
    this.last=vec().set(f.x,0,f.z??0);
    this.feet={};
    for(const side of ['Left','Right']){
      const a=this.stance.feet[side].ankle;
      this.feet[side]=vec().set(f.x+f.facing*a.x,a.y,(f.z??0)+a.z);
    }
    this.step=null;
    this.lastFrame=-1;
    this.hipHeight=this.stance.hips.y;
    this.previousPelvis=player.hips.getWorldPosition(vec());
    this.settling=0;
    this.lower=[player.visual.root,player.hips,...Object.values(player.kickSolver.legs).flatMap(l=>l.nodes)]
      .map(b=>[b,vec(),quat(),vec()]);
  }

  capturePlants(){
    const {visual,kickSolver}=this.player, inv=visual.root.matrixWorld.clone().invert();
    this.plants={};
    for(const side of ['Left','Right']){
      const [hip,knee,ankle]=kickSolver.legs[side].nodes;
      const point=knee.getWorldPosition(vec());
      const rotation=b=>quat().setFromRotationMatrix(new THREE.Matrix4().extractRotation(inv.clone().multiply(b.matrixWorld)));
      const ray=point.clone().sub(hip.getWorldPosition(vec())).normalize();ray.x*=this.facing;
      point.y+=visual.f.y-kickSolver.soleY(side);
      this.plants[side]={point,ray,thigh:rotation(hip),shin:rotation(knee),foot:rotation(ankle)};
    }
  }

  land(side,goal){
    const from=this.feet[side].clone(),target=from.clone();target.y=goal.y;
    this.step={side,from,target,stride:this.player.height*.105,traveled:0,landing:true};
    this.depth=0;
  }

  advance() {
    const player=this.player, {visual,height}=player, {f,root}=visual, h=height;
    const center=vec().set(f.x,0,f.z??0),motion=center.clone().sub(this.last),distance=motion.length();
    const back=f.state==='walk' && f.intent?.x<0;
    // A repeated Match.render must not transfer weight after touchdown, or
    // integrate the pelvis again during hitstop. Replay only our lower layer.
    if(back && this.cachedBack && this.lastFrame===f.sf && distance===0){
      for(const [b,p,q,s] of this.lower){b.position.copy(p);b.quaternion.copy(q);b.scale.copy(s);}
      root.updateMatrixWorld(true);return true;
    }
    this.cachedBack=false;
    const direction=distance>1e-6 ? motion.divideScalar(distance) : vec();
    const speed=distance>1e-6 && f.state==='walk';
    const leavingWalk=this.lastState==='walk' && f.state!=='walk';
    const tick=f.sf!==this.lastFrame && !leavingWalk;
    this.lastState=f.state;
    this.last.copy(center);this.lastFrame=f.sf;
    this.settling=f.state==='walk'?0:Math.min(1,this.settling+(tick?.12:0));
    const neutral=player.kickSolver.stance(true);
    const worldGoal=side=>{
      const a=(f.state==='walk'?this.stance:neutral).feet[side].ankle;
      return vec().set(center.x+f.facing*a.x,a.y,center.z+a.z);
    };
    // Lead on the arena-depth side, even when retreating diagonally. The
    // actor's facing reflects X only; near and far never change sides.
    const depth=f.state==='walk' ? Math.sign(f.intent?.depth ?? f.vz ?? 0) : 0;
    const retreat=f.state==='walk' && !depth && f.intent?.x<0;
    if(retreat && !this.retreat){
      // Use the last displayed stance, not anatomical name or zero velocity.
      this.rear=(this.feet.Left.x-this.feet.Right.x)*f.facing<0?'Left':'Right';
      const front=this.rear==='Left'?'Right':'Left';
      this.step=null;this.next=this.rear;
      // Arrest an airborne front from the preceding stride before lifting rear.
      if(this.feet[front].y-worldGoal(front).y>.0001*h)this.land(front,worldGoal(front));
    } else if(!retreat && this.retreat && this.step?.landing){
      this.next=this.step.side;this.step=null;
    }
    this.retreat=retreat;
    if(retreat && tick && !speed && this.step?.traveled>0 && !this.step.landing){
      // At the rail, plant at the actual location rather than chasing a
      // predicted landing beyond the stage or marching in place.
      this.land(this.step.side,worldGoal(this.step.side));
    }
    if(!this.step){
      const errors=['Left','Right'].map(side=>this.feet[side].distanceTo(worldGoal(side)));
      if(this.settling===1 && Math.max(...errors)<.010*h)return false;
      if(depth && depth!==this.depth){
        this.depthLead=(this.feet.Left.z-this.feet.Right.z)*depth>=0?'Left':'Right';
        this.next=this.depthLead;
      }
      this.depth=depth;
      const lead=this.next??(speed ?
        (this.feet.Left.clone().sub(this.feet.Right).dot(direction)>0?'Left':'Right') :
        (errors[0]>=errors[1]?'Left':'Right'));
      const side=!retreat && !depth && !speed && errors[lead==='Left'?0:1]<.014*h?(lead==='Left'?'Right':'Left'):lead;
      const stride=h*(depth || retreat ? .105 : THREE.MathUtils.lerp(.17,.22,Math.abs(direction.x)));
      this.step={side,from:this.feet[side].clone(),target:worldGoal(side),stride,traveled:0};
    }
    const step=this.step, leg=step.side, support=leg==='Left'?'Right':'Left';
    // Switch gait at touchdown, not halfway through an airborne leg's arc.
    const shuffle=!!this.depth && f.state==='walk';
    // At a depth rail, finish an airborne step, but do not begin cycling in
    // place. Re-rendering the same tick must never advance the shuffle.
    const finish=!retreat && (!depth || step.traveled>0);
    const amount=step.landing ? (tick ? step.stride*.34 : 0) : speed ? distance : (tick && finish ? step.stride*.105 : 0);
    step.traveled=Math.min(step.stride,step.traveled+amount);
    const u=step.traveled/step.stride;
    const phase=THREE.MathUtils.smoothstep(u,0,1);
    const goal=worldGoal(leg);
    if(speed && !step.landing){
      // Lead lands one beat ahead of the moving body; recovery gathers to
      // stance width under it. The support stays in arena space on both beats.
      const beats=retreat ? (leg===this.rear ? 2 : 1) : shuffle ? (leg===this.depthLead ? 2 : 1) : 1.4;
      goal.addScaledVector(direction,step.stride*(beats-u));
    }
    // A lateral shuffle keeps the feet on their own sides of the hip line.
    const across=vec().set(.52*f.facing,0,-.85).normalize().multiplyScalar(leg==='Left'?1:-1);
    const separation=goal.clone().sub(this.feet[support]).dot(across);
    if(retreat){
      // Gather without passing the other foot, even on a forward reversal.
      const supportX=this.feet[support].x*f.facing, x=goal.x*f.facing;
      goal.x=f.facing*(leg===this.rear ? Math.min(x,step.from.x*f.facing-.08*h,supportX-.10*h) :
        Math.max(Math.min(x,step.from.x*f.facing-.065*h),supportX+.065*h));
      goal.z=step.from.z;
    } else if(shuffle){
      const outward=leg===this.depthLead?this.depth:-this.depth;
      const width=(goal.z-this.feet[support].z)*outward;
      if(width<.065*h)goal.z+=outward*(.065*h-width);
    } else if(separation<.075*h)goal.addScaledVector(across,.075*h-separation);
    const gap=goal.clone().sub(this.feet[support]);gap.y=0;
    const maxGap=(shuffle ? .51 : .39)*h;
    if(!retreat && gap.length()>maxGap){
      gap.setLength(maxGap);
      goal.x=this.feet[support].x+gap.x;goal.z=this.feet[support].z+gap.z;
    }
    if(step.landing || (retreat && !speed))goal.copy(step.target);
    const adjustment=goal.sub(step.target);
    const limit=tick?Math.max(.032*h,distance*1.65):0;
    // The retreat landing is planned from arena travel. On reversal a base
    // guard target can be *in front of* the swinging foot: do not interpolate
    // through it. The foot itself still eases continuously from its last plant.
    if(!retreat && adjustment.length()>limit)adjustment.setLength(limit);
    step.target.add(adjustment);
    const swing=this.feet[leg].copy(step.from).lerp(step.target,phase);
    // In-place HumanF/M@Walk01_Backward both crest at samples 12 and 38
    // of a 48-tick cycle. Fit those beats to actual travel and the displayed
    // rear/front roles; no private tracks, reversed playback or extra root travel.
    const crest=retreat && leg!==this.rear ? 14/24 : .5;
    const swingPhase=u<crest ? .5*u/crest : .5+.5*(u-crest)/(1-crest);
    const lift=step.landing ? 0 : Math.sin(Math.PI*swingPhase)**2;
    const amplitude=retreat ? h*(leg===this.rear ? .032 : .028) : this.depth ? h*(leg===this.depthLead ? .040 : .033) :
      Math.min(.041*h,.14*step.from.distanceTo(step.target));
    swing.y+=amplitude*lift;

    root.quaternion.identity();root.scale.set(f.facing,1,1);root.position.copy(center);root.updateMatrixWorld(true);
    const here=world=>vec().set((world.x-center.x)*f.facing,world.y,world.z-center.z);
    const targets={Left:here(this.feet.Left),Right:here(this.feet.Right)};
    const pelvis=this.stance.hips.clone();
    const mid=targets.Left.clone().add(targets.Right).sub(this.stance.feet.Left.ankle).sub(this.stance.feet.Right.ankle).multiplyScalar(.34);
    mid.y=0;pelvis.add(mid);
    const sway=targets[support].clone().sub(pelvis);sway.y=0;
    if(sway.length()>.043*h)sway.setLength(.043*h);
    pelvis.addScaledVector(sway,retreat?.25*lift:lift);pelvis.y=Math.min(pelvis.y,.437*h)+.005*h*lift;
    pelvis.lerp(neutral.hips,this.settling);
    pelvis.y=Math.max(pelvis.y,this.hipHeight-(tick?.013*h:0));
    const setHips=()=>{
      player.hips.position.copy(player.hips.parent.worldToLocal(root.localToWorld(pelvis.clone())));
      player.hips.updateWorldMatrix(true,true);
    };
    setHips();
    let lower=0;
    for(const side of ['Left','Right']){
      const l=player.kickSolver.legs[side],hip=root.worldToLocal(l.nodes[0].getWorldPosition(vec())),foot=targets[side];
      const dx=hip.x-foot.x,dz=hip.z-foot.z;
      const limit=Math.sqrt(Math.max(0,(.985*(l.thigh+l.shin))**2-dx*dx-dz*dz));
      lower=Math.max(lower,hip.y-foot.y-limit);
    }
    pelvis.y-=lower;
    this.hipHeight=Math.min(pelvis.y,this.hipHeight+(tick?.010*h:0));
    pelvis.y=this.hipHeight;setHips();
    // The sole is partly weighted to the shin. Locking just the ankle lets
    // that material skid as the tibia rotates underneath it. Carry the loaded
    // shin from touchdown; move the hips on the actual thigh-length sphere.
    const plant=back && this.plants?.[support];
    if(plant){
      const [hip,knee,ankle]=player.kickSolver.legs[support].nodes;
      const at=root.worldToLocal(hip.getWorldPosition(vec())),fixed=root.worldToLocal(plant.point.clone());
      const ray=fixed.clone().sub(at).normalize();
      // Changing support is not permission to teleport the pelvis across the
      // new thigh sphere. Move along it from the last displayed hip.
      const former=here(this.previousPelvis).add(at).sub(pelvis);
      const priorRay=fixed.clone().sub(former).normalize();
      const travel=ray.distanceTo(priorRay)*player.kickSolver.legs[support].thigh;
      const cap=Math.max(.008*h,1.4*distance);
      if(travel>cap)ray.copy(priorRay.lerp(ray,cap/travel).normalize());
      // The other leg must still reach its touchdown. Intersect the support
      // thigh sphere with the swing leg's reachable ball; keep flexion for
      // the per-rig sole correction instead of suspending a foot at the rail.
      const swingLeg=player.kickSolver.legs[leg],thigh=player.kickSolver.legs[support].thigh;
      const offset=root.worldToLocal(swingLeg.nodes[0].getWorldPosition(vec())).sub(at);
      const toward=fixed.clone().add(offset).sub(targets[leg]),d=toward.length();
      if(d>1e-6){
        toward.divideScalar(d);
        const reach=.965*(swingLeg.thigh+swingLeg.shin);
        const cosine=THREE.MathUtils.clamp((d*d+thigh*thigh-reach*reach)/(2*d*thigh),-1,1);
        const delta=ray.angleTo(toward)-Math.acos(cosine);
        if(delta>0)ray.applyAxisAngle(ray.clone().cross(toward).normalize(),delta);
      }
      pelvis.add(fixed.clone().addScaledVector(ray,-thigh).sub(at));
      setHips();
      const inverse=root.matrixWorld.clone().invert();
      const orient=(b,q)=>{
        const relative=inverse.clone().multiply(b.parent.matrixWorld);
        b.quaternion.copy(quat().setFromRotationMatrix(new THREE.Matrix4().extractRotation(relative)).invert().multiply(q));
        b.updateWorldMatrix(false,true);
      };
      orient(hip,quat().setFromUnitVectors(plant.ray,ray).multiply(plant.thigh));
      orient(knee,plant.shin);orient(ankle,plant.foot);
    }
    for(const side of ['Left','Right']){
      const pitch=side===leg ? .18*Math.sin(2*Math.PI*u)*lift*Math.min(1,amplitude/(.035*h)) : 0;
      if(side===support && plant)continue;
      const solver=player.kickSolver,goal=targets[side],toe=this.stance.feet[side].toe;
      solver.solve(side,goal,toe,pitch);
      if(back){
        // Match each deformed sole to its intended clearance independently.
        // A single root shift leaves the incoming support hovering at transfer.
        const desired=goal.y-solver.legs[side].ankleHeight+f.y;
        for(let i=0;i<3;i++){
          const dy=desired-solver.soleY(side);
          if(!Number.isFinite(dy) || Math.abs(dy)<.0001)break;
          goal.y+=dy;solver.solve(side,goal,toe,pitch);
        }
      }
    }
    if(!back)player.kickSolver.seatSoles();
    player.hips.getWorldPosition(this.previousPelvis);
    if(back){
      for(const [b,p,q,s] of this.lower){p.copy(b.position);q.copy(b.quaternion);s.copy(b.scale);}
      this.cachedBack=true;
    }
    if(u>=1){this.next=step.landing && retreat?this.rear:support;this.step=null;}
    return true;
  }
}

export class HumanoidPlayback {
  constructor(visual) {
    this.visual = visual;
    this.body=visual.model.getObjectByName('Body_Base');
    const skeleton = this.body.skeleton;
    this.bones = skeleton.bones;
    this.byName = new Map(this.bones.map(b => [b.name,b]));
    this.rest = new Map(this.bones.map((b,i) => [b.name,
      vec().setFromMatrixPosition(skeleton.boneInverses[i].clone().invert())]));
    this.height = visual.model.getObjectByName('Body_Base').geometry.boundingBox.getSize(vec()).y;
    this.hips = this.byName.get('Hips');
    const floor=visual.model.getObjectByName('Body_Base').geometry.boundingBox.min.y;
    this.kickSolver=new GroundedKick(this,floor);
    this.previewStance=this.kickSolver.stance(false);
    this.ground = [['LeftLeg',.04],['RightLeg',.04],['LeftHand',.028],['RightHand',.028],
      ['LeftForeArm',.035],['RightForeArm',.035],['Hips',.075],['Spine2',.085],['Head',.085]]
      .map(([n,r])=>[this.byName.get(n),r*this.height]);
    for(const {nodes,ankleHeight,ballHeight} of Object.values(this.kickSolver.legs))
      this.ground.push([nodes[2],ankleHeight],[nodes[3],ballHeight]);
    this.at = vec();
    this.snapshot = [visual.root,visual.model,...this.bones].map(node =>
      [node,node.position.clone(),node.quaternion.clone(),node.scale.clone()]);
    this.bindDirections = new Map();
    for (const side of ['Left','Right']) {
      const collar = side + 'Shoulder';
      if (this.rest.has(collar)) {
        this.bindDirections.set(collar, this.rest.get(side + 'Arm').clone().sub(this.rest.get(collar)).normalize());
      }
      for (const [from,to] of [['Arm','ForeArm'],['ForeArm','Hand'],['Hand','HandMiddle2'],
        ['UpLeg','Leg'],['Leg','Foot'],['Foot','ToeBase']]) {
        const name=side+from;
        this.bindDirections.set(name,this.rest.get(side+to).clone().sub(this.rest.get(name)).normalize());
      }
    }
  }

  select(entry, data) {
    this.entry = entry;
    this.keys = [];
    for (let i=0; i<entry.count; i++) {
      const offset=entry.offset+i*59;
      const dir=(n) => {
        const k=offset+8+n*3;
        return vec().set(data.getInt8(k),data.getInt8(k+1),data.getInt8(k+2)).normalize();
      };
      const pelvis = basis(dir(0),dir(1)), chest = basis(dir(2),dir(1));
      const face = dir(4), headSide = dir(3);
      const head = basis(headSide,vec().crossVectors(face,headSide).normalize());
      const absolute = new Map([['Hips',pelvis],['Spine',pelvis.clone().slerp(chest,.36)],
        ['Spine1',pelvis.clone().slerp(chest,.72)],['Spine2',chest],
        ['Neck',chest.clone().slerp(head,.52)],['Head',head]]);
      let direction = 5;
      for (const side of ['Left','Right']) {
        // Raise the shoulder girdle during overhead reaches and carry it forward with a long reach.
        // Solve the arm against that moving parent to preserve the tracked upper-arm direction.
        const collar = side + 'Shoulder';
        let armParent = 'Spine2';
        const restCollar = this.bindDirections.get(collar);
        if (restCollar) {
          const reach = dir(direction).applyQuaternion(chest.clone().invert());
          const lift = THREE.MathUtils.smoothstep(reach.y, -.48, .92);
          const forward = THREE.MathUtils.smoothstep(reach.z, .10, .92);
          const collarDirection = restCollar.clone();
          collarDirection.y += .42 * lift;
          collarDirection.z += .19 * forward;
          absolute.set(collar, chest.clone().multiply(quat().setFromUnitVectors(restCollar, collarDirection.normalize())));
          armParent = collar;
        }
        for (const [name,parent] of [['Arm',armParent],['ForeArm',side+'Arm'],['Hand',side+'ForeArm'],
          ['UpLeg','Hips'],['Leg',side+'UpLeg'],['Foot',side+'Leg']]) {
          const full=side+name, parentQ=absolute.get(parent);
          const rest=this.bindDirections.get(full).clone().applyQuaternion(parentQ);
          const swing=quat().setFromUnitVectors(rest,dir(direction++));
          absolute.set(full,swing.multiply(parentQ));
        }
      }
      const angles=[];
      for (const [name,q] of absolute) {
        const bone=this.byName.get(name);
        let parent=bone.parent;
        while (parent && !absolute.has(parent.name)) parent=parent.parent;
        angles.push(parent ? absolute.get(parent.name).clone().invert().multiply(q).normalize() : q);
      }
      if (!i) this.driven=[...absolute.keys()].map(name=>this.byName.get(name));
      this.keys.push({t:data.getUint32(offset,true)/1000, x:data.getInt16(offset+4,true)/4096,
        y:data.getInt16(offset+6,true)/4096,angles});
    }
    this.cursor=0;
    this.sample(0);
  }

  sample(time, travel = true, stabilize = true) {
    const keys=this.keys;
    while (this.cursor && keys[this.cursor].t>time) this.cursor--;
    while (this.cursor+1<keys.length && keys[this.cursor+1].t<=time) this.cursor++;
    const a=keys[this.cursor],b=keys[Math.min(this.cursor+1,keys.length-1)];
    const u=a===b ? 0 : THREE.MathUtils.clamp((time-a.t)/(b.t-a.t),0,1);
    const {root,model,f}=this.visual;
    root.quaternion.identity();
    root.scale.set(f.facing,1,1);
    const offset=travel ? THREE.MathUtils.lerp(a.x,b.x,u)*this.height : 0;
    root.position.set(f.x+f.facing*offset,f.y,f.z ?? 0);
    model.position.set(0,0,0);
    model.quaternion.setFromAxisAngle(localY,.72);
    this.hips.position.copy(this.rest.get('Hips'));
    for (let i=0;i<this.driven.length;i++) this.driven[i].quaternion.slerpQuaternions(a.angles[i],b.angles[i],u);
    root.updateMatrixWorld(true);
    let low=Infinity;
    if(travel && stabilize && !groundedKicks.has(this.entry.id)){
      // Preview the same deforming surface that lands in combat, including
      // elbows, knuckles and the back. Keep authored jumps above its floor.
      if(!this.supportIndices){
        const count=this.body.geometry.attributes.position.count;
        const indices=new Set(supportSurface(this.body).indices);
        // Blended vertices between joints can extend past either joint's hull.
        const stride=Math.max(1,Math.floor(count/5000));
        for(let i=0;i<count;i+=stride)indices.add(i);
        this.supportIndices=[...indices];
      }
      low=lowestSurface(this.body,this.supportIndices,this.at);
    } else {
      for (const [bone,radius] of this.ground)
        low=Math.min(low,this.at.setFromMatrixPosition(bone.matrixWorld).y-radius);
    }
    root.position.y+=f.y-low+(travel ? THREE.MathUtils.lerp(a.y,b.y,u)*this.height : 0);
    root.updateMatrixWorld(true);
    const kick=groundedKicks.get(this.entry.id);
    if(stabilize && kick) this.kickSolver.apply(kick,THREE.MathUtils.clamp(time/this.entry.duration,0,1),this.previewStance);
  }

  restore() {
    for (const [node,p,q,s] of this.snapshot) {
      node.position.copy(p); node.quaternion.copy(q); node.scale.copy(s);
    }
    this.visual.root.updateMatrixWorld(true);
  }
}

// The simulation owns position and hit frames. Retimed visual clips supply the poses between them.
const airKick = [422,.541];

export function combatPlayback(visual, bank, updateBase) {
  const player = new HumanoidPlayback(visual);
  const entries = new Map(bank.entries.map(e=>[e.id,e]));
  const nodes = [visual.root,visual.model,...player.bones];
  const saved = nodes.map(node=>[node.position.clone(),node.quaternion.clone(),node.scale.clone()]);
  const upperBody=nodes.map((node,i)=>({node,i})).filter(({node})=>
    node===visual.model||node===player.hips||/Spine|Neck|Head|Shoulder|Arm|Hand/.test(node.name));
  let kickGuard;
  const impact=new ImpactRecovery(player,bank,entries);
  const groundedKick=fourKicks(player,bank,entries);
  const evade=evasionPose(player,bank,entries,EVADE);
  const roundPoses=new Map();
  const def=visual.f.def;
  const introRole=def.weapon==='fists'?'unarmed-intro':def.id==='gendo'?'elder-intro':
    def.weapon==='tanto'?'knife-intro':['nodachi','tetsubo'].includes(def.weapon)?'two-hand-intro':null;
  const club=def.id==='sachiko' && def.weapon==='tetsubo';
  const clubStances=new Map();
  const clubBoundary=club?player.byName.get('Spine'):null;
  const authoredHips=quat(), liveHipsInverse=quat();
  if(clubBoundary && clubBoundary.parent!==player.hips) throw new Error('Unexpected Sachiko Spine parent');
  // Fit standing upper-body clips to Sachiko without moving her pelvis, feet or weapon socket.
  function bindStandingUpper(record,stance=false,upright=false){
    const binding=bindNativeMotion(visual.model,record,{upperBody:true});
    if(!club)return binding;
    binding.fitRecoil=sachikoRibFit(record,player.byName);
    binding.fitStrike=sachikoStrikeSupport(record,player.byName);
    const track=record.clip.tracks.find(t=>t.name==='Hips.quaternion');
    const hip=stance ? new THREE.QuaternionKeyframeTrack(track.name,track.times,track.values).createInterpolant() : null;
    const sample=binding.sample, pelvis=new THREE.Vector3(), pivot=new THREE.Vector3(), neck=new THREE.Vector3(), side=new THREE.Vector3(), up=new THREE.Vector3(), axis=new THREE.Vector3();
    const neckBone=player.byName.get('Neck'), correction=quat();
    binding.sample=time=>{
      sample(time);
      if(hip){
        authoredHips.fromArray(hip.evaluate(time)).normalize();
        liveHipsInverse.copy(player.hips.quaternion).invert();
        clubBoundary.quaternion.premultiply(liveHipsInverse.multiply(authoredHips)).normalize();
      }
      player.hips.getWorldPosition(pelvis); clubBoundary.getWorldPosition(pivot); neckBone.getWorldPosition(neck);
      const face=visual.f.facing, pitch=Math.atan2(face*(neck.x-pelvis.x),neck.y-pelvis.y);
      // Art direction for this fighter: retain anticipation, ease deep bends toward 30 degrees.
      const start=THREE.MathUtils.degToRad(upright ? 0 : 12), range=THREE.MathUtils.degToRad(upright ? 4 : 18);
      if(pitch<=start)return;
      const target=start+range*Math.tanh((pitch-start)/range);
      const x=face*(neck.x-pivot.x), y=neck.y-pivot.y, radius=Math.hypot(x,y);
      if(radius<1e-6 || y<=0)return;
      const offset=face*(pivot.x-pelvis.x)*Math.cos(target)-(pivot.y-pelvis.y)*Math.sin(target);
      const turn=Math.atan2(x,y)-target+Math.asin(THREE.MathUtils.clamp(offset/radius,-1,1));
      // Build the correction axis from two directions so mirrored facing is handled once.
      side.set(face,0,0).add(pelvis);up.set(0,1,0).add(pelvis);
      player.hips.worldToLocal(side);player.hips.worldToLocal(up);
      axis.crossVectors(side,up).normalize();
      clubBoundary.quaternion.premultiply(correction.setFromAxisAngle(axis,turn)).normalize();
    };
    return binding;
  }
  const clubEntries={
    '2hand-idle':'idle',
    'great-sword--great-sword-walk':'advance',
    'great-sword--great-sword-walk-2':'retreat',
    'great-sword--great-sword-strafe':'far',
    'great-sword--great-sword-strafe-2':'near',
    'great-sword--great-sword-run-2':'dash',
    'great-sword--great-sword-blocking':'guard',
    'great-sword--great-sword-blocking-2':'hold',
    'great-sword--great-sword-blocking-3':'release'
  };
  // Wide staff/spear grips use the moving weapon-specific guard in animateBase.
  const neutralByWeapon={
    fists:'fighting-idle',katana:'great-sword--great-sword-idle',nodachi:'2hand-idle',
    tanto:'knife-idle',kodachi:'pro-sword-and-shield--sword-and-shield-idle-4'
  };
  const neutralSlug=def.id==='tamotsu'?'pro-sword-and-shield--sword-and-shield-idle':
    neutralByWeapon[def.weapon];
  // Boxing(1) is a guard loop; the separate "boxing" take owns the straight punch.
  const boxingGuard=def.weapon==='fists' && ['akuro','yosai'].includes(def.id)
    ? 'downloads--boxing-1-978fbe6d93' : null;
  const neutralTakes=new Map();
  const movePoses=new Map();
  localMotions().then(entries=>{
    evade.load(entries);groundedKick.load(entries);
    for(const entry of entries) {
      const fighter=visual.f.def;
      if(entry.folder===neutralSlug || entry.folder===boxingGuard || entry.folder==='fighting-idle'){
        nativeRecord(entry,fighter.id).then(record=>{
          // Chihaya carries no shield. Its donor grip folds her free thumb away from the palm.
          const keepFreeThumb=fighter.id==='chihaya' && entry.folder==='pro-sword-and-shield--sword-and-shield-idle-4';
          const neutralRecord=keepFreeThumb ? {...record,clip:{...record.clip,
            tracks:record.clip.tracks.filter(t=>!/^LeftHandThumb[123]\.quaternion$/.test(t.name))}} : record;
          neutralTakes.set(entry.folder,bindNativeMotion(visual.model,neutralRecord,{upperBody:true}));
        }).catch(()=>{});
      }
      const clubState=club && clubEntries[entry.folder];
      if(clubState)nativeRecord(entry,fighter.id).then(record=>{
        const binding=bindStandingUpper(record,true,['idle','guard','hold','release'].includes(clubState));
        const end=record.rootTravel.at(-1),start=record.rootTravel[0];
        clubStances.set(clubState,{binding,stride:Math.hypot(end[0]-start[0],end[2]-start[2])*binding.scale});
      }).catch(()=>{});
      if(entry.gameplay && (entry.gameplay.fighter===fighter.id || entry.gameplay.weapon===fighter.weapon)){
        const lead=entry.gameplay.leadIn && entries.find(x=>x.folder===entry.gameplay.leadIn);
        Promise.all([nativeRecord(entry,fighter.id),lead?nativeRecord(lead,fighter.id):null]).then(([record,prelude])=>{
          movePoses.set(entry.gameplay.move,{...entry.gameplay,
            pose:bindStandingUpper(record),
            lead:prelude?bindNativeMotion(visual.model,prelude,{upperBody:true}):null});
        }).catch(()=>{});
      }
      const unarmedRole=fighter.weapon==='fists' && entry.role==='victory-taunt';
      const common=['timeout-loss','ground-ko','straight-punch'].includes(entry.role) || entry.role?.endsWith('-reaction');
      const swordGuard=entry.role==='nodachi-guard' && fighter.weapon==='nodachi';
      if(!entry.role || !(common || entry.role===introRole || unarmedRole || swordGuard)) continue;
      nativeRecord(entry,visual.f.def.id).then(record=>{
        if(swordGuard || entry.role==='straight-punch' || entry.role.endsWith('-reaction')) roundPoses.set(entry.role,bindStandingUpper(record));
        else {
          const take=entry.role==='ground-ko' ? fitGroundKO(fighter.id,visual.model,record) : record;
          const binding=nativePose(visual,take,{travel:entry.role==='unarmed-intro',support:entry.support});
          binding.settleGround=take!==record && fighter.id==='sachiko';
          roundPoses.set(entry.role,binding);
        }
      }).catch(()=>{});
    }
  });
  let applied=false, groundAction=false, gait;
  const handStrikes=new Set(['light','medium','heavy','crHeavy']);
  const steppingPunch=f=>f.state==='attack' && f.move?.normal && handStrikes.has(f.move.name) &&
    (f.disarmed || f.def.weapon==='fists');
  function saveBase(){
    nodes.forEach((node,i)=>{
      saved[i][0].copy(node.position);saved[i][1].copy(node.quaternion);saved[i][2].copy(node.scale);
    });
  }
  function update() {
    if (applied) {
      nodes.forEach((node,i)=>{
        node.position.copy(saved[i][0]);node.quaternion.copy(saved[i][1]);node.scale.copy(saved[i][2]);
      });
      applied=false;
    }
    const fighter=visual.f;
    if(gait && (gait.facing!==fighter.facing ||
       Math.hypot(fighter.x-gait.last.x,(fighter.z??0)-gait.last.z)>.35*player.height)) gait=undefined;
    updateBase();
    if(fighter.grounded && (fighter.state==='dodge' || fighter.state==='roll')){
      saveBase();evade.apply(saved);applied=true;gait=exit=undefined;return;
    }
    evade.reset();
    const game=fighter.game;
    const loss=game?.phase==='ko' && game.koLoser===fighter && fighter.hp>0 && fighter.state==='idle';
    const intro=game?.phase==='intro' && fighter.state==='intro';
    const win=game?.phase==='ko' && game.koWinner===fighter && fighter.state==='win';
    const groundKO=game?.phase==='ko' && game.koLoser===fighter && fighter.hp<=0 && fighter.visualGroundKO;
    const role=groundKO?'ground-ko':loss?'timeout-loss':win?'victory-taunt':intro?introRole:null;
    const roundPose=roundPoses.get(role);
    if(roundPose && !(intro && fighter.disarmed) && (groundKO || fighter.grounded)) {
      saveBase();
      const frame=win?fighter.sf:game.pf;
      // Match the source's first torso landing to the game's standard KO arc.
      const t=groundKO?(frame<24?1.13*frame/24:1.13+(frame-24)/60):frame/60;
      roundPose.sample(intro?t%roundPose.duration:Math.min(t,roundPose.duration));
      let weight=THREE.MathUtils.smoothstep(frame,0,10);
      if(intro)weight*=THREE.MathUtils.smoothstep(game.fightFrame-game.pf,0,12);
      nodes.forEach((node,i)=>{
        node.position.lerp(saved[i][0],1-weight);
        node.quaternion.slerp(saved[i][1],1-weight);
      });
      visual.root.updateMatrixWorld(true);
      if(roundPose.settleGround && frame>24)impact.settleGround(THREE.MathUtils.smoothstep(frame,24,42));
      applied=true;gait=undefined;return;
    }
    if(groundAction){
      saveBase();groundedKick.apply();applied=true;gait=exit=undefined;return;
    }
    if(!gait && fighter.grounded && fighter.state==='walk') gait=new WalkingFeet(player);
    // A hand strike leaves both legs available to finish the incoming step.
    // Settle one foot at a time while the upper body follows the attack clock.
    if(gait && fighter.grounded && (fighter.state==='walk' || fighter.state==='idle' || steppingPunch(fighter))){
      saveBase();
      if(gait.advance()) {applied=true;return;}
      if(fighter.state!=='walk')gait=undefined;
    } else gait=undefined;
    if(impact.active){
      saveBase();
      impact.update(impact.capture());
      applied=true;return;
    }
    const f=visual.f, kick=f.state==='attack' && f.move?.normal && f.move.name==='jKick' && airKick;
    let id,phase,envelope;
    if (kick) {
      if(kickGuard?.move!==f.move){
        kickGuard={move:f.move,angles:upperBody.map(({node})=>node.quaternion.clone())};
      }
      const contact=f.move.startup+1;
      id=kick[0];
      const elapsed=f.mf/contact;
      const recovery=(f.mf-contact)/Math.max(1,f.move.total-contact);
      phase=f.mf<=contact ? kick[1]*elapsed : kick[1]+(1-kick[1])*recovery;
      envelope=Math.min(f.mf/3,(f.move.total-f.mf)/5);
    } else if (f.state==='backstep') {
      id=468;phase=f.sf/15;envelope=Math.min(f.sf/4,(15-f.sf)/4);
    } else {
      return;
    }
    const weight=THREE.MathUtils.smoothstep(envelope,0,1);
    if (!weight) return;
    saveBase();
    if (player.entry?.id!==id) player.select(entries.get(id),bank.data);
    player.sample(player.entry.duration*THREE.MathUtils.clamp(phase,0,1),false,false);
    nodes.forEach((node,i)=>{
      node.position.lerp(saved[i][0],1-weight);
      node.quaternion.slerp(saved[i][1],1-weight);
      node.scale.lerp(saved[i][2],1-weight);
    });
    if(kick){
      // Keep the character's own guard while the source legs and support solver
      // drive the kick. Source shoulder flips otherwise travel down both wrists.
      const returnToGuard=THREE.MathUtils.smoothstep(phase,.64,1);
      upperBody.forEach(({node,i},index)=>{
        node.quaternion.copy(kickGuard.angles[index]).slerp(saved[i][1],returnToGuard);
      });
      if(!f.grounded){
        // The simulation owns the jump arc. A retargeted foot reaching lower
        // during extension must not lift the entire character in midair.
        visual.root.position.copy(saved[0][0]);
        visual.model.position.copy(saved[1][0]);
        player.hips.position.copy(saved[2+player.bones.indexOf(player.hips)][0]);
      }

      const balance=Math.sin(Math.PI*phase)**2;
      player.byName.get('Spine').rotateX(-.10*balance);
      player.byName.get('Spine1').rotateZ(-.075*balance);
    }
    visual.root.updateMatrixWorld(true);

    applied=true;
  }
  const lower=[visual.root,visual.model,player.hips,...Object.values(player.kickSolver.legs).flatMap(leg=>leg.nodes)];
  const lowerWorld=()=>[player.hips,...['Left','Right'].flatMap(side=>player.kickSolver.legs[side].nodes.slice(2))]
    .map(bone=>bone.getWorldPosition(vec()));
  const upperBones=player.bones.filter(b=>/^(Spine|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))/.test(b.name));
  const upperPose=upperBones.map(b=>b.quaternion.clone());
  const leadPose=upperBones.map(b=>b.quaternion.clone());
  const shotGuard=visual.f.def.id==='tamotsu'?upperBones.map(b=>b.quaternion.clone()):null;
  let guardTicks=0,lastGuardTick=-1;
  const priorUpper=upperBones.map(b=>b.quaternion.clone());
  const neutralStart=upperBones.map(b=>b.quaternion.clone());
  const loopStart=upperBones.map(b=>b.quaternion.clone());
  let neutralTake=null,neutralAge=0,neutralTick=-1,leaving=0,lastExitTick=-1;
  function playNeutral(f){
    const free=f.grounded && f.game.phase==='fight' && f.state==='idle' && !f.hidden;
    const take=free && (f.disarmed ? neutralTakes.get('fighting-idle') :
      neutralTakes.get(boxingGuard) ?? neutralTakes.get(neutralSlug));
    if(take){
      if(take!==neutralTake){
        neutralTake=take;neutralAge=0;neutralTick=-1;leaving=0;
        upperBones.forEach((_,i)=>neutralStart[i].copy(priorUpper[i]));
        if(!applied)saveBase();
        applied=true;take.sample(0);upperBones.forEach((bone,i)=>loopStart[i].copy(bone.quaternion));
      }
      if(neutralTick!==f.game.pf){neutralAge++;neutralTick=f.game.pf;}
      if(!applied)saveBase();
      const duration=take.clip.duration,time=(neutralAge/60)%duration;
      take.sample(time);
      const seam=THREE.MathUtils.smoothstep(time,duration-Math.min(.18,duration/4),duration);
      const enter=THREE.MathUtils.smoothstep(neutralAge,0,10);
      upperBones.forEach((bone,i)=>{
        bone.quaternion.slerp(loopStart[i],seam).slerp(neutralStart[i],1-enter);
      });
      visual.root.updateMatrixWorld(true);applied=true;return;
    }
    if(neutralTake){
      neutralTake=null;leaving=5;lastExitTick=-1;
      upperBones.forEach((_,i)=>neutralStart[i].copy(priorUpper[i]));
    }
    if(!leaving)return;
    // Only locomotion/ordinary startup inherits a brief guard exit. Impacts,
    // jumps and releases retain their existing, state-specific animation.
    if(!f.grounded || f.game.phase!=='fight' || !['walk','dash','crouch','attack'].includes(f.state) ||
       (f.state==='attack' && (!f.move?.normal || f.mf>=f.move.startup))){leaving=0;return;}
    if(lastExitTick!==f.game.pf){lastExitTick=f.game.pf;leaving--;}
    if(!applied)saveBase();
    upperBones.forEach((bone,i)=>bone.quaternion.slerp(neutralStart[i],leaving/5));
    visual.root.updateMatrixWorld(true);applied=true;
  }
  let clubState=null,clubPhase=0,clubBlend=0,clubFrame=-1;
  const clubStart=upperBones.map(b=>b.quaternion.clone());
  const clubLast=upperBones.map(b=>b.quaternion.clone());
  let clubPosed=false,clubHeavyStart=null;
  function clubLayer(f){
    if(!club || f.disarmed || f.game.phase!=='fight')return;
    let state=f.state;
    const nearStrike=f.game.f.some(other=>other!==f && other.state==='attack' &&
      Math.abs(other.x-f.x)<2.4 && Math.abs((other.z??0)-(f.z??0))<.7);
    const blocking=state==='blockstun' || (nearStrike && f.intent.x<0 && !f.intent.down && state==='walk');
    if(blocking)state=clubState==='hold' || (clubState==='guard' && clubPhase>=.499)?'hold':'guard';
    else if(['walk','idle'].includes(state) && (clubState==='hold' || clubState==='guard' ||
      (clubState==='release' && clubPhase<.499)))state='release';
    else if(state==='walk'){
      if(Math.abs(f.vz)>Math.abs(f.vx))state=f.vz<0?'far':'near';
      else state=f.intent.x<0?'retreat':'advance';
    }
    if(state==='attack' && f.move?.name==='heavy' && f.mf>=f.move.total-10)state='idle';
    const take=clubStances.get(state);
    if(!take && state==='attack' && f.move?.name==='heavy' && f.mf===0 && clubPosed) clubHeavyStart=clubLast.map(q=>q.clone());
    if(!take && state==='attack' && f.move?.name==='heavy' && clubHeavyStart && f.mf<8){
      if(!applied)saveBase();
      const amount=1-THREE.MathUtils.smoothstep(f.mf,0,8);
      upperBones.forEach((bone,i)=>bone.quaternion.slerp(clubHeavyStart[i],amount));
      visual.root.updateMatrixWorld(true);applied=true;
    } else clubHeavyStart=null;
    if(!take){clubState=null;clubPosed=false;return;}
    if(state!==clubState){
      upperBones.forEach((bone,i)=>clubStart[i].copy(clubPosed?clubLast[i]:f.state==='attack' && f.move?.name==='heavy'?priorUpper[i]:bone.quaternion));
      clubPhase=0;clubBlend=0;clubState=state;clubFrame=-1;
    }
    if(clubFrame!==f.game.pf){
      clubFrame=f.game.pf;clubBlend=Math.min(1,clubBlend+.20);
      const duration=take.binding.clip.duration;
      if(state==='guard' || state==='release')clubPhase=Math.min(duration,clubPhase+(state==='guard'?1/30:1/18));
      else if(state==='idle' || state==='hold')clubPhase=(clubPhase+1/60)%duration;
      else clubPhase=(clubPhase+Math.hypot(f.vx,f.vz)*duration/Math.max(.1,take.stride))%duration;
    }
    if(!applied)saveBase();
    take.binding.sample(clubPhase);
    upperBones.forEach((bone,i)=>{
      bone.quaternion.slerp(clubStart[i],1-clubBlend);
      clubLast[i].copy(bone.quaternion);
    });
    visual.root.updateMatrixWorld(true);applied=true;clubPosed=true;
  }
  function playUpper(f) {
    if(!f.grounded){clubState=null;clubPosed=false;return;}
    clubLayer(f);
    const bowShot=shotGuard && f.state==='attack' && f.move?.name==='horsearcher';
    if(shotGuard && !bowShot)upperBones.forEach((bone,i)=>shotGuard[i].copy(bone.quaternion));
    let role,time,weight,motion;
    const guarding=f.def.weapon==='nodachi' && !f.disarmed && f.intent?.x<0 && !f.intent?.down &&
      ['idle','walk','blockstun'].includes(f.state);
    if(lastGuardTick!==f.game.pf){
      lastGuardTick=f.game.pf;
      guardTicks=THREE.MathUtils.clamp(guardTicks+(guarding?1:-2),0,12);
    }
    const mapped=f.state==='attack' && !f.disarmed && f.move && movePoses.get(f.move.name);
    if(mapped){
      const event=f.move.startup+(mapped.normal || mapped.secondEvent?1:0),frame=f.mf,end=f.move.total;
      time=frame<=event?THREE.MathUtils.lerp(mapped.start,mapped.event,frame/event):
        THREE.MathUtils.lerp(mapped.event,mapped.end,(frame-event)/Math.max(1,end-event));
      if(mapped.secondEvent && frame>event){
        const next=event+f.move.hitInterval;
        time=frame<=next?THREE.MathUtils.lerp(mapped.event,mapped.secondEvent,(frame-event)/(next-event)):
          THREE.MathUtils.lerp(mapped.secondEvent,mapped.end,(frame-next)/(end-next));
      }
      // The archer moves both hands from guard through the draw and back to guard.
      // Anchor both blend windows to the shot so the release keeps its source pose.
      const enter=bowShot?event:3, leave=bowShot?end-event:4;
      weight=THREE.MathUtils.smoothstep(frame,0,enter)*(1-THREE.MathUtils.smoothstep(frame,end-leave,end));
      if(mapped.startupOnly)weight*=1-THREE.MathUtils.smoothstep(frame,event,event+1);
      motion=mapped.pose;
    } else if(steppingPunch(f) && f.move.name==='light') {
      role='straight-punch';
      const contact=f.move.startup+1, end=f.move.total;
      weight=THREE.MathUtils.smoothstep(f.mf,0,Math.min(3,contact))*
        (1-THREE.MathUtils.smoothstep(f.mf,end-4,end));
      // The captured lead fist reaches full extension at 0.433 s and retracts by 1.0 s.
      time=f.mf<=contact?THREE.MathUtils.lerp(.20,.433333,f.mf/contact):
        THREE.MathUtils.lerp(.433333,1,(f.mf-contact)/Math.max(1,end-contact));
    } else if(f.state==='hitstun' && f.visualHitRole) {
      role=f.visualHitRole;
      const phase=f.sf/Math.max(1,f.stun+f.sf);
      const peak=role==='low-reaction'?.8:role==='side-reaction'?.533:.4;
      time=phase<.45?THREE.MathUtils.lerp(0,peak,phase/.45):
        THREE.MathUtils.lerp(peak,peak+.5,(phase-.45)/.55);
      weight=THREE.MathUtils.smoothstep(f.sf,0,2)*THREE.MathUtils.smoothstep(f.stun,0,4);
    }
    if(!role && !motion && guardTicks && ['idle','walk','blockstun'].includes(f.state)){
      role='nodachi-guard';
      time=.50*guardTicks/12;
      weight=THREE.MathUtils.smoothstep(guardTicks,0,4);
    }
    motion??=roundPoses.get(role);
    if(!motion || (!weight && !bowShot))return;
    if(!applied)saveBase();
    upperBones.forEach((bone,i)=>upperPose[i].copy(bone.quaternion));
    let leadWeight=0;
    if(mapped?.lead && f.mf<f.move.startup){
      leadWeight=1-THREE.MathUtils.smoothstep(f.mf,f.move.startup-4,f.move.startup);
      mapped.lead.sample(THREE.MathUtils.lerp(mapped.leadStart,mapped.leadEnd,f.mf/f.move.startup));
      upperBones.forEach((bone,i)=>leadPose[i].copy(bone.quaternion));
    }
    motion.sample(time);
    if(leadWeight)upperBones.forEach((bone,i)=>bone.quaternion.slerp(leadPose[i],leadWeight));
    upperBones.forEach((bone,i)=>bone.quaternion.slerp(bowShot?shotGuard[i]:upperPose[i],1-weight));
    if(mapped)motion.fitStrike?.(f,weight);
    if(f.state==='hitstun')motion.fitRecoil?.(weight);
    visual.root.updateMatrixWorld(true);applied=true;
  }
  let exit,wasIdle=false;
  const idleOrigin={};
  return ()=>{
    const f=visual.f;
    // On a shuffle entry, anchor the support to the *last displayed* sole,
    // not to a new base pose already translated by the first movement tick.
    if((!gait || (f.intent?.x<0 && idleOrigin.sf>30)) && wasIdle && f.grounded && f.state==='walk' && (f.intent?.depth || f.vz || f.intent?.x<0) &&
       f.facing===idleOrigin.facing && Math.hypot(f.x-idleOrigin.x,(f.z??0)-idleOrigin.z)<.35*player.height)
      gait=new WalkingFeet(player,idleOrigin);
    wasIdle=f.grounded && f.state==='idle';
    if(wasIdle){idleOrigin.sf=f.sf;idleOrigin.x=f.x;idleOrigin.z=f.z??0;idleOrigin.y=f.y;idleOrigin.facing=f.facing;}
    if(gait && f.state==='walk' && f.intent?.x<0 && (!gait.cachedBack || !gait.step || (!gait.retreat && !f.intent.depth)))gait.capturePlants();
    groundAction=groundedKick.begin(gait?.step?.side);
    impact.begin();
    if(!groundAction && gait && applied && f.grounded && !steppingPunch(f) && ['attack','crouch','hitstun','blockstun'].includes(f.state)){
      exit={state:f.state, start:f.sf, length:Math.max(2,Math.min(6,f.move?.startup??6)),
        world:lowerWorld(), pose:lower.map(node=>[node.position.clone(),node.quaternion.clone()])};
    }

    upperBones.forEach((bone,i)=>priorUpper[i].copy(bone.quaternion));
    const evadeToIdle=evade.active && f.state==='idle';
    update();
    // Do not bake an interrupted, inverted torso into the native guard entry.
    if(evadeToIdle)upperBones.forEach((bone,i)=>priorUpper[i].copy(bone.quaternion));
    playNeutral(f);
    playUpper(f);
    if(!exit)return;
    const u=(f.sf-exit.start)/exit.length;
    if(f.state!==exit.state || !f.grounded || u>=1 || u<0){exit=undefined;return;}
    if(!applied)saveBase();
    // Preserve the last visible step at an interrupt and return control to the
    // attack pose by its active frame. The simulation and hit timing run normally.
    const remaining=1-THREE.MathUtils.smoothstep(u,0,1);
    const goals=lowerWorld().map((goal,i)=>goal.lerp(exit.world[i],remaining));
    lower.forEach((node,i)=>{
      node.position.lerp(exit.pose[i][0],remaining);
      node.quaternion.slerp(exit.pose[i][1],remaining);
    });
    visual.root.updateMatrixWorld(true);
    player.hips.position.copy(player.hips.parent.worldToLocal(goals[0]));
    player.hips.updateWorldMatrix(true,true);
    for(const [i,side] of ['Left','Right'].entries()){
      const ankle=visual.root.worldToLocal(goals[1+2*i]);
      const toe=visual.root.worldToLocal(goals[2+2*i]).sub(ankle).normalize();
      const bind=player.bindDirections.get(side+'Foot');
      const pitch=Math.asin(THREE.MathUtils.clamp(toe.y,-1,1))-Math.asin(bind.y);
      toe.y=0;toe.normalize();
      player.kickSolver.solve(side,ankle,toe,pitch);
    }
    player.kickSolver.seatSoles();
    applied=true;
  };
}
