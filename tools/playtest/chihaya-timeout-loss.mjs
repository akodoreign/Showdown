// Exact installed timeout take, distinct from HP KO or motion preview.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {registerHooks} from 'node:module';
const root=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',root).href;
registerHooks({resolve(s,c,n){return s==='three'?{shortCircuit:true,url:three}:n(s,c);}});
const {Quaternion}=await import(three),{fitChihayaDefeated}=await import('../../js/anim/chihaya-defeated.js');
const record=JSON.parse(readFileSync(new URL('js/anim/local-motions-pack/defeated/chihaya.json',root)));
const digest=o=>createHash('sha256').update(JSON.stringify(o)).digest('hex'),hash=digest(record);
assert.equal(fitChihayaDefeated('sachiko',record),record);
for(const mismatch of [{...record,targetSha256:''},{...record,source:{sha256:''}}])assert.equal(fitChihayaDefeated('chihaya',mismatch),mismatch);
const fitted=fitChihayaDefeated('chihaya',record);assert.notEqual(fitted,record);
assert.equal(digest(record),hash);assert.equal(fitted.clip.duration,record.clip.duration);
const expected=new Set(['Hips','Spine','Spine1','Spine2','Neck','Head','LeftUpLeg','RightUpLeg','LeftShoulder','RightShoulder','LeftArm','RightArm'].map(n=>n+'.quaternion'));
const map=r=>new Map(r.clip.tracks.map(t=>[t.name,t])),old=map(record),next=map(fitted);
for(const [name,t] of old){assert.equal(next.get(name).times,t.times);if(!expected.has(name))assert.equal(next.get(name),t);else assert.notEqual(next.get(name),t);}
const at=(tracks,name,j)=>new Quaternion().fromArray(tracks.get(name+'.quaternion').values,4*j).normalize();
for(let j=0;j<record.times.length;j++){for(const side of ['Left','Right']){
 const product=(tracks,names)=>names.reduce((p,n)=>p.multiply(at(tracks,n,j)),new Quaternion());
 for(const nodes of [['Hips',side+'UpLeg'],['Hips','Spine','Spine1','Spine2',side+'Shoulder',side+'Arm']])assert.ok(product(old,nodes).angleTo(product(next,nodes))<1e-6);
}assert.ok(at(next,'Spine',j).angleTo(at(next,'Spine1',j))<1e-6);}
console.log(`Passed ${record.times.length} timeout keys: original record, root travel, times, unrelated channels, thigh and arm headings preserved.`);

// A track fit that is never routed in Match must fail. Start at the real intro,
// land one ordinary hit, wait for the timer, and run through both round exits.
const T=await import(three),v=()=>new T.Vector3();const originalFetch=fetch,OriginalRequest=Request;
Object.assign(globalThis,{self:globalThis,location:{href:root.href},ProgressEvent:class{},Request:class extends OriginalRequest{constructor(s,i){super(typeof s==='string'?new URL(s,root):s,i);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const url=new URL(req?.url??req,root);if(url.protocol==='blob:')return originalFetch(req);assert.ok(url.href.startsWith(root.href));try{return new Response(readFileSync(url));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {freemem}=await import('node:os'),{Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const noop=new Proxy({},{get:()=>()=>0});
function stations(body,lo,hi,offset){
 const p=body.geometry.attributes.position,box=body.geometry.boundingBox,h=box.max.y-box.min.y,mid=body.skeleton.getBoneByName('Hips').position.x,vs=Array.from({length:p.count},(_,i)=>v().fromBufferAttribute(p,i));
 return [-offset,0,offset].flatMap(lane=>[-1,1].map(dir=>{
   const pair=[lo,hi].map(y=>{let best=-Infinity,idx=-1;for(let i=0;i<vs.length;i++){const s=vs[i];if(Math.abs((s.x-mid)/h-lane)<.014&&Math.abs((s.y-box.min.y)/h-y)<.012&&dir*s.z>best){best=dir*s.z;idx=i;}}assert.notEqual(idx,-1);return idx;});
   return [...pair,vs[pair[0]].distanceTo(vs[pair[1]])];}));
}
for(const side of [1,2]){
 let seed=5843;Math.random=()=>((seed=(Math.imul(seed,1664525)+0x3c6ef35f)>>>0)/2**32);
 const defs=[1,2].map(s=>s===side?BY_ID.chihaya:BY_ID.yasurugi),visuals=await loadFighters(defs),input={cur:{1:{},2:{}},prev:{},pressed(s,b){return !!this.cur[s][b]&&!this.prev[s]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],rounds:2,timer:12,cpu:{}},{input,scene:new T.Scene(),camera:new T.PerspectiveCamera(36,16/9,.1,900),visuals,hud:noop,fx:noop,audio:noop});
 try{
  for(let i=0;i<12;i++)await new Promise(setImmediate);
  const c=m.f[side-1],enemy=m.f[2-side],body=m.sprites[side-1].model.getObjectByName('Body_Base'),waist=stations(body,.565,.69,.045),neck=stations(body,.811,.884,.027),seen=new Set();
  const a=v(),b=v(),peak=rows=>Math.max(...rows.map(([i,j,d])=>body.getVertexPosition(i,a).distanceTo(body.getVertexPosition(j,b))/d));
  for(let tick=0;tick<4000&&!m.over;tick++){
   if(tick%80===0)assert.ok(freemem()>8.4*2**30,'RAM floor');const keys={};
   if(m.phase==='fight'&&c.hp===c.maxHp&&enemy.free){if(Math.abs(c.x-enemy.x)>.77)keys[enemy.facing===1?'right':'left']=true;else keys.A=true;}
   input.prev=input.cur;input.cur={[side]:{},[3-side]:keys};m.step();
   if(m.phase==='ko'&&m.pf>=10){assert.equal(m.koLoser,c);assert.ok(c.hp>0&&m.clock===0&&c.state==='idle');assert.ok(peak(waist)<1.32&&peak(neck)<1.26,'standing timeout skin stretched at '+m.pf);seen.add(m.round+':'+m.pf);}
  }
  assert.ok(m.over&&seen.has('1:219')&&seen.has('2:110')&&seen.has('2:140')&&seen.has('2:320'));
 }finally{m.dispose();}
}
console.log('Both sides: natural timeout, round restart, win, quote and matchEnd passed.');

