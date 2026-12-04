// CPU Match replay; YAS_CAP_BEFORE=1 suppresses only the cap for a repeatable red.
// YAS_CAP_PUBLIC=1 exercises the no-private-motion fallback.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { readFileSync } from 'node:fs';
import { freemem } from 'node:os';
import { createHash } from 'node:crypto';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){
  const m=next(u,c); if(process.env.YAS_CAP_BEFORE && u===new URL('js/game.js',repo).href)
    return {...m,source:String(m.source).replace('applyYasurugiChestCap(this);','')};
  if(process.env.YAS_CAP_NECK_BEFORE&&u.endsWith('/yasurugi-chest-cap.js'))return {...m,source:String(m.source).replace('    limitNeck();','')};return m;
}});
const T=await import(three), nativeFetch=fetch, Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},
  Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return nativeFetch(req);
    assert.ok(u.href.startsWith(repo.href));if(process.env.YAS_CAP_PUBLIC&&u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const noop=new Proxy({},{get:()=>()=>0}),v=()=>new T.Vector3();
const defs=[BY_ID.yasurugi,BY_ID.sachiko],assets=await loadFighters(defs);
assert.equal(createHash('sha256').update(readFileSync(new URL('art/True3d/yasurugi/yasurugi_base.glb',repo))).digest('hex'),'2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf');
// Independently select left/center/right, back/front material stations in
// normalized bind space, using the same anatomical bands as yasurugi-rib-skin.
function stations(mesh){const g=mesh.geometry,p=g.attributes.position,lo=g.boundingBox.min.y,h=g.boundingBox.max.y-lo;
 const pairs=[];for(const x of [-.06,0,.06])for(const sign of [-1,1]){const ids=[];for(const y of [.565,.694]){
   let best=-Infinity,id;for(let i=0;i<p.count;i++)if(Math.abs(p.getX(i)/h+.0066-x)<.017 && Math.abs((p.getY(i)-lo)/h-y)<.008 && sign*p.getZ(i)>best){id=i;best=sign*p.getZ(i);}assert.notEqual(id,undefined);ids.push(id);}pairs.push(ids);}return pairs;}
const {restoreYasurugiChestCap:restore,applyYasurugiChestCap:apply}=await import('../../js/anim/yasurugi-chest-cap.js');
let seed=12345;Math.random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/2**32);
const before=!!process.env.YAS_CAP_BEFORE,stats={};let frames=0,controlMax=0;
for(const slot of [0,1])for(const win of [false,true]){
 const ds=slot?[...defs].reverse():defs, views=slot?[...assets.views].reverse():assets.views;
 const input={cur:{1:{},2:{}},prev:{},pressed(p,k){return !!this.cur[p][k]&&!this.prev[p]?.[k];},rumble(){}};
 const m=new Match({p1:ds[0],p2:ds[1],cpu:{},rounds:1,timer:0},{visuals:{views,dispose(){}},input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try{for(let i=0;i<6;i++)await new Promise(setImmediate);
 const s=m.sprites[slot],a=m.f[slot],b=m.f[1-slot],get=n=>s.model.getObjectByName(n),mesh=get('Body_Base'),hip=get('Hips'),abd=get('Spine'),ch=get('Spine2'),mid=get('Spine1'),sk=mesh.skeleton,pairs=stations(mesh);
 const bi=n=>sk.boneInverses[sk.bones.indexOf(n)],bind=n=>v().setFromMatrixPosition(bi(n).clone().invert()).applyMatrix4(bi(hip)),base=i=>v().fromBufferAttribute(mesh.geometry.attributes.position,i).applyMatrix4(mesh.bindMatrix).applyMatrix4(bi(hip)),
   rest=[bind(ch).y-bind(abd).y,bind(ch).y-bind(mid).y,...pairs.map(([l,h])=>base(h).y-base(l).y)],
   height=n=>hip.worldToLocal(n.getWorldPosition(v())).y,skin=i=>hip.worldToLocal(mesh.localToWorld(mesh.getVertexPosition(i,v()))).y;
 const neck=get('Neck'),head=get('Head');
 const frame=(n,p)=>p.worldToLocal(n.getWorldPosition(v())).y, restFrame=(n,p)=>v().setFromMatrixPosition(bi(n).clone().invert()).applyMatrix4(bi(p)).y;
 const neckPairs=[[8630,8535],[455,2395],[8535,8603],[2395,5608],[8630,8603],[455,5608]];
 const surfaceFrame=(i,rest)=>rest?v().fromBufferAttribute(mesh.geometry.attributes.position,i).applyMatrix4(mesh.bindMatrix).applyMatrix4(bi(ch)).y:ch.worldToLocal(mesh.localToWorld(mesh.getVertexPosition(i,v()))).y;
 function neckGaps(rest){const ht=n=>rest?restFrame(n,ch):frame(n,ch);return [ht(neck)-ht(ch),ht(head)-ht(neck),ht(head)-ht(ch),...neckPairs.map(([l,h])=>surfaceFrame(h,rest)-surfaceFrame(l,rest))];}
 const neckNeutral=neckGaps(true);
 const other=m.sprites[1-slot],otherCore=other.model.getObjectByName('Body_Base').skeleton.bones;
 const controls=[s.root,hip,...['LeftFoot','RightFoot','LeftHand','RightHand','Held_Katana','Hip_Saya'].map(get),...otherCore];
 const faceMark=new T.Object3D();faceMark.position.set(.035,.09,.04);head.add(faceMark); // rigid face/helmet attachment
 const sim=()=>JSON.stringify([m.phase,m.pf,m.clock,m.hitstop,m.f.map(f=>[f.state,f.sf,f.hp,f.x,f.y,f.z,f.hurtbox(),f.isActive()?f.hitbox():null])]);
 function compareControls(){frames++;other.root.updateMatrixWorld(true);
   const watched=[...controls,neck,head,faceMark],snap=()=>watched.map(n=>n.matrixWorld.clone()),out=snap(),c=sim();
   restore(m);s.root.updateMatrixWorld(true);const raw=snap();
   const check=(a,b,i,rotationOnly)=>{for(let j=0;j<16;j++){if(rotationOnly&&j>=12&&j<=14)continue;
     const d=Math.abs(a.elements[j]-b.elements[j]);controlMax=Math.max(controlMax,d);assert.ok(d<1e-6,`${watched[i].name} matrix delta ${d}`);}};
   out.forEach((t,i)=>check(t,raw[i],i,i>=controls.length));
   const hair=out.at(-2).clone().invert().multiply(out.at(-1)),hair0=raw.at(-2).clone().invert().multiply(raw.at(-1));check(hair,hair0,watched.length-1,false);
   if(!before)apply(m);s.root.updateMatrixWorld(true);snap().forEach((t,i)=>check(t,out[i],i,false));assert.equal(sim(),c);
 }
 const phases=new Set(),states=new Set();let tick=0;
 function measure(){s.root.updateMatrixWorld(true);const gap=[height(ch)-height(abd),height(ch)-height(mid),...pairs.map(([l,h])=>skin(h)-skin(l))];
   phases.add(m.phase);states.add(a.state);const key=`${slot}/${m.phase}`;compareControls();
   const row=stats[key]??={peak:-Infinity,pivot:-Infinity,low:Infinity};gap.forEach((g,j)=>{const e=g-rest[j];assert.ok(Number.isFinite(e));if(j<2)row.pivot=Math.max(row.pivot,e);else if(e>row.peak){row.peak=e;row.at=[a.state,a.sf,pairs[j-2],g,rest[j]];}row.low=Math.min(row.low,e);});neckGaps(false).forEach((g,i)=>{const k=i<3?'neckPivot':'neckSkin',e=g-neckNeutral[i];row[k]=Math.max(row[k]??-Infinity,e);if(i<3){const mn=`minGap${i}`;row[mn]=Math.min(row[mn]??Infinity,g);}});}
 function step(own={},opp={}){input.prev=input.cur;input.cur={[slot+1]:own,[2-slot]:opp};m.step();measure();if(++tick%120===0)assert.ok(freemem()>8*2**30,'RAM floor');}
 while(m.phase==='intro')step();for(let i=0;i<32;i++)step();for(let i=0;i<18;i++)step({down:true});step({up:true});for(let i=0;i<64;i++)step();
 step({C:true});for(let i=0;i<70;i++)step();a.x=-a.facing*.4;b.x=-a.x;step({}, {B:true});for(let i=0;i<75;i++)step();
 // The actual state clock drives a posed sword target, an evasive inversion,
 // a disarmed guard and a depth change as well as the hit and jump above.
 const dir=slot?'left':'right';step({evade:true,[dir]:true});for(let i=0;i<42;i++)step();
 a.disarmed=true;for(let i=0;i<18;i++)step({depth:1});a.disarmed=false;
 for(const sp of [a.def.specials[0],a.def.specials[2],a.def.super]){a.startSpecial(sp,1,sp===a.def.super);for(let i=0;i<95;i++)step();}
 // Actual lethal fall for one role; actual timeout winner, quote and host hold for the other.
 if(!win){a.hp=0;m.ko(b,a,{launch:true});}else{b.hp=1;m.timeUp();}
 for(let i=0;!m.over&&i<650;i++)step();assert.ok(m.over);for(let i=0;i<8;i++){m.render();measure();}
 assert.deepEqual([...phases],['intro','fight','ko']);for(const name of ['idle','crouch','jump','attack','hitstun',win?'win':'ko'])assert.ok(states.has(name),`${name} missing: ${[...states]}`);
 // Independently force a signed boundary on the actual rig. A lowered input
 // is an exact no-op, including inverted and translated presentation roots.
 if(!before&&!process.env.YAS_CAP_NECK_BEFORE){for(const direction of [-1,1]){
   restore(m);for(const n of sk.bones){const ref=views[slot].body.getObjectByName(n.name);n.position.copy(ref.position);n.quaternion.copy(ref.quaternion);n.scale.copy(ref.scale);}
   s.root.rotation.z=slot?Math.PI:.37;s.root.position.set(4,6,-3);mid.position.y+=direction*.04;neck.position.y+=direction*.035;head.position.y+=direction*.025;
   s.root.updateMatrixWorld(true);const raw=neckGaps(false),beforeWaist=height(ch)-height(abd);apply(m);s.root.updateMatrixWorld(true);const capped=neckGaps(false),afterWaist=height(ch)-height(abd);
   if(direction<0){assert.ok(Math.abs(beforeWaist-afterWaist)<1e-6);raw.forEach((v,i)=>assert.ok(Math.abs(v-capped[i])<1e-6,'unwanted lift/compression below neutral'));}
   else{assert.ok(beforeWaist>rest[0]+.035&&raw[2]>neckNeutral[2]+.055);assert.ok(afterWaist<=rest[0]+1e-6);capped.forEach((g,i)=>assert.ok(g<neckNeutral[i]+1e-6));}
 }}
 }finally{m.dispose();}}
assets.dispose();console.log(`Matched ${frames} poses; max control delta ${controlMax}`);console.log(JSON.stringify(stats,null,2));for(const row of Object.values(stats)){assert.ok(row.neckSkin<1e-6&&row.neckPivot<1e-6,`neck skin/pivot above neutral: ${row.neckSkin}/${row.neckPivot}`);assert.ok(row.peak<1e-6,`skin exceeded bind by ${row.peak} m`);assert.ok(row.pivot<1e-6,`pivot exceeded bind by ${row.pivot} m`);}
