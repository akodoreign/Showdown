// Raw-input, both-facing surface follow-up to the ranked body-stretch matrix.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
let minFree=Infinity;
function ramGuard(){minFree=Math.min(minFree,freemem());assert.ok(minFree>8.4*2**30,'RAM headroom');}
const noPack=process.env.STRETCH_PUBLIC==='1';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const sha=v=>createHash('sha256').update(v).digest('hex'),pins={};
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(noPack && u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.STRETCH_DETAIL;
assert.ok(out);mkdirSync(out,{recursive:true});if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const actor=process.argv[2],spec={chihaya:['side',1165,11324,.565,.69,.085],akuro:['dodge',9967,11038,.565,.69,.085],katsuo:['groundKO',7872,8772,.565,.69,.085],yosai:['intro0',1035,1004,.811,.884,.052],shogen:['taunt',6652,6298,.811,.884,.052]}[actor];assert.ok(spec);
const def=BY_ID[actor],assets=await loadFighters([def]),view=assets.views[0],rows=[],paths={};
const bank=await import('../../js/anim/impact-recovery.js');
function probe(mesh){const pos=mesh.geometry.attributes.position,idx=mesh.geometry.index,b=Array.from({length:pos.count},(_,i)=>v().fromBufferAttribute(pos,i)),height=mesh.geometry.boundingBox.max.y-mesh.geometry.boundingBox.min.y,min=mesh.geometry.boundingBox.min.y,x0=mesh.skeleton.bones[0].position.x;
 const [name,a,z,lo,hi,w]=spec,edges=[],seen=new Set(),weld=new Map(),remap=b.map((p,i)=>{const key=[p.x,p.y,p.z].map(n=>Math.round(n*1e6)).join(',');if(!weld.has(key))weld.set(key,i);return weld.get(key);});const adj=new Map(),active=new Set();const normY=p=>(p.y-min)/height;
 function inside(i){return Math.abs(b[i].x-x0)<w*height&&normY(b[i])>lo-.022&&normY(b[i])<hi+.022;}
 for(let j=0;j<idx.count;j+=3)for(let k=0;k<3;k++){const i=remap[idx.getX(j+k)],n=remap[idx.getX(j+(k+1)%3)];if(!inside(i)||!inside(n)||i===n)continue;const key=Math.min(i,n)*pos.count+Math.max(i,n);if(seen.has(key))continue;seen.add(key);const d=b[i].distanceTo(b[n]);if(d<.0001*height)continue;
 (adj.get(i)??adj.set(i,[]).get(i)).push([n,d]);(adj.get(n)??adj.set(n,[]).get(n)).push([i,d]);if(d>.0006*height)edges.push([i,n,d]);active.add(i);active.add(n);}
 // Shortest connected surface path inside the anatomical slab. Never jump between near vertices.
 const first=remap[a],last=remap[z],cost=new Map([[first,0]]),todo=new Set([first]),prev=new Map();
 while(todo.size){let at;for(const i of todo)if(at===undefined||cost.get(i)<cost.get(at))at=i;todo.delete(at);if(at===last)break;for(const [n,d] of adj.get(at)??[]){const c=cost.get(at)+d;if(c<(cost.get(n)??Infinity)){cost.set(n,c);prev.set(n,at);todo.add(n);}}}
 const track=[];if(prev.has(last)){let i=last;while(i!==first){track.push(i);i=prev.get(i);}track.push(first);track.reverse();}active.add(a);active.add(z);const p=b.map(()=>null);for(const i of active)p[i]=v();
 paths.band={station:[a,z],spanRest:b[a].distanceTo(b[z]),edgeCount:edges.length,path:track,pathRest:cost.get(last)??null};
 return ()=>{for(const i of active)mesh.getVertexPosition(i,p[i]).applyMatrix4(mesh.matrixWorld);let walked=0;for(let k=1;k<track.length;k++)walked+=p[track[k]].distanceTo(p[track[k-1]]);const ratios=edges.map(([i,n,d])=>p[i].distanceTo(p[n])/d).sort((a,b)=>a-b);return {span:p[a].distanceTo(p[z])/paths.band.spanRest,path:track.length?walked/cost.get(last):null,p95:q(ratios,.95),p99:q(ratios,.99),p01:q(ratios,.01),max:ratios.at(-1)};};}
const choices=actor==='shogen'?['taunt','groundKO','airKO','idle']:actor==='chihaya'?['side','standing','low','heavy','idle']:actor==='akuro'?['dodge','far','roll','idle']:actor==='katsuo'?['groundKO','airKO','heavy','idle']:['intro0','intro1','idle','taunt'];
// Ogg/Vorbis final page granule / declared sample rate; same seconds as decoded, no fake 95-tick handoff.
function voiceSeconds(index){const b=readFileSync(new URL(`assets/voice/en/${actor}/intro_${index}.ogg`,repo));const pos=b.indexOf('vorbis'),last=b.lastIndexOf('OggS');assert.ok(pos>=0&&last>=0);return Number(b.readBigUInt64LE(last+6))/b.readUInt32LE(pos+11);}
for(const face of [1,-1])for(const label of choices){const intro=label.startsWith('intro'),input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};let seed=17;Math.random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/2**32);const events=[];
 const m=new Match({p1:def,p2:def,timer:99,rounds:2,cpu:{}},{visuals:{views:[view,view],dispose(){}},input,scene:new T.Scene(),camera:new T.PerspectiveCamera(36,1.6,.1,900),audio:new Proxy({voice:(id,kind,side,g,index)=>intro&&kind==='intro'?voiceSeconds(index):0},{get:(o,k)=>o[k]??(()=>0)}),fx:noop,hud:noop,events:(t,p)=>events.push([t,p])});try{for(let j=0;j<8;j++)await new Promise(setImmediate);const [a,b]=m.f,s=m.sprites[0],mesh=s.model.getObjectByName('Body_Base'),bones=mesh.skeleton.bones,metric=probe(mesh);if(intro){const saved=Math.random;Math.random=()=>label==='intro1'?.8:.1;m.startRound();Math.random=saved;assert.equal(a.emoteCue.index,+label.at(-1));}else{m.phase='fight';m.pf=100;m.f.forEach(f=>{f.toNeutral();f.emoteCue=null;});}
 if(process.env.DETAIL_DISARM==='1'){a.disarmed=true;m.render();assert.equal(a.disarmed,true);}
 a.facing=face;b.facing=-face;const d=intro||['idle','heavy','dodge','far','roll','taunt'].includes(label)?2:.36;a.x=-face*d;b.x=face*d;m.render();const support=bank.supportSurface(mesh),at=v();
 const tick=(one={},two={})=>{ramGuard();input.prev=input.cur;input.cur={1:one,2:two};m.step();};if(!intro)for(let j=0;j<20;j++)tick();if(label.endsWith('KO'))a.hp=1;
 const peakFrame={side:9,dodge:4,groundKO:22,intro0:40}[label],seen=new Set(),gear=[];s.model.traverse(o=>{if(/^(Held_|Hip_Saya)/.test(o.name))gear.push(o);});
 for(let j=0;j<(label.endsWith('KO')?300:intro?Math.max(120,m.replyFrame+8):86);j++){
 let one={},two={};if(j===0){if(label==='side')two={C:true};if(label==='standing'||label==='groundKO')two={B:true};if(label==='low')two={B:true,down:true};if(label==='airKO'){one={up:true};two={A:true};}if(label==='heavy')one={C:true};if(label==='taunt')one={A:true,B:true};if(label==='dodge'||label==='far')one={evade:true,depth:label==='dodge'?1:-1};if(label==='roll')one={evade:true,[face>0?'right':'left']:true};}tick(one,two);const key=[m.phase,m.pf,a.state,a.sf].join(':');if(seen.has(key))continue;seen.add(key);s.root.updateMatrixWorld(true);const met=metric(),bone=n=>s.model.getObjectByName(n),wp=n=>bone(n).getWorldPosition(v()).toArray();
 const target=({taunt:a.state==='taunt',side:a.state==='hitstun'&&a.visualHitRole==='side-reaction',dodge:a.state==='dodge',far:a.state==='dodge',groundKO:m.phase==='ko'&&m.koLoser===a&&a.visualGroundKO,intro0:m.phase==='intro'&&a.emoteCue?.index===0&&a.emoteCue?.kind==='intro'})[label]??false;
 const local=nodes=>sha(JSON.stringify(nodes.map(b=>b.matrix.toArray()))),prop=gear.map(o=>[o.name,o.visible,o.matrixWorld.toArray()]);const hands=['LeftHand','RightHand'].map(n=>wp(n));
 const row={face,label,pf:m.pf,sf:a.sf,mf:a.mf,state:a.state,phase:m.phase,reply:m.replyFrame,disarmed:!!a.disarmed,target,metric:met,feet:['LeftFoot','RightFoot','LeftToeBase','RightToeBase'].map(wp),hands,prop,hips:wp('Hips'),chest:wp('Spine2'),head:wp('Head'),skull:bone('Head').getWorldQuaternion(new T.Quaternion()).toArray(),trunk:bone('Spine2').getWorldQuaternion(new T.Quaternion()).toArray(),arms:local(bones.filter(b=>/Arm|Hand/.test(b.name))),body:local(bones),sim:sha(JSON.stringify([m.pf,m.clock,m.phase,m.hitstop,...m.f.map(f=>[f.hp,f.x,f.y,f.z,f.vy,f.facing,f.state,f.sf,f.mf,f.hurtbox(),f.isActive()?f.hitbox():null])]))};if(label==='groundKO'&&m.phase==='ko')row.support=Object.fromEntries(Object.entries(support.regions).map(([k,list])=>[k,bank.lowestSurface(mesh,list,at)]));rows.push(row);
 if(process.env.DETAIL_SHOTS&&target&&(label==='groundKO'?m.pf:a.sf)===peakFrame){const pts=new Float32Array(mesh.geometry.attributes.position.count*3);for(let i=0;i<pts.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=a.x;at.z-=a.z;at.toArray(pts,i*3);}writeFileSync(join(out,`${actor}-${label}-${face}.f32`),Buffer.from(pts.buffer));}
 if(m.phase==='ko'&&m.pf===94)break;}
 }finally{m.dispose();}}
