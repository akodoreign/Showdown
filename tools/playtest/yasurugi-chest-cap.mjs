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
    return {...m,source:String(m.source).replace('applyYasurugiChestCap(this);','')};return m;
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
const stats={};
for(const slot of [0,1]){
 const ds=slot?[...defs].reverse():defs, views=slot?[...assets.views].reverse():assets.views;
 const input={cur:[{},{}],prev:[{},{}],pressed(p,k){return !!this.cur[p-1][k]&&!this.prev[p-1][k];},rumble(){}};
 // CommandReader indexes by physical player number.
 input.cur={1:{},2:{}};input.prev={};input.pressed=function(p,k){return !!this.cur[p][k]&&!this.prev[p]?.[k];};
 const m=new Match({p1:ds[0],p2:ds[1],cpu:{},rounds:1,timer:0},{visuals:{views,dispose(){}},input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try{for(let i=0;i<6;i++)await new Promise(setImmediate);
 const s=m.sprites[slot],a=m.f[slot],b=m.f[1-slot],get=n=>s.model.getObjectByName(n),mesh=get('Body_Base'),hip=get('Hips'),abd=get('Spine'),ch=get('Spine2'),mid=get('Spine1'),sk=mesh.skeleton,pairs=stations(mesh);
 const bi=n=>sk.boneInverses[sk.bones.indexOf(n)],bind=n=>v().setFromMatrixPosition(bi(n).clone().invert()).applyMatrix4(bi(hip)),base=i=>v().fromBufferAttribute(mesh.geometry.attributes.position,i).applyMatrix4(mesh.bindMatrix).applyMatrix4(bi(hip)),
   rest=[bind(ch).y-bind(abd).y,bind(ch).y-bind(mid).y,...pairs.map(([l,h])=>base(h).y-base(l).y)],
   height=n=>hip.worldToLocal(n.getWorldPosition(v())).y,skin=i=>hip.worldToLocal(mesh.localToWorld(mesh.getVertexPosition(i,v()))).y;
 const phases=new Set(),states=new Set();let tick=0;
 function measure(){s.root.updateMatrixWorld(true);const gap=[height(ch)-height(abd),height(ch)-height(mid),...pairs.map(([l,h])=>skin(h)-skin(l))];
   phases.add(m.phase);states.add(a.state);const key=`${slot}/${m.phase}`;
   const row=stats[key]??={peak:-Infinity,pivot:-Infinity,low:Infinity};gap.forEach((g,j)=>{const e=g-rest[j];assert.ok(Number.isFinite(e));if(j<2)row.pivot=Math.max(row.pivot,e);else if(e>row.peak){row.peak=e;row.at=[a.state,a.sf,pairs[j-2],g,rest[j]];}row.low=Math.min(row.low,e);});}
 function step(own={},opp={}){input.prev=input.cur;input.cur={[slot+1]:own,[2-slot]:opp};m.step();measure();if(++tick%120===0)assert.ok(freemem()>8*2**30,'RAM floor');}
 while(m.phase==='intro')step();for(let i=0;i<32;i++)step();for(let i=0;i<18;i++)step({down:true});step({up:true});for(let i=0;i<64;i++)step();
 step({C:true});for(let i=0;i<70;i++)step();a.x=-a.facing*.4;b.x=-a.x;step({}, {B:true});for(let i=0;i<75;i++)step();
 // Actual lethal fall for one role; actual timeout winner, quote and host hold for the other.
 if(!slot){a.hp=0;m.ko(b,a,{launch:true});}else{b.hp=1;m.timeUp();}
 for(let i=0;!m.over&&i<650;i++)step();assert.ok(m.over);for(let i=0;i<8;i++){m.render();measure();}
 assert.deepEqual([...phases],['intro','fight','ko']);for(const name of ['idle','crouch','jump','attack','hitstun',slot?'win':'ko'])assert.ok(states.has(name),`${name} missing: ${[...states]}`);
 }finally{m.dispose();}}
assets.dispose();console.log(JSON.stringify(stats,null,2));for(const row of Object.values(stats)){assert.ok(row.peak<1e-6,`skin exceeded bind by ${row.peak} m`);assert.ok(row.pivot<1e-6,`pivot exceeded bind by ${row.pivot} m`);}
