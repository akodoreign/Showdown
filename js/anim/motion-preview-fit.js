// Fits selected only by the paused Training motion browser. Never bind these
// to combat states or mutate the cached bank/record. Each call follows a fresh sample.
import {Quaternion, Vector3, MathUtils} from 'three';

const identity = new Quaternion();
const auTarget='2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf';
const auSource='a9d73cf43450ea066ac8604d5d7ff18f29e0eb9772c5c3fc0bbffff0ce40c2a2';
const gestures = new Map([[311,'Stand_Talking_Angry'],[409,'Finger_Wag_No'],[26,'Angry_Stomp'],
  [379,'Side_jumps_in_horse_stance'],[368,'Angry_To_Tantrum_Sit'],[70,'Cardio_Dance'],[86,'Basic_Jump'],[78,'Not_Your_Mom']]);
const vec = () => new Vector3();
const quat = () => new Quaternion();

// Solve in the shoulder-parent frame: it remains right-handed even when the
// actor faces left. Keep the sampled elbow plane and complete wrist orientation.
function palmConstraint(model, side) {
  const [arm, elbow, wrist] = ['Arm','ForeArm','Hand'].map(n => model.getObjectByName(side+n));
  const target=vec(), u=vec(), l=vec(), aim=vec(), bend=vec(), mid=vec(), end=vec();
  const first=quat(), second=quat(), hand=quat(), oldUpper=quat(), oldLower=quat();
  return {
    capture() { wrist.getWorldPosition(target); },
    reachable() { return arm.getWorldPosition(end).distanceTo(target)<elbow.position.length()+wrist.position.length()-.0001; },
    solve() {
      oldUpper.copy(arm.quaternion).normalize(); oldLower.copy(oldUpper).multiply(elbow.quaternion).normalize();
      hand.copy(oldLower).multiply(wrist.quaternion).normalize();
      u.copy(elbow.position).applyQuaternion(oldUpper); l.copy(wrist.position).applyQuaternion(oldLower);
      end.copy(target); arm.parent.worldToLocal(end); end.sub(arm.position);
      const a=u.length(), b=l.length(), reach=MathUtils.clamp(end.length(),Math.abs(a-b)+1e-8,a+b-1e-8);
      aim.copy(end).normalize(); bend.copy(u).addScaledVector(aim,-u.dot(aim));
      if(bend.lengthSq()<1e-12) { bend.copy(l).addScaledVector(aim,-l.dot(aim)); }
      if(bend.lengthSq()<1e-12) { bend.set(Math.abs(aim.x)<.8?1:0,Math.abs(aim.x)<.8?0:1,0);bend.addScaledVector(aim,-bend.dot(aim)); }
      const along=(a*a-b*b+reach*reach)/(2*reach);
      mid.copy(aim).multiplyScalar(along).addScaledVector(bend.normalize(),Math.sqrt(Math.max(0,a*a-along*along)));
      end.copy(aim).multiplyScalar(reach).sub(mid);
      first.setFromUnitVectors(u.normalize(),mid.normalize()).multiply(oldUpper).normalize();
      second.setFromUnitVectors(l.normalize(),end.normalize()).multiply(oldLower).normalize();
      arm.quaternion.copy(first); elbow.quaternion.copy(first.invert()).multiply(second);
      wrist.quaternion.copy(second.invert()).multiply(hand);
    }
  };
}