// The same direction-bank take serves both pack modes. Protect the actual rear neck
// surface, not just the head joint or all of Yosai's gestures indiscriminately.
if(actor==='yosai' && !process.env.DETAIL_NEGATIVE){for(const face of [1,-1]){
 const nod=rows.filter(r=>r.face===face&&r.label==='intro0'&&r.target&&r.sf>=32&&r.sf<=53);
 assert.equal(nod.length,22);for(const [field,cap] of [['span',1.64],['path',1.70],['p99',1.95]])
  assert.ok(Math.max(...nod.map(r=>r.metric[field]))<cap,`Yosai: first intro rear neck ${field}, facing ${face}`);
}}
assets.dispose();const pack=noPack?'public':'installed',cases=Object.fromEntries(choices.map(label=>{const all=rows.filter(r=>r.label===label),target=all.filter(r=>r.target);const peak=field=>Math.max(...(target.length?target:all).map(r=>r.metric[field]??0));return [label,{n:all.length,target:target.length,span:peak('span'),path:peak('path'),p99:peak('p99'),p95:peak('p95')}];}));assert.ok(cases[spec[0]].target>16,'target route not reached');writeFileSync(join(out,`${actor}-${pack}.json`),JSON.stringify({actor,pack,paths,cases,rows,pins,minFree}));console.log(actor,pack,JSON.stringify(cases));
