import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
const modulePins={};
const hash = data => createHash('sha256').update(data).digest('hex');
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
},load(url,context,next) {
  const result=next(url,context);
  if(url.startsWith(new URL('js/',repo).href) && result.source!=null){
    modulePins[url.slice(repo.href.length)]=hash(typeof result.source==='string'?result.source:Buffer.from(result.source));
  }
  return result;
}});
const T = await import(three);
const localRequest = globalThis.Request;
const pins = {};
const networkFetch = globalThis.fetch;
Object.assign(globalThis, {
  self: globalThis, location: {href: new URL('index.html', repo).href},
  Request: class extends localRequest {
    constructor(url, options) { super(typeof url === 'string' ? new URL(url, repo) : url, options); }
  },
  ProgressEvent: class {},
  createImageBitmap: async () => ({width: 1, height: 1, close() {}}),
  document: {createElement: () => ({getContext: () => new Proxy({}, {get: (_, k) => /Gradient$/.test(k) ? () => ({addColorStop() {}}) : () => {}})})},
  async fetch(request) {
    const url = new URL(request?.url ?? request, repo);
    if (url.protocol === 'blob:') return networkFetch(request);
    assert.ok(url.href.startsWith(repo.href), `Unexpected request: ${url}`);
    try { const data=readFileSync(url); pins[url.href.slice(repo.href.length)] = hash(data); return new Response(data); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});

// CPU-only: actual native body, authored prop, stock CommandReader, Match and projectile art.
// NATSUKO_TRACE=1 emits JSON markers and the asset hashes actually read. No network or renderer.
const {FX} = await import('../../js/fx.js');
const sides=['Left','Right'], digits=['Thumb','Index','Middle','Ring','Pinky'];
const v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z);
const round=x=>Number(x.toFixed(6));
const hashIfPresent=path=>{try{return hash(readFileSync(new URL(path,repo)));}catch(e){if(e.code!=='ENOENT')throw e;return null;}};
const checkout={loader:hashIfPresent('js/live-fighter.js'),poseFile:hashIfPresent('js/anim/natsuko-yari.js')};
if(process.env.NATSUKO_TRACE)console.log('NATSUKO_CHECKOUT '+JSON.stringify(checkout));
const def=BY_ID.natsuko, opponent=BY_ID.gendo;
const visuals=await loadFighters([def,opponent]);
assert.equal(pins['art/True3d/natsuko/natsuko_base.glb'],'e76012e2b8237987b7cdb10c0efce0831ffe34f66e3a3c842d33e0481b7512df');
assert.equal(pins['art/True3d/natsuko/weapons/natsuko_yari.glb'],'5270cc5e4cd4de301f63ed17be4a46db3612a1f9bafb5123a992eedc46fcc246');

// Classify skin once, not by where a point happens to land after posing.
function handSamples(skin, side) {
  const {skinIndex,skinWeight,position}=skin.geometry.attributes, seen=new Set(), result=[];
  const names=skin.skeleton.bones.map(b=>b.name===side+'Hand'?'Palm':digits.find(d=>b.name.startsWith(side+'Hand'+d)));
  for(let i=0;i<position.count;i++) {
    const votes={}; let total=0;
    for(let j=0;j<4;j++) {
      const d=names[skinIndex.getComponent(i,j)], w=skinWeight.getComponent(i,j);
      if(d && w){votes[d]=(votes[d]??0)+w;total+=w;}
    }
    if(total<=.8)continue;
    const key=v().fromBufferAttribute(position,i).toArray().join(',');
    if(seen.has(key))continue;
    seen.add(key);result.push([i,Object.keys(votes).sort((a,b)=>votes[b]-votes[a])[0]]);
  }
  assert.deepEqual([...new Set(result.map(([,d])=>d))].sort(),['Palm',...digits].sort()); return result;
}
// Same native thumb-up calibration as the off-prop bench: measure in upper-
// arm/forearm coordinates, not reflected world axes or total quaternion angle.
function rightArmAngles(model) {
  const bone=n=>model.getObjectByName('Right'+n);
  const upper=bone('ForeArm').position.clone().normalize(), fore=bone('Hand').position.clone().normalize();
  const long=bone('HandMiddle1').position.clone().normalize();
  const thumb=bone('HandThumb1').position.clone().sub(bone('HandPinky1').position).projectOnPlane(long).normalize();
  const sign=Math.sign(v().crossVectors(long,thumb).z);
  const align=(a,b)=>new T.Quaternion().setFromUnitVectors(a,b);
  const signed=(a,b,n)=>round(sign*T.MathUtils.radToDeg(Math.atan2(v().crossVectors(a,b).dot(n),a.dot(b))));
  const radial=thumb.clone().applyQuaternion(align(long,fore));
  const lowerQ=bone('ForeArm').quaternion, handQ=bone('Hand').quaternion;
  const limb=fore.clone().applyQuaternion(lowerQ), hand=long.clone().applyQuaternion(handQ);
  const neutral=upper.clone().negate().projectOnPlane(limb).normalize();
  return {elbow:round(T.MathUtils.radToDeg(upper.angleTo(limb))),
    forearm:signed(neutral,radial.clone().applyQuaternion(lowerQ),limb),
    wristRoll:signed(radial.clone().applyQuaternion(align(fore,hand)),thumb.clone().applyQuaternion(handQ),hand),
    wristBend:round(T.MathUtils.radToDeg(fore.angleTo(hand)))};
}
// Compare the actual palmar (not dorsal) skin to the lower half of the shaft.
// Classify faces on the pinned translation-only native bind, before skinning.
function supportSurface(skin,held){
  const {position,skinIndex,skinWeight}=skin.geometry.attributes, index=skin.geometry.index;
  const bone=n=>skin.skeleton.getBoneByName('LeftHand'+n), palm=bone('');
  const closing=v().crossVectors(bone('Index1').position.clone().sub(bone('Pinky1').position),bone('Middle1').position).normalize();
  if(closing.z<0)closing.negate();
  const palmIndex=skin.skeleton.bones.indexOf(palm), faces=[];
  const isPalm=i=>[0,1,2,3].some(j=>skinIndex.getComponent(i,j)===palmIndex && skinWeight.getComponent(i,j)>.5);
  for(let k=0;k<index.count;k+=3){
    const ids=[0,1,2].map(j=>index.getX(k+j));if(!ids.every(isPalm))continue;
    const [a,b,c]=ids.map(i=>v().fromBufferAttribute(position,i));
    if(T.Triangle.getNormal(a,b,c,v()).dot(closing)>.55)faces.push(ids);
  }
  assert.ok(faces.length>5,'missing weighted palmar facets');
  return ()=>{
    const up=v(0,1,0), origin=held.getWorldPosition(v());
    const axis=held.localToWorld(v(0,1,0)).sub(origin).normalize();
    const transverseUp=up.clone().projectOnPlane(axis).normalize();
    const winding=Math.sign(skin.matrixWorld.determinant());
    let best=Infinity, closest;
    for(const ids of faces){
      const tri=new T.Triangle(...ids.map(i=>skin.localToWorld(skin.getVertexPosition(i,v()))));
      // Nearest point on the finite palm facet to the shaft line. In its
      // transverse plane the line is the origin.
      const vertices=[tri.a,tri.b,tri.c].map(p=>p.clone().sub(origin).projectOnPlane(axis));
      const projected=new T.Triangle(...vertices), q=projected.closestPointToPoint(v(),v());
      const squared=q.lengthSq();if(squared>=best)continue;
      const n=tri.getNormal(v()).multiplyScalar(winding), inward=q.clone().negate().normalize();
      best=squared;closest={skinUp:round(n.dot(up)),towardShaft:round(n.dot(inward)),
        underside:round(inward.dot(transverseUp)),radiusMm:round(1000*Math.sqrt(squared))};
    }
    return closest;
  };
}
function makeProbe(model, a) {
  const held=model.getObjectByName('Held_Yari'), skin=model.getObjectByName('Body_Base');
  assert.ok(held && skin.isSkinnedMesh);
  const leftSurface=supportSurface(skin,held);
  const parts=['shaft','primary_wrap','forward_grip'].map(n=>held.getObjectByName(n));
  // Finite rings in authored prop space; includes wrap ends and is not an infinite cylinder.
  const rings=parts.map(p=>{
    const attr=p.geometry.attributes.position, byY=new Map();
    for(let i=0;i<attr.count;i++) {
      const k=attr.getY(i); byY.set(k,Math.max(byY.get(k)??0,Math.hypot(attr.getX(i),attr.getZ(i))));
    }
    return [...byY].sort((a,b)=>a[0]-b[0]);
  });
  const samples=sides.map(s=>handSamples(skin,s));
  const blade=held.getObjectByName('steel_leaf'); blade.geometry.computeBoundingBox();
  const at=n=>model.getObjectByName(n).getWorldPosition(v());
  function measure(side,indices,mmScale,inv) {
    const p=v(), minGap={}, near={}; let depth=0;
    for(const [i,d] of indices) {
      skin.getVertexPosition(i,p).applyMatrix4(inv);
      let radius=0;
      for(const rows of rings)for(let k=1;k<rows.length;k++) {
        const [y0,r0]=rows[k-1],[y1,r1]=rows[k];
        if(p.y>=y0 && p.y<=y1)radius=Math.max(radius,T.MathUtils.lerp(r0,r1,(p.y-y0)/(y1-y0)));
      }
      if(!radius)continue;
      const gap=(Math.hypot(p.x,p.z)-radius)*mmScale;
      minGap[d]=Math.min(minGap[d]??Infinity,gap);depth=Math.max(depth,-gap);
      if(gap>=-2 && gap<=4)near[d]=(near[d]??0)+1;
    }
    const hand=at(side+'Hand'), palm=held.worldToLocal(hand.lerp(at(side+'HandMiddle1'),.76));
    // Sum the two interior joint deflections on each real finger; rotation-invariant.
    const bends=Object.fromEntries(digits.map(d=>{
      const q=[1,2,3,4].map(i=>at(side+'Hand'+d+i));
      const s=q.slice(1).map((p,i)=>p.clone().sub(q[i]));
      return [d,round(T.MathUtils.radToDeg(s[0].angleTo(s[1])+s[1].angleTo(s[2])))];
    }));
    return {palm:palm.toArray().map(round),radialMm:round(Math.hypot(palm.x,palm.z)*mmScale),
      depthMm:round(depth),near,minGapMm:Object.fromEntries(Object.entries(minGap).map(([d,x])=>[d,round(x)])),bends};
  }
  return {held, snapshot() {
    model.parent.updateMatrixWorld(true); // Includes SkinnedMesh.updateMatrixWorld bind refresh.
    const mmScale=1000*held.localToWorld(v(1,0,0)).distanceTo(held.getWorldPosition(v()));
    const dir=held.localToWorld(v(0,1,0)).sub(held.getWorldPosition(v())).normalize();
    const tip=blade.localToWorld(v(0,blade.geometry.boundingBox.max.y,0));
    const inv=held.matrixWorld.clone().invert().multiply(skin.matrixWorld);
    return {pf:a.game.pf,mf:a.mf,state:a.state,visible:held.visible,forward:round(dir.x*a.facing),rise:round(dir.y),
      leftSurface:leftSurface(),guideQ:model.getObjectByName('LeftHand').getWorldQuaternion(new T.Quaternion()).toArray(),rightArm:rightArmAngles(model),tipForward:round((tip.x-a.x)*a.facing),...Object.fromEntries(sides.map((s,i)=>[s,measure(s,samples[i],mmScale,inv)]))};
  }};
}

// Fixed input replay. Only the initial separation/facing and RNG at the disarm boundary are fixtures.
async function replay(face) {
  const scene=new T.Scene(), input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p][b];},rumble(){}}, hits=[];
  const fx=new Proxy({scene,unitPlane:new T.PlaneGeometry(1,1),projectileMesh:FX.prototype.projectileMesh,dressProjectile:FX.prototype.dressProjectile}, {get:(o,k)=>o[k]??noop[k]});
  const m=new Match({p1:def,p2:opponent,arena:'kakita_garden',training:true,cpu:{}}, {scene,visuals,camera:new T.PerspectiveCamera(),input,audio:noop,hud:noop,fx,events:(type,data)=>{if(type==='hit')hits.push([data.move,data.dmg]);}});
  const [a,b]=m.f, {held,snapshot}=makeProbe(m.sprites[0].model,a), marks={}, sim=[], flight=[];
  const fw=face===1?'right':'left', back=face===1?'left':'right';
  function tick(raw={},other={}) {
    input.prev=input.cur;input.cur={1:raw,2:other};m.step();
    const proj=m.projectiles.find(p=>p.owner===a);
    assert.equal(held.visible,!a.disarmed&&!proj,`held lifecycle pf${m.pf} mf${a.mf}`);
    sim.push([m.pf,m.hitstop,...m.f.map(f=>[f.state,f.mf,f.sf,round(f.hp),round(f.x*face),round(f.z),f.disarmed,Object.values(f.hurtbox()??{}).map(round)]),
      a.move?.name??null,a.isActive(),a.move?.reach&&a.move?.y?Object.values(a.hitbox()).map(round):null,
      proj?[proj.kind,proj.dmg,proj.life,round(proj.x*face),round(proj.y),round(proj.vx*face)]:null]);
    return proj;
  }
  const mark=key=>marks[key]=snapshot();
  const inWindow=[];
  function reset(half) {
    m.startRound();a.x=-face*half;b.x=face*half;a.facing=face;b.facing=-face;
    for(let i=0;m.pf<130 && i<180;i++){tick();if(i===0 && !marks.opening)mark('opening');} assert.equal(m.pf,130); assert.equal(a.facing,face);assert.equal(a.state,'idle');
  }
  try {
    // File reads are synchronous; flush the manifest -> native clip -> binding promise chain.
    await new Promise(setImmediate);
    reset(.405);mark('guard');
    reset(.37);tick({[back]:true},{C:true});
    for(let i=0;i<40 && a.state!=='blockstun';i++)tick({[back]:true});
    assert.equal(a.state,'blockstun');mark('block');
    for(const [name,key] of [['light','A'],['medium','B'],['heavy','C']]) {
      reset(.405);tick({[key]:true}); assert.equal(a.move?.name,name);
      for(let i=0;i<100 && a.move;i++) {
        tick();
        if(a.move && a.mf>=a.move.startup+1 && a.mf<=a.move.startup+a.move.active) {
          const id=`${name}@${a.mf}`;if(!marks[id]){mark(id);inWindow.push(id);}
          marks[name]??=marks[id];
        }
      }
      assert.equal(a.state,'idle');assert.ok(marks[name]);
      for(let i=0;i<15;i++)tick();mark(name+'-return');
    }
    reset(1.42);tick({down:true});tick({down:true,[fw]:true});tick({[fw]:true,A:true});
    assert.equal(a.move?.name,'spearthrow');mark('throw@0');let previous=null;
    for(let i=0;i<80;i++) {
      const p=tick();
      if(a.move && a.mf<14 && !marks[`throw@${a.mf}`])mark(`throw@${a.mf}`);
      if(a.move && a.mf===13 && !marks.windup)mark('windup');
      if(marks.return){const dt=m.pf-marks.return.pf;if(dt>0 && dt<=8 && !marks[`return+${dt}`])mark(`return+${dt}`);}
      if(p){
        if(!previous){assert.equal(a.mf,14);mark('release');}
        assert.equal(p.returnWeapon,true);assert.equal(p.kind,'spear');assert.ok(p.mesh.parent===scene && p.mesh.visible);
        assert.ok(p.mesh.getObjectByProperty('isMesh',true));
        assert.ok(Math.abs(p.vx*face-11/60)<1e-9);assert.equal(p.dmg,95);
        assert.ok(Math.abs(p.mesh.position.x-p.x)<1e-9);flight.push(a.mf);
      }else if(previous){assert.equal(previous.mesh.parent,null);mark('return');}
      previous=p;
    }
    assert.ok(flight.length>1 && marks.return);mark('throw-settled');
    reset(.9);const rand=Math.random;try{Math.random=()=>.28;m.disarm(a);}finally{Math.random=rand;}
    const drop=a.weaponDrop;assert.ok(drop.mesh.userData.liveWeapon);
    assert.equal(drop.mesh.getObjectByName('shaft').geometry,held.getObjectByName('shaft').geometry);
    tick();mark('disarmed');assert.equal(a.disarmed,true);
    for(let i=0;i<150 && a.disarmed;i++)tick({[back]:true});
    assert.equal(a.disarmed,false);assert.equal(a.weaponDrop,null);assert.equal(drop.mesh.parent,null);assert.equal(m.drops.length,0);
    mark('pickup');for(let i=1;i<=20;i++){tick();if(i<=8)mark(`pickup+${i}`);}mark('pickup-settled');
    // Stable repeated poses at a fixed simulation time, not another frame of grip blending.
    m.render();const repeat=snapshot();m.render();assert.deepEqual(snapshot(),repeat);
    return {marks,inWindow,hits,flight,simHash:hash(JSON.stringify(sim))};
  } finally {m.dispose();}
}

