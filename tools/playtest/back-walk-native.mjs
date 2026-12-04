// CPU-only physical Input -> CommandReader -> Match.step/render -> installed native skin.
import assert from 'node:assert/strict';
import {after,test} from 'node:test';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {freemem} from 'node:os';
import {registerHooks} from 'node:module';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
// Optional BACK_WALK_CONTROL: old-gait absolute JSON receipt from the same pack.
// BACK_WALK_RECEIPT writes cases/hashes outside the checkout; BACK_WALK_PUBLIC=1 denies private files.
const receipt=process.env.BACK_WALK_RECEIPT,pins={},cases=[];
const pin=(url,bytes)=>{if(receipt && url.startsWith(repo.href))pins[decodeURIComponent(url.slice(repo.href.length))]=createHash('sha256').update(bytes).digest('hex');};
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c),
  load(url,ctx,next){const result=next(url,ctx);if(result.source!=null)pin(url,result.source);return result;}});
after(()=>{if(receipt){
  const rel=path.relative(fileURLToPath(repo),path.resolve(receipt));
  assert.ok(rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'keep QA receipts outside the checkout');
  writeFileSync(receipt,JSON.stringify({pack:denied?'missing':'installed',pins,cases}));
}});
const T=await import(three),RequestBase=globalThis.Request,fetchBlob=globalThis.fetch;
let denied=0;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends RequestBase{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},
  ProgressEvent:class{},createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.BACK_WALK_PUBLIC==='1' && url.pathname.includes('/local-motions-pack/')){denied++;return new Response(null,{status:404});}
    try{const bytes=readFileSync(url);pin(url.href,bytes);return new Response(bytes);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{ROSTER}=await import('../../js/roster.js');
const {Input,DEFAULT_KEYS}=await import('../../js/input.js'),{STAGE_HALF}=await import('../../js/fighter.js');
const {loadFighters}=await import('../../js/live-fighter.js');
const noop=new Proxy({}, {get:()=>()=>0});
Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null}});
// Each Match receives its own physical-key event stream; no web page or socket.
const sides=['Left','Right'];
function bout(def,view,face,disarmed){
  const listeners=new Map();globalThis.addEventListener=(name,fn)=>listeners.set(name,fn);
  const input=new Input();input.pads=()=>[];
  const m=new Match({p1:def,p2:def,rounds:1,timer:0,cpu:{}},{input,scene:new T.Scene(),
    visuals:{views:[view,view],dispose(){}},camera:new T.PerspectiveCamera(),hud:noop,audio:noop,fx:noop});
  const [a,b]=m.f; m.phase='fight'; for(const f of m.f){f.toNeutral();f.emoteCue=null;}
  a.x=0;b.x=2*face;a.facing=face;b.facing=-face;a.disarmed=disarmed;
  const v=m.sprites[0],at=name=>v.model.getObjectByName(name).getWorldPosition(new T.Vector3());
  const back=face===1?'left':'right',forward=face===1?'right':'left';let held=new Set();
  function tick(...keys){const next=new Set(keys.map(k=>DEFAULT_KEYS[1][k][0]));
    const event=(name,code)=>listeners.get(name)({code,repeat:false,preventDefault(){}});
    for(const k of held)if(!next.has(k))event('keyup',k);for(const k of next)if(!held.has(k))event('keydown',k);
    held=next;input.poll();m.step();}
  return {m,a,b,v,at,back,forward,tick};
}
// Parent-relative upper rotations remove permitted lower-body/root travel. Record the
// mounted shaft separately: a correct wrist alone cannot establish the prop heading.
const upperNames=['Spine','Spine1','Spine2','Neck','Head',...sides.flatMap(k=>['Shoulder','Arm','ForeArm','Hand'].map(n=>k+n))];
function upperProbe(v){
 const bones=upperNames.map(k=>v.model.getObjectByName(k)),shaft=v.model.getObjectByName('Held_Yari')?.getObjectByName('shaft');
 return ()=>({q:bones.map(b=>b?.quaternion.toArray()??null),shaft:shaft?shaft.localToWorld(new T.Vector3(0,1,0)).sub(shaft.localToWorld(new T.Vector3())).normalize().toArray():null});
}
const {localMotions}=await import('../../js/anim/local-motions.js');
const publicPack=process.env.BACK_WALK_PUBLIC==='1';
const reference=process.env.BACK_WALK_CONTROL?JSON.parse(readFileSync(process.env.BACK_WALK_CONTROL,'utf8')):null;
const V=()=>new T.Vector3(), planar=(a,b)=>Math.hypot(a.x-b.x,a.z-b.z);
// Independent of runtime sole bins. Use the entire mesh surface below each anatomical
// ankle in bind space, including blended calf weights. Track the SAME material vertex
// across a plant, not the x/z of a different lowest point each tick.
function instrument({v,at,a}){
 const mesh=v.model.getObjectByName('Body_Base');assert.ok(mesh.isSkinnedMesh);
 const {bones,boneInverses}=mesh.skeleton,{position,skinIndex,skinWeight}=mesh.geometry.attributes;
 const bindInv=mesh.bindMatrix.clone().invert(),bind=bones.map((b,i)=>V().setFromMatrixPosition(boneInverses[i].clone().invert()).applyMatrix4(bindInv));
 const index=bones.map(b=>sides.findIndex(side=>b.name.startsWith(side))), ankle=sides.map(side=>bind[bones.findIndex(b=>b.name===side+'Foot')]);
 const ids=[[],[]];for(let i=0;i<position.count;i++){
   let vote=0;for(let j=0;j<4;j++) {const side=index[skinIndex.getComponent(i,j)];if(side>=0)vote+=(side===1?1:-1)*skinWeight.getComponent(i,j);}
   const side=vote>0?1:0;if(vote && position.getY(i)<=ankle[side].y)ids[side].push(i);
 }
 assert.ok(ids.every(x=>x.length));const pos=(i,pt)=>mesh.getVertexPosition(i,pt).applyMatrix4(mesh.matrixWorld);
 const q=V();function sample(prev){v.root.updateMatrixWorld(true);
   const foot=sides.map(side=>at(side+'Foot')),toe=sides.map(side=>at(side+'ToeBase'));
   const patches=[new Map(),new Map()],xz=new Float64Array(position.count*2);
   const sole=ids.map((verts,k)=>{let idx=-1,y=Infinity;for(const i of verts){pos(i,q);xz[2*i]=q.x;xz[2*i+1]=q.z;if(q.y<y){y=q.y;idx=i;}
       if(Math.abs(q.y-a.y)<=.001)patches[k].set(i,q.clone());}return {idx,p:pos(idx,V())};});
   const material=sole.map((s,k)=>{let best=Infinity,vertex=null,count=0;
     // Contact may transfer between adjacent vertices without either foot skidding.
     // Test each currently grounded vertex against its own previous world position;
     // record how many were also on the floor on the previous tick.
     if(prev)for(const [i,w] of patches[k]){if(prev.patches[k].has(i))count++;
       const d=Math.hypot(w.x-prev.xz[2*i],w.z-prev.xz[2*i+1]);if(d<best){best=d;vertex=i;}}
     return {best,vertex,count};});
   const skinDrift=prev?.sole.map(s=>planar(s.p,pos(s.idx,q)))??[0,0];
   return {foot,toe,sole,patches,xz,material,skinDrift,x:a.x,z:a.z,state:a.state,facing:a.facing,root:v.root.position.clone(),
     across:at('LeftUpLeg').sub(at('RightUpLeg')).setY(0),shoulders:at('LeftArm').sub(at('RightArm')).setY(0)};
 }
 return sample;
}
const r6=x=>Number.isFinite(x)?+x.toFixed(6):null;
function velocity(p,q,i){return Math.max(planar(p.foot[i],q.foot[i]),planar(p.toe[i],q.toe[i]),q.material[i].best);}
function replay(def,view,face,disarmed,session){
 const {m,a,v,tick,back,forward}=session, sample=instrument(session), upperAt=upperProbe(v),h=view.height;
 // Same locked-foot tolerance as the shipped depth shuffle, same 1mm skin-floor
 // tolerance as native grounded evasion. Never calibrate these to a failed backwalk.
 const plant=.001*h,floor=.001,eps=1e-6,issues={},stats={};
 const note=(id,ok,t,details)=>{if(!ok && !issues[id])issues[id]={t,...details};};
 const marks=(key,value,t)=>{if(Number.isFinite(value)&&(!stats[key]||value>stats[key].value))stats[key]={value:r6(value),t};};
 for(let i=0;i<24;i++)tick();
 const ref=reference?.cases.find(c=>c.id===def.id&&c.face===face&&c.disarmed===disarmed);
 if(reference){assert.equal(reference.pack,publicPack?'missing':'installed');assert.equal(ref?.upper.length,48);}
 const idle=sample();let p=idle;const step=(...keys)=>{tick(...keys);const q=sample(p);p=q;return q;};
 const leadOf=q=>(q.foot[0].x-q.foot[1].x)*(session.b.x-a.x)>0?0:1;
 const lead=leadOf(p),rear=1-lead,upper=[];
 const feetDiff=(s,q,i)=>Math.max(s.foot[i].distanceTo(q.foot[i]),s.toe[i].distanceTo(q.toe[i]));
 if(def.id==='natsuko')assert.equal(v.model.getObjectByName('Held_Yari').visible,!disarmed,'spear visibility');
 assert.equal(a.disarmed,disarmed);let maxSwing=0;const initialAxis=p.across.clone().normalize(),runs=[];
 const checkWalk=(start,n,phase,swingFirst,axis='x',sign=-face)=>{
   const support=1-swingFirst,pattern=[],begin=start[axis],stride=def.stats.walk*.78/60;
   let lifted=false,entryDrift=0,open=0,gather=0;
   const trackSwing=[];
   for(let j=0;j<n;j++){
     const prev=p,q=axis==='z'?step(back,sign>0?'depthNear':'depthAway'):step(back),t=`${phase}:${j+1}`;
     const drift=sides.map((_,i)=>velocity(prev,q,i)),ground=q.sole.map(s=>s.p.y-a.y);
     const stable=drift.map((d,i)=>d<=plant && Math.abs(ground[i])<=floor);
     // Score swing order independently: a bad skin plant is a support failure,
     // not evidence that the *other* anatomical leg swung first.
     const strideMotion=sides.map((_,i)=>(q.foot[i][axis]-prev.foot[i][axis])*sign);
     const swinging=strideMotion.map((d,i)=>d>plant && ground[i]>floor);
     const moving=swinging[0]!==swinging[1]?(swinging[0]?0:1):null;
     if(receipt && phase==='back')trackSwing.push({t:j+1,ankle:q.foot.map(v=>v.toArray().map(r6)),toe:q.toe.map(v=>v.toArray().map(r6)),root:[r6(q.x),r6(q.z)],floorY:ground.map(r6),contactDrift:q.material.map(c=>r6(c.best))});
     // A step has direction and a lifting sole, not merely a wobbling contact label.
     if(moving!==null && ground[moving]>floor && (q.foot[moving][axis]-prev.foot[moving][axis])*sign>eps){
       if(pattern.at(-1)!==moving)pattern.push(moving);if(moving===swingFirst)lifted=true;
     }
     if(!lifted || (pattern.length===1 && moving===swingFirst)){
       entryDrift=Math.max(entryDrift,planar(start.foot[support],q.foot[support]),planar(start.toe[support],q.toe[support]));
       note(phase+'-opening-plant',entryDrift<=plant,t,{support:sides[support],drift:r6(entryDrift),root:r6(q[axis]-begin)});
     }
     const width=(q.foot[swingFirst][axis]-q.foot[support][axis])*sign,initial=(start.foot[swingFirst][axis]-start.foot[support][axis])*sign;
     open=Math.max(open,width-initial);gather=Math.max(gather,open-(width-initial));
     note(phase+'-support',stable.some(Boolean),t,{drift:drift.map(r6),ankle:sides.map((_,i)=>r6(planar(prev.foot[i],q.foot[i]))),toe:sides.map((_,i)=>r6(planar(prev.toe[i],q.toe[i]))),skin:q.skinDrift.map(r6),soleY:ground.map(r6),lowestVertices:prev.sole.map(s=>s.idx),floorContacts:q.material.map(s=>({mm:Number.isFinite(s.best)?r6(1000*s.best):null,vertex:s.vertex,count:s.count}))});
     note(phase+'-both-airborne',Math.min(...ground)<=floor,t,{soleY:ground.map(r6)});
     note(phase+'-floor',Math.abs(Math.min(...ground))<=floor,t,{soleY:ground.map(r6)});
     marks(phase+'-maxFloorError',Math.abs(Math.min(...ground)),t);marks(phase+'-maxBestWorldDrift',Math.min(...drift),t);
     note(phase+'-cross',width>0,t,{axis,width:r6(width)});
     note(phase+'-anatomical-lanes',q.foot[0].clone().sub(q.foot[1]).dot(q.across)>0,t,{});
     note(phase+'-facing',q.facing===face && q.across.dot(initialAxis)>0 && q.shoulders.dot(idle.shoulders)>0,t,{facing:q.facing});
     const expectedX=start.x-face*stride*(j+1)/(axis==='z'?Math.SQRT2:1);
     note(phase+'-root',q.state==='walk' && Math.abs(q.x-expectedX)<eps && planar(q.root,{x:q.x,z:q.z})<eps && a.y===0,t,{state:q.state,x:q.x,expectedX});
     if(axis==='z')note('diagonal-simulation',Math.abs(q.z-start.z-sign*(j+1)*def.stats.walk*.84/60/Math.SQRT2)<eps,t,{z:q.z});
     for(let i=0;i<2;i++)maxSwing=Math.max(maxSwing,feetDiff(prev,q,i));
     if(phase==='back')upper.push(upperAt());
     if(phase==='back' && ref){const got=upper.at(-1),old=ref.upper[j];let max=0,bone;
       for(let i=0;i<upperNames.length;i++){if(!old.q[i]||!got.q[i]){assert.deepEqual(got.q[i],old.q[i]);continue;}
         const angle=new T.Quaternion(...got.q[i]).normalize().angleTo(new T.Quaternion(...old.q[i]).normalize());if(upperNames[i]==='Neck'){marks('opponentGazeNeckDeltaRad',angle,t);continue;}
         if(angle>max){max=angle;bone=upperNames[i];}}
       marks('upperLocalDeltaRad',max,t);note('upper-pose-changed',max<=eps,t,{bone,radians:r6(max)});
       if(old.shaft&&!disarmed){const angle=V().fromArray(old.shaft).angleTo(V().fromArray(got.shaft));marks('spearHeadingDeltaRad',angle,t);note('spear-heading',angle<=eps,t,{radians:r6(angle)});}
     }
   }
   // The opening foot must lead; each foot then gets its turn to support and lift.
   note(phase+'-order',pattern.length>=3 && pattern[0]===swingFirst,phase,{first:sides[swingFirst],observed:pattern.map(i=>sides[i])});
   note(phase+'-gather',open>plant && gather>plant,phase,{open:r6(open),gather:r6(gather)});
   runs.push({phase,first:sides[swingFirst],observed:pattern.map(i=>sides[i]),open:r6(open),gather:r6(gather),simTravel:r6(p[axis]-begin),entryDrift:r6(entryDrift),...(trackSwing.length?{trace:trackSwing}:{})});
 };
 checkWalk(p,48,'back',rear);
 if(def.id==='natsuko'&&!disarmed){const pitch=upper.map(u=>T.MathUtils.radToDeg(Math.asin(u.shaft[1])));
   // The existing Hiruma GIF acceptance uses these particular angles for this spear only.
   const dip=pitch.findIndex((v,i)=>v<3 && pitch.slice(0,i).some(a=>a>38));
   note('spear-carry',upper.every(u=>u.shaft[0]*face>0)&&dip>=0&&pitch.slice(dip+1).some(v=>v>38),'back',{range:[Math.min(...pitch),Math.max(...pitch)]});}

 // Repeated presentation with no simulation step (pause) and actual Match hitstop path.
 const frozen=p, pf=m.pf, sf=a.sf;
 for(const label of ['pause','hitstop']){if(label==='hitstop')m.hitstop=3;
   for(let i=0;i<3;i++){if(label==='pause'){m.render();p=sample(p);}else step(back);
     const d=Math.max(...sides.map((_,i)=>Math.max(feetDiff(frozen,p,i),p.skinDrift[i])));
     note(label,pf===m.pf&&a.sf===sf&&p.x===frozen.x&&d<=eps,i+1,{delta:r6(d)});}}
 // Release a moving stride, settle; compare a new held-Back press to the actual last idle.
 const stop=()=>{for(let i=0;i<45;i++){const prev=p;step();
   note('release-state',p.state==='idle',i+1,{state:p.state});if(i===0)note('release-pop',Math.max(...sides.map((_,k)=>feetDiff(prev,p,k)))<=maxSwing+plant,i+1,{step:r6(Math.max(...sides.map((_,k)=>feetDiff(prev,p,k)))),movingMax:r6(maxSwing)});
   if(i>37)note('release-settle',Math.abs(p.x-prev.x)<=plant && sides.every((_,k)=>feetDiff(prev,p,k)<=plant),i+1,{dx:r6(p.x-prev.x),foot:sides.map((_,k)=>r6(feetDiff(prev,p,k)))});
 }};stop();checkWalk(p,36,'restart',1-leadOf(p));
 const reversal=p;for(let i=0;i<36;i++){step(forward);if(!i){const d=Math.max(...sides.map((_,k)=>feetDiff(reversal,p,k)));note('reversal-pop',d<=maxSwing+plant,1,{d:r6(d),movingMax:r6(maxSwing)});}note('reversal-state',p.state==='walk' && a.vx*face>0,i+1,{state:p.state});}
 note('reversal-travel',sides.every((_,i)=>(p.foot[i].x-reversal.foot[i].x)*face>0),'forward:36',{});stop();
 // Diagonal back still opens on the near/far side, including its actual lower-body playback.
 for(const zsign of [face,-face]){const depthFirst=(p.foot[0].z-p.foot[1].z)*zsign>0?0:1;
   checkWalk(p,32,zsign>0?'diagonal-near':'diagonal-far',depthFirst,'z',zsign);stop();}
 // Approach the real stage wall under held input; no teleport or fake blocked velocity.
 let count=0;while(Math.abs(a.x+face*STAGE_HALF)>eps && count++<Math.ceil(2*STAGE_HALF/(def.stats.walk*.78/60))+2)tick(back);p=sample();
 note('wall-arrival',Math.abs(a.x+face*STAGE_HALF)<eps,'wall',{x:a.x});
 for(let i=0;i<40;i++){const prev=p;step(back);if(i>=32){const d=Math.max(...sides.map((_,k)=>feetDiff(prev,p,k)));
   note('wall-settle',p.state==='walk'&&p.x===prev.x&&d<=plant && p.sole.every((s,k)=>Math.abs(s.p.y)<=Math.max(0,idle.sole[k].p.y)+floor),i+1,{footStep:r6(d),soleY:p.sole.map(s=>r6(s.p.y))});}}
 // Release long enough to clear the tap window. Verify physically distinct action edges.
 stop();for(let i=0;i<60;i++)tick(forward);for(let i=0;i<24;i++)tick();p=sample();
 step(back);step();const beforeHop=p;step(back);note('double-tap',p.state==='backstep'&&a.y>0&&(p.x-beforeHop.x)*face<0,'edge',{state:p.state,y:a.y});
 for(let i=0;i<45;i++)tick();p=sample();const beforeRoll=p;step(back,'evade');
 note('evade-back',p.state==='roll'&&a.evadeDir===-1,'edge',{state:p.state,dir:a.evadeDir});
 let inverted=false;for(let i=0;i<120 && a.state==='roll';i++){if(session.at('Head').y<session.at('Hips').y)inverted=true;tick();}
 note('roll-travel',a.state!=='roll'&&inverted&&(a.x-beforeRoll.x)*face<0,'exit',{inverted,dx:r6(a.x-beforeRoll.x)});
 return {id:def.id,face,disarmed,lead:sides[lead],rear:sides[rear],upper,idleSoleY:idle.sole.map(s=>r6(s.p.y)),runs,stats,issues};
}

for(const def of ROSTER)test(def.id+' physical backwalk',async t=>{
 assert.ok(freemem()>8.5*2**30,'RAM reserve before loading fighter');const pack=await loadFighters([def]);
 try{const manifest=await localMotions();assert.equal(manifest.length>0,!publicPack,'wrong motion pack');if(publicPack)assert.ok(denied>0);
   for(const face of [1,-1])for(const disarmed of [false,true])await t.test(`facing ${face} ${disarmed?'disarmed':'stock'}`,async()=>{
     const session=bout(def,pack.views[0],face,disarmed);
     try{await new Promise(setImmediate);const row=replay(def,pack.views[0],face,disarmed,session);cases.push(row);
       assert.deepEqual(Object.keys(row.issues),[],JSON.stringify(row.issues));
     }finally{session.m.dispose();}
   });
 }finally{pack.dispose();}
});
