import {Vector3, Quaternion, MathUtils} from 'three';

// Last Match display layer, after the equipped stance and weapon solve. Restore
// before sampling again: repeated renders must not become animation inputs.
const rigs=new WeakMap(), rad=Math.PI/180, up=new Vector3(0,1,0);
const vec=()=>new Vector3(), quat=()=>new Quaternion();
const wrap=x=>Math.atan2(Math.sin(x),Math.cos(x));
const twist=q=>wrap(2*Math.atan2(q.y,q.w)); // swing * twist about the neutral rig's up axis
const sel=f=>f.grounded && !f.crouching && !f.move?.air && (f.state==='idle'||f.state==='walk'||f.state==='blockstun'||f.state==='attack');
function bind(s){
  const get=n=>s.model.getObjectByName(n),hip=get('Hips'),sp=get('Spine'),mid=get('Spine1'),ch=get('Spine2'),neck=get('Neck');
  const arms=['Left','Right'].map(k=>['Shoulder','Arm','ForeArm','Hand'].map(n=>get(k+n)));
  if(!hip||sp?.parent!==hip||mid?.parent!==sp||ch?.parent!==mid||!neck||arms.flat().some(n=>!n))return;
  const root=hip.parent, mesh=get('Body_Base'), sk=mesh.skeleton;
  // These native rigs have identity local bind rotations, but different spinal
  // socket offsets. Read the actual sized inverse bind, never the previous pose.
  const bindPos=n=>vec().setFromMatrixPosition(sk.boneInverses[sk.bones.indexOf(n)].clone().invert());
  const ref=bindPos(arms[0][0]).lerp(bindPos(arms[1][0]),.5).sub(bindPos(hip));
  const base=bindPos(sp).sub(bindPos(hip)), club=get('Held_Tetsubo');
  const rot=n=>{const q=quat();for(let p=n;p&&p!==root;p=p.parent)q.premultiply(p.quaternion);return q;};
  const pos=n=>root.worldToLocal(n.getWorldPosition(vec()));
  const orient=(n,q)=>{n.quaternion.copy(rot(n.parent).invert().multiply(q)).normalize();n.updateWorldMatrix(false,false);};
  const aim=(n,a,b)=>{if(a.lengthSq()>1e-14&&b.lengthSq()>1e-14)orient(n,quat().setFromUnitVectors(a.normalize(),b.normalize()).multiply(rot(n)));};
  const pelvicSockets=hip.children.filter(n=>n!==sp);
  const nodes=[hip,...pelvicSockets,sp,mid,ch,neck,...arms.flat(),...(club?[club]:[])],save=nodes.map(()=>[vec(),quat()]);let applied=false;
  return {restore(){if(!applied)return;nodes.forEach((n,i)=>{n.position.copy(save[i][0]);n.quaternion.copy(save[i][1]);});applied=false;},apply(f){
    root.updateWorldMatrix(true,true);nodes.forEach((n,i)=>{save[i][0].copy(n.position);save[i][1].copy(n.quaternion);});applied=true;
    const h=pos(hip), origin=hip.getWorldPosition(vec());
    const axis=d=>root.worldToLocal(origin.clone().add(d)).sub(h).normalize();
    const U=axis(vec().set(0,1,0)),F=axis(vec().set(f.facing,0,0)),side=F.clone().cross(U).normalize();
    const pitch=d=>Math.atan2(d.dot(F),d.dot(U));
    const avg=pos(arms[0][0]).lerp(pos(arms[1][0]),.5).sub(h),raw=pitch(avg);
    const hipQ=rot(hip),inv=hipQ.clone().invert(),cq=rot(ch),nq=rot(neck);
    const yaw=10*rad*Math.tanh(twist(inv.clone().multiply(cq))/(10*rad));
    const hands=arms.map(chain=>({p:chain.map(pos),rotations:chain.map(rot),q:rot(chain[3])}));
    // Keep the synchronized coronal lean. Solve the free native yaw after
    // applying sagittal tilt: right multiplication adds the exact axial twist
    // even if the sampled pelvis is pitched, banked or turning in depth.
    const bank=Math.atan2(avg.dot(side),avg.dot(U));
    const frame=ang=>{const q=quat().setFromAxisAngle(side,-ang).multiply(quat().setFromAxisAngle(F,bank));
      const add=wrap(yaw-twist(inv.clone().multiply(q)));return q.multiply(quat().setFromAxisAngle(up,add));};
    // Calibrate the neutral curve of THIS rig (not straight individual bone
    // axes). A monotone soft band retains small pitch changes at both limits.
    const target=(2.5+2.35*Math.tanh((raw/rad-2.5)/4))*rad;
    // Keep a little authored articulation instead of treating the three spine
    // links as one rigid bar. Progressively flex (never extend) from the
    // lumbar socket, with most of the movement still in the native hip turn.
    const flex=.6*rad*(.5+.5*Math.tanh((pitch(pos(ch).sub(pos(mid)))-pitch(pos(mid).sub(pos(sp))))/.8));
    const calibrate=()=>{let a=target;for(let i=0;i<5;i++)a+=wrap(target-pitch(ref.clone().applyQuaternion(frame(a))));return a;};
    const a=calibrate(),basis=frame(a);
    // Swing the lumbar socket about the unmoved pelvis at its native radius;
    // legs, foot plants, the hip-mounted scabbard and hip travel are untouched.
    // Chihaya's sampled pelvis can still pitch forward beneath an upright
    // lumbar segment. Take the excess out of the pelvis, rather than hiding
    // extension at L5. The thigh and sheath sockets counter-pivot at the
    // original radius: no hip travel, ankle shift, draw or sheath drift.
    const hipPitch=pitch(up.clone().applyQuaternion(hipQ)),backPitch=pitch(up.clone().applyQuaternion(basis));
    if(f.def.id==='chihaya' && hipPitch>backPitch-.15*rad){
      const nq=quat().setFromAxisAngle(side,hipPitch-backPitch+.15*rad).multiply(hipQ);
      const thorax=frame(a+flex),extra=wrap(twist(nq.clone().invert().multiply(thorax))-yaw);
      nq.multiply(quat().setFromAxisAngle(up,extra));const counter=nq.clone().invert().multiply(hipQ);
      pelvicSockets.forEach(n=>{n.position.applyQuaternion(counter);n.quaternion.premultiply(counter);});
      orient(hip,nq);
    }
    sp.position.copy(base).applyQuaternion(basis).applyQuaternion(rot(hip).invert());
    orient(sp,basis);orient(mid,frame(a+flex*.5));orient(ch,frame(a+flex));orient(neck,nq);
    // Preserve the original wrist frames and prop direction. Borrow reach
    // from the clavicle before moving a grip. Both club palms share a single
    // translation if an authored reach is outside the corrected shoulder span.
    const goals=hands.map(o=>o.p[3].clone()),shift=vec();
    if(club && !f.disarmed){for(let it=0;it<12;it++)for(let i=0;i<2;i++){
      const start=pos(arms[i][0]),p=hands[i].p,cap=p[0].distanceTo(p[1])+p[1].distanceTo(p[2])+p[2].distanceTo(p[3])-.0003;
      const d=goals[i].clone().add(shift).sub(start),l=d.length();if(l>cap)shift.addScaledVector(d,(cap-l)/l);
    }goals.forEach(g=>g.add(shift));}
    arms.forEach(([cl,u,e,w],i)=>{const orig=hands[i],p=orig.p,g=goals[i],c=pos(cl),l0=p[0].distanceTo(p[1]),l=p[1].distanceTo(p[2]),t=p[2].distanceTo(p[3]);
      // The shoulder socket closest to the original one inside the wrist's
      // reach sphere. Construct the elbow on its authored side of the arm.
      let d=g.clone().sub(c),dist=d.length();if(dist<1e-8)return;d.normalize();let preferred=p[1].clone().sub(c).normalize();
      const cap=l+t-.00005,min=MathUtils.clamp((dist*dist+l0*l0-cap*cap)/(2*dist*l0),-1,1);
      if(preferred.dot(d)<min){const pole=preferred.clone().addScaledVector(d,-preferred.dot(d)).normalize();preferred=d.clone().multiplyScalar(min).addScaledVector(pole,Math.sqrt(1-min*min));}
      orient(cl,orig.rotations[0]);aim(cl,pos(u).sub(c),preferred);orient(u,orig.rotations[1]);const shoulder=pos(u);d=g.clone().sub(shoulder);dist=d.length();if(dist<1e-8)return;d.normalize();
      const old=p[3].clone().sub(p[1]).normalize(),pole=p[2].clone().sub(p[1]);pole.addScaledVector(old,-pole.dot(old)).applyQuaternion(quat().setFromUnitVectors(old,d)).normalize();
      const reach=MathUtils.clamp(dist,Math.abs(l-t)+1e-7,l+t-1e-7),along=(reach*reach+l*l-t*t)/(2*reach);
      aim(u,pos(e).sub(shoulder),d.clone().multiplyScalar(along).addScaledVector(pole,Math.sqrt(Math.max(0,l*l-along*along))));
      orient(e,orig.rotations[2]);const elbow=pos(e);aim(e,pos(w).sub(elbow),g.clone().sub(elbow));orient(w,orig.q);
    });
    if(club&&shift.lengthSq()>0){const p=pos(club).add(shift);club.position.copy(club.parent.worldToLocal(root.localToWorld(p)));}
    root.updateWorldMatrix(true,true);
  }};
}
export function restoreStandingBack(m){for(const s of m.sprites)rigs.get(s)?.restore();}
export function applyStandingBack(m){if(m.phase!=='fight'||m.grasp)return;for(const [i,s] of m.sprites.entries()){
  const f=m.f[i];if(!['sachiko','chihaya'].includes(f?.def?.id)||!s?.model||f.hp<=0||!sel(f))continue;
  let r=rigs.get(s);if(!r){r=bind(s);if(!r)continue;rigs.set(s,r);}r.apply(f);
}}