// Each digest came from byte-verified pre-change loader 632fcaee. Includes every
// simulation tick (even hitstop), both actors, the attack box and projectile path.
const simPins={1:'33530a210d0459512ba8b65f30e6ec0fe8b53c749a74afc1e03d9d6035a2c2a7',
  '-1':'2654cb998af86e99b61057891bbc73451edd08eba497850dc43163616724452c'};
for(const face of [1,-1])test(`Natsuko live yari (${face})`,async t=>{
  const data=await replay(face), {marks,hits,simHash,flight,inWindow}=data;
  if(process.env.NATSUKO_TRACE)console.log('NATSUKO_JSON '+JSON.stringify({face,...data,pins,modulePins,checkout}));
  await t.test('stock timing, reach, damage, projectile flight and pickup',()=>{
    assert.deepEqual(hits,[['light',43],['medium',76],['heavy',162],['spear',95]]);
    assert.deepEqual(flight,[14,15,16,17,18,19,20,21]);
    assert.deepEqual(inWindow,['light@7','light@8','light@9','medium@11','medium@12','medium@13','medium@14',
      'heavy@18','heavy@19','heavy@20','heavy@21','heavy@22']);
    assert.equal(simHash,simPins[face]);
  });
  await t.test('right forearm: guard and each visible throw frame including mf9',()=>{
    // Project review bands, not anatomical maxima. Never silently pass an
    // unscored straight elbow, or move the missing forearm roll into the wrist.
    const errors=[];
    for(const key of ['throw@9',...Array.from({length:14},(_,i)=>`throw@${i}`).filter(k=>k!=='throw@9'),'guard']){
      const {elbow,forearm,wristRoll,wristBend}=marks[key].rightArm;
      if(!(elbow>=20 && elbow<=155 && forearm>=-90 && forearm<=80 && Math.abs(wristRoll)<=20 && wristBend<=35))
        errors.push(`${key}: forearm ${forearm}°, elbow ${elbow}°, wrist bend ${wristBend}° / roll ${wristRoll}°`);
    }
    assert.equal(errors.length,0,errors.join('\n'));
  });
  await t.test('left palmar skin faces up into the shaft in held poses',()=>{
    for(const name of ['block',...inWindow,'return+8']){
      const h=marks[name].leftSurface;
      assert.ok(h && h.radiusMm>0 && h.radiusMm<=20 && h.skinUp>.45 && h.towardShaft>.40 && h.underside>.45,
        `${name}: closest weighted palmar facet ${JSON.stringify(h)}`);
    }
  });
  await t.test('guide turns through release and recapture without a one-frame flip',()=>{
    for(const keys of [Array.from({length:5},(_,i)=>`throw@${i}`),
      ...['return','pickup'].map(n=>Array.from({length:4},(_,i)=>`${n}+${i+4}`))]){
      for(let i=1;i<keys.length;i++){
        const q=k=>new T.Quaternion().fromArray(marks[k].guideQ);
        const degrees=T.MathUtils.radToDeg(q(keys[i-1]).angleTo(q(keys[i])));
        assert.ok(degrees<=75,`${keys[i-1]} to ${keys[i]}: guide rotated ${degrees}° in one frame`);
      }
    }
  });
  await t.test('silhouette: guard, forward thrust at active frames, recovery',()=>{
    assert.ok(marks.guard.rise>.61 && marks.guard.rise<.84 && marks.guard.forward>.5 && marks.guard.Left.radialMm>120,'stationary carry must be diagonal and one-handed');
    for(const name of inWindow){
      const p=marks[name];
      assert.ok(p.forward>.65 && p.tipForward>marks.guard.tipForward+.06,
        `${name}: shaft forward=${p.forward}; fighter-relative tip ${p.tipForward} m vs guard ${marks.guard.tipForward} m`);
    }
    for(const name of ['light-return','medium-return','heavy-return','throw-settled','pickup-settled']){
      assert.ok(Math.abs(marks[name].tipForward-marks.guard.tipForward)<.25,`${name}: did not retract into guard`);
    }
  });
  await t.test('throw releases the guide hand before launch; both hands unclose in flight',()=>{
    const {block:guard,windup,release}=marks;
    assert.equal(windup.mf,13);assert.equal(release.mf,14);assert.ok(windup.visible&&!release.visible);
    assert.ok(windup.forward>.5 && windup.Left.radialMm>45 && windup.Right.radialMm<65,
      `mf13 forward=${windup.forward}, guide/primary radii=${windup.Left.radialMm}/${windup.Right.radialMm} mm`);
    for(const s of sides){
      const unclosed=digits.slice(1).filter(d=>guard[s].bends[d]-release[s].bends[d]>8);
      assert.ok(unclosed.length>=2,`${s}: fewer than two fingers unclosed between guard and actual spawn`);
    }
    for(const name of ['return','pickup']){
      for(let i=0;i<=8;i++){
        const p=marks[i?`${name}+${i}`:name];
        assert.ok(p?.visible && p.Right.radialMm<65 && digits.some(d=>p.Right.near[d]) && p.Right.depthMm<=2,
          `${name}+${i}: missing/penetrating primary contact during regrip`);
      }
    }
  });
  for(const [phase,names] of Object.entries({guard:['opening','guard','block'],thrust:inWindow,
    regrip:['light-return','medium-return','heavy-return','return+8','throw-settled','pickup+8','pickup-settled']})){
    for(const s of sides)await t.test(`${phase}: ${s} hand surface and fingers`,()=>{
      // Archive convention: >2 mm inside the finite radial envelope is deep;
      // [-2,+4] mm is near-surface. Require opposing digits, not a lone palm pivot.
      const errors=[];
      for(const name of names){
        const p=marks[name],h=p[s],near=digits.filter(d=>h.near[d]);
        // Opening, stationary recovery and pickup now intentionally leave the left hand free.
        if(s==='Left' && !['block','return+8',...inWindow].includes(name)){
          if(!p.visible || h.radialMm<120 || digits.some(d=>h.near[d]))errors.push(`${name}: free hand on shaft`);
          continue;
        }
        if(!p.visible || h.radialMm>65 || !h.near.Palm || !h.near.Thumb || near.length<3 || h.depthMm>2 ||
          (s==='Left' && h.palm[1]-p.Right.palm[1]<.12)){
          errors.push(`${name} pf${p.pf} mf${p.mf}: radial ${h.radialMm} mm, `+
            `surface digits [${near}], max depth ${h.depthMm} mm, station ${h.palm[1]}`);
        }
      }
      assert.equal(errors.length,0,errors.join('\n'));
    });
  }
});
