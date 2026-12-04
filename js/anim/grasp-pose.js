// Paired native wrist control. Resolve one shared contact in arena space: neither
// fighter samples the other's (possibly previous-frame) skeleton in Match.render.
import {MathUtils, Quaternion, Vector3} from 'three';
import {standingHeight} from '../body-scale.js';
const V=(x=0,y=0,z=0)=>new Vector3(x,y,z), Q=()=>new Quaternion();
const smooth=MathUtils.smoothstep,clamp=MathUtils.clamp;

function arm(model,side){
  const bone=n=>model.getObjectByName(side+n), upper=bone('Arm'),lower=bone('ForeArm'),hand=bone('Hand');
  const middle=bone('HandMiddle1').position.clone().multiplyScalar(.72);
  const across=bone('HandThumb1').position.clone().sub(bone('HandPinky1').position);
  const normal=middle.clone().cross(across).normalize();if(normal.z<0)normal.negate();
  const links=[];
  for(const d of ['Thumb','Index','Middle','Ring','Pinky'])for(let i=1;i<=3;i++){
    const b=bone('Hand'+d+i), child=bone('Hand'+d+(i+1));
    const axis=child.position.clone().cross(d==='Thumb'?middle:normal).normalize();
    links.push([b,axis,(d==='Thumb'?.38:i===1?.65:.88)]);
  }
  const nodes=[upper,lower,hand,...links.map(([b])=>b)], base=nodes.map(Q),last=nodes.map(Q);
  // Convert desired rays through the actual parent matrix, including mirrored facing.
  function aim(b,ray,target){
    const to=b.parent.worldToLocal(target.clone()).sub(b.position);
    if(to.lengthSq()>1e-10)b.quaternion.setFromUnitVectors(ray.clone().normalize(),to.normalize());
    b.updateWorldMatrix(false,false);
  }
  return {nodes,base,last,
    solve(target,weight,curl,occupied){
      const a=upper.getWorldPosition(V()),axis=target.clone().sub(a);
      if(axis.lengthSq()<1e-10)return;
      const l=lower.position.length(),r=hand.position.length()+middle.length();
      const dist=clamp(axis.length(),Math.abs(l-r)+.005,(l+r)*.985);axis.normalize();
      const pole=V(0,-1,side==='Left'?.30:-.30).projectOnPlane(axis);
      if(pole.lengthSq()<1e-8)pole.set(1,0,0).projectOnPlane(axis);pole.normalize();
      const along=(l*l-r*r+dist*dist)/(2*dist);
      const elbow=a.clone().addScaledVector(axis,along).addScaledVector(pole,Math.sqrt(Math.max(0,l*l-along*along)));
      const end=a.addScaledVector(axis,dist);
      aim(upper,lower.position,elbow);aim(lower,hand.position,end);aim(hand,middle,end);
      if(!occupied)for(const [b,axis,bend] of links)b.quaternion.setFromAxisAngle(axis,bend*curl);
      nodes.forEach((b,i)=>b.quaternion.slerp(base[i],1-weight));
    }};
}

export function graspPose({f,model},view){
  const hands=['Left','Right'].map(s=>arm(model,s));
  let applied=0,heldMove=null,heldFacing=1,previous='',exit='';
  function restore(){
    for(let j=0;j<applied;j++)hands[j].nodes.forEach((b,i)=>b.quaternion.copy(hands[j].base[i]));
    applied=0;
  }
  function apply(){
    const hold=f.state==='graspHold',victim=f.state==='grasped';
    const attempt=f.state==='attack' && f.move?.normal && f.move.name==='throw';
    if(hold){heldMove=f.move;heldFacing=f.facing;}
    if(!hold&&!attempt)heldMove=null;
    const toss=attempt && heldMove && heldMove===f.move;
    // Let go continuously on a timed break or on the first frames of a fall.
    // Interrupt immediately for any new move; never blend a grab into its startup.
    if((previous==='graspHold'||previous==='grasped') &&
       (f.state==='idle'||(previous==='grasped' && f.state==='knockdown')))exit=f.state;
    previous=f.state;
    if(f.state!==exit || f.sf>=7)exit='';
    if(!hold&&!victim&&!attempt&&!exit)return;
    applied=(!view.equippedWeapon || f.disarmed)?2:1;
    for(let j=0;j<applied;j++)hands[j].nodes.forEach((b,i)=>hands[j].base[i].copy(b.quaternion));
    if(exit){
      const w=1-smooth(f.sf,0,7);
      for(let j=0;j<applied;j++)hands[j].nodes.forEach((b,i)=>b.quaternion.slerp(hands[j].last[i],w));
      return;
    }
    const other=f.game?.f?.find(p=>p!==f),att=victim?other:f,def=victim?f:other;
    if(!att || !def)return;
    const phase=hold||victim?(att.sf??0):0,wave=Math.sin(phase*.31),side=att.facing;
    const h=Math.min(standingHeight[att.def.id]??1.78,standingHeight[def.def.id]??1.78);
    const span=clamp((def.x-att.x)*side,.32,.92);
    const bind=V(att.x+side*(span*.52+.024*wave),att.y+h*(.79+.019*wave),
      (att.z??0)+clamp((def.z??0)-(att.z??0),-.28,.28)*.5+.265+.018*Math.sin(phase*.23));
    let w=1,curl=victim?.30:.90;
    if(victim){w=smooth(f.sf+1,0,4);bind.x+=side*.042;bind.y+=.012;}
    if(attempt){
      const {startup,active,total}=f.move,release=startup+active,dt=f.mf-release;
      if(toss){
        // The sim pivots/faces the released opponent. Read that facing after the
        // pivot; don't duplicate the swap or invent an extra launch/root offset.
        const arc=smooth(dt+1,0,7),back=f.facing!==heldFacing;
        bind.set(f.x+side*(.30+(.39-(back?.07:0))*arc),f.y+h*.79+arc*(back?.22:.11),(f.z??0)+.265+arc*(back?.19:-.09));
        w=1-smooth(dt,6,Math.max(8,total-release-2));curl=.82*(1-arc);
      }else{
        w=smooth(f.mf,0,startup)*(1-smooth(f.mf,release,total-2));curl=.18+.54*smooth(f.mf,startup-2,release);
      }
    }
    hands[0].solve(bind,w,curl,view.gendoGear && !f.disarmed);
    // Leave an equipped primary in its authored hand. An empty second hand
    // supports the wrist from below instead of coinciding with the lead palm.
    if(applied===2){
      const brace=bind.clone().add(V(-side*(victim?-.085:.075),victim?.13:-.08,-.13));
      hands[1].solve(brace,w,curl*.8,false);
    }
    if(hold||victim)for(let j=0;j<applied;j++)hands[j].nodes.forEach((b,i)=>hands[j].last[i].copy(b.quaternion));
  }
  return {restore,apply,get active(){return applied!==0;}};
}