function fitCartwheel(visual) {
  const {model,root}=visual, [a,b,c]=['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n));
  const palms=['Left','Right'].map(s=>palmConstraint(model,s)), composed=quat(),share=quat();
  const originalA=quat(), originalB=quat();
  return seconds=>{
    palms.forEach(p=>p.capture());
    composed.copy(a.quaternion).multiply(b.quaternion).multiply(c.quaternion).normalize();
    share.identity().slerp(composed,1/3);
    // The two arms reach closest to full extension during the first inversion.
    // Ease the torso fit back there instead of stretching either arm to the old palm.
    const tick=seconds*60;
    const inversion=MathUtils.smoothstep(tick,55,74)*(1-MathUtils.smoothstep(tick,79,87));
    // Keep the entry and upright recovery tall. Their original chest path is
    // part of the cartwheel, not the hand-supported overbend being repaired.
    const support=MathUtils.smoothstep(tick,40,65)*(1-MathUtils.smoothstep(tick,130,150));
    const shareA=MathUtils.lerp(.50,.57-.42*inversion,support);
    const entryB=MathUtils.lerp(.47,.40,MathUtils.smoothstep(tick,90,130));
    const shareB=MathUtils.lerp(entryB,.94-.54*inversion,support);
    originalA.copy(a.quaternion).normalize(); originalB.copy(b.quaternion).normalize();
    const pose=gain=>{
      a.quaternion.copy(originalA).slerp(share,gain*shareA);
      b.quaternion.copy(originalB).slerp(share,gain*shareB);
      c.quaternion.copy(a.quaternion).multiply(b.quaternion).invert().multiply(composed);
      root.updateMatrixWorld(true);
    };
    pose(1);
    if(!palms.every(p=>p.reachable())) {
      let low=0,high=1;
      for(let i=0;i<10;i++){const mid=(low+high)*.5;pose(mid);if(palms.every(p=>p.reachable()))low=mid;else high=mid;}
      pose(low);
    }
    palms.forEach(p=>p.solve()); root.updateMatrixWorld(true);
  };
}

// Seven grounded library takes, identified by their immutable donor bytes.
// Never apply to Defeated, a floor contact, or a similarly named combat state.
const uprightSources=new Map([
  [10005,'bb674177547496adb16d587d95a730c6b872e5be6237f1cef55598a8b49ef4b3'],
  [455967771,'fc23bcf8fb8a486f503a11042b75552778acd52a893975431babfad682810b3c'],
  [2251994971,'f4560f0d7299d4110480983ec2f91f47336c21d040d4ddb4b84492e4e09f6a4c'],
  [411997985,'1ddbe4dd197e6d0c9b1ad318fcb4a33a665d7537be109dc022f5cb33c30fcc5a'],
  [1426420708,'43b37352553dca991a51ebf701170ac83dce4dae5be8cfd1b2470007c542d0f7'],
  [2897185930,'4a42f3b9e1bef8787b06023d92f88be9b1f46e64d89a2f0d54617079c26bf7d0'],
  [240186149,'092334ea3cd20a8d3add40e36c7243ec4b0e516c4d26156a4eb4b955093d027e'],
]);
const chihayaTarget='1da1c82f57bd9ae2a0f22147feef142e9e9619e43db0ed128f4705d5759d729f';
function fitUpright(visual,ga,gb){
  const {root,model}=visual,[a,b,c]=['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n));
  const palms=['Left','Right'].map(s=>palmConstraint(model,s));
  const A=quat(), B=quat(), product=quat(), share=quat(), start=vec(), at=vec();
  return ()=>{
    A.copy(a.quaternion).normalize();B.copy(b.quaternion).normalize();
    product.copy(A).multiply(B).multiply(c.quaternion).normalize();share.identity().slerp(product,1/3);
    c.getWorldPosition(start);palms.forEach(p=>p.capture());
    const pose=gain=>{
      a.quaternion.copy(A).slerp(share,gain*ga);b.quaternion.copy(B).slerp(share,gain*gb);
      c.quaternion.copy(a.quaternion).multiply(b.quaternion).invert().multiply(product);root.updateMatrixWorld(true);
    };
    // Preserve the sampled chest orientation, cap its translation, and keep both original wrists reachable.
    const reachable=()=>c.getWorldPosition(at).distanceTo(start)<.095 && palms.every(p=>p.reachable());
    pose(1);
    if(!reachable()){
      let lo=0,hi=1;for(let j=0;j<12;j++){const m=(lo+hi)*.5;pose(m);if(reachable())lo=m;else hi=m;}
      if(lo<.001){pose(0);return;}pose(lo);
    }
    palms.forEach(p=>p.solve());root.updateMatrixWorld(true);
  };
}

// Eased intervals on the 60 Hz Training clock. Only the listed bodies were
// approved for each beat. Leave You_Groove's later shoulder glance alone.
const beatFit=(name,limit,windows,actors)=>({name,limit,windows,actors:new Set(actors.split(' '))});
const previewBeats=new Map([
  [66,beatFit('Boom_Dance', .83, [[215,221,227,233]], 'natsuko rensei gendo shizue haruki tamotsu sayo yosai yasurugi shogen chihaya')],
  [297,beatFit('Personalized_Gesture', .83, [[-10,-1,3,10]], 'gendo shizue haruki tamotsu sayo yasurugi shogen chihaya')],
  [594,beatFit('Hip_Hop_Dance_3', 1.02, [[141,147,151,158]], 'natsuko rensei gendo shizue haruki mitsue tamotsu sayo yosai yasurugi shogen chihaya')],
  [76,beatFit('Love_You_Pop_Dance', 1.05, [[476,482,486,493]], 'natsuko rensei gendo shizue haruki mitsue tamotsu sayo yosai shogen chihaya')],
  [65,beatFit('Bass_Beats', .96, [[-4,3,10,18],[341,347,358,366]], 'natsuko rensei gendo shizue haruki mitsue tamotsu sayo yosai chihaya katsuo akuro shogen yasurugi')],
  [84,beatFit('You_Groove', 1.02, [[322,328,335,342]], 'natsuko rensei gendo shizue haruki mitsue sayo yosai yasurugi akuro chihaya katsuo')],
]);
function fitBeat(visual,{limit,windows}) {
  const neck=visual.model.getObjectByName('Neck'), head=visual.model.getObjectByName('Head');
  return seconds=>{
    const t=seconds*60;
    let weight=0;
    for(const [a,b,c,d] of windows)weight=Math.max(weight,MathUtils.smoothstep(t,a,b)*(1-MathUtils.smoothstep(t,c,d)));
    if(!weight)return;
    const bend=neck.quaternion.angleTo(identity)+head.quaternion.angleTo(identity);
    const gain=bend>.0001?Math.tanh(bend/limit)*limit/bend:1;
    neck.quaternion.slerp(identity,weight*(1-gain));head.quaternion.slerp(identity,weight*(1-gain));
    visual.root.updateMatrixWorld(true);
  };
}

export function bindPreviewFit(visual,entry,record) {
  const actor=visual.f.def.id;
  const beat=previewBeats.get(entry.id);
  if(!entry.folder && beat?.name===entry.name && beat.actors.has(actor))return fitBeat(visual,beat);
  if(entry.folder && uprightSources.has(entry.id) && record?.source?.sha256===uprightSources.get(entry.id)){
    if(actor==='chihaya' && record.targetSha256===chihayaTarget)return fitUpright(visual,1,.60);
    if(actor==='yasurugi' && record.targetSha256===auTarget)return fitUpright(visual,.56,.72);
  }
  if(!entry.folder && gestures.has(entry.id) && gestures.get(entry.id)===entry.name &&
     !(actor==='katsuo' && (entry.id===379 || entry.id===368))) {
    // These named direction-bank takes fold the head into the shoulder or
    // turn it back across the collar. Keep small gestures and signed timing.
    const neck=visual.model.getObjectByName('Neck'), head=visual.model.getObjectByName('Head');
    return ()=>{
      const bend=neck.quaternion.angleTo(identity)+head.quaternion.angleTo(identity);
      const gain=bend>.0001 ? Math.tanh(bend/.83)*.83/bend : 1;
      neck.quaternion.slerp(identity,1-gain);head.quaternion.slerp(identity,1-gain);
      visual.root.updateMatrixWorld(true);
    };
  }
  // Two short direction-bank reversals on Mitsue: a single head accent
  // in the dance, and the opening four ticks of the raised-hand gesture.
  // Outside the eased witness windows leave the exact sampled pose alone.
  if(actor==='mitsue' && !entry.folder && ((entry.id===66 && entry.name==='Boom_Dance') ||
      (entry.id===297 && entry.name==='Personalized_Gesture'))) {
    const neck=visual.model.getObjectByName('Neck'), head=visual.model.getObjectByName('Head');
    return seconds=>{
      const t=seconds*60, strength=entry.id===66 ?
        MathUtils.smoothstep(t,215,221)*(1-MathUtils.smoothstep(t,227,233)) : 1-MathUtils.smoothstep(t,3,10);
      if(strength===0)return;
      const bend=neck.quaternion.angleTo(identity)+head.quaternion.angleTo(identity);
      const gain=bend>.0001 ? Math.tanh(bend/.83)*.83/bend : 1;
      neck.quaternion.slerp(identity,strength*(1-gain));head.quaternion.slerp(identity,strength*(1-gain));
      visual.root.updateMatrixWorld(true);
    };
  }
  if(actor==='yasurugi' && entry.id===2584354937 && entry.folder==='capoeira--au' &&
     record?.source?.sha256===auSource && record.targetSha256===auTarget) return fitCartwheel(visual);
  return null;
}
