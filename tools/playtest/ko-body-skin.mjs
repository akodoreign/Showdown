// Socketless deterministic KO: real button input, both facings, installed skinned body.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {capture} from './grasp-native-sheet.mjs';
import {fileURLToPath} from 'node:url';
if(!process.env.KO_FIGHTER){
  assert.ok(!process.env.KO_OUT,'Set KO_FIGHTER when saving single-fighter evidence');
  for(const actor of ['chihaya','sachiko']){
    const result=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{stdio:'inherit',env:{...process.env,KO_FIGHTER:actor}});
    assert.equal(result.status,0,actor);
  }
  process.exit(0);
}
let minFree=Infinity;
function ramGuard(){minFree=Math.min(minFree,freemem());assert.ok(minFree>8.4*2**30,'RAM headroom');}
const stock=process.env.KO_STOCK==='1',noPack=process.env.KO_PUBLIC==='1';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const sha=v=>createHash('sha256').update(v).digest('hex'),pins={};
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);if(stock && u===repo.href+'js/anim/ko-body-fit.js') return {...r,source:`export function fitGroundKO(id,m,r){return r;}export function fitKOEntry(){}export function fitFallNeck(){}`};return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(noPack && u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.KO_OUT;
if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const actor=process.env.KO_FIGHTER??'chihaya';assert.ok(['chihaya','sachiko'].includes(actor));
const defs=[BY_ID[actor],BY_ID.yasurugi],visuals=await loadFighters(defs),rows=[],controls=[];
let restPivots,stations=[];
const boneNames=['Spine','Spine1','Spine2','Neck','Head'];
// Pin extrema in bind-space bands. Score both anterior and posterior stations;
// pair distances and individual triangle edges are normalized by their own bind lengths.
function surface(mesh){
 const g=mesh.geometry,pos=g.attributes.position,lo=g.boundingBox.min.y,h=g.boundingBox.max.y-lo;
 const base=Array.from({length:pos.count},(_,i)=>v().fromBufferAttribute(pos,i));
 // The region is in unposed geometry coordinates. A posed pelvis translation
 // (e.g. standing guard) must not change which KO triangles enter the percentile.
 const hi=mesh.skeleton.bones.findIndex(b=>b.name==='Hips');
 const bindHip=mesh.bindMatrix.clone().invert().multiply(mesh.skeleton.boneInverses[hi].clone().invert());
 const x0=v().setFromMatrixPosition(bindHip).x;
 const y=i=>(base[i].y-lo)/h,x=i=>(base[i].x-x0)/h;
 function band(low,high,width,offset){
   const ids=base.map((_,i)=>i).filter(i=>Math.abs(x(i))<width && y(i)>low-.018&&y(i)<high+.018),allowed=new Set(ids),pairs=[],edges=[],seen=new Set();
   for(const lane of [-offset,0,offset])for(const dir of [-1,1]){
     const pair=[low,high].map(level=>{
       const candidates=ids.filter(i=>Math.abs(y(i)-level)<.012&&Math.abs(x(i)-lane)<.014);
       assert.ok(candidates.length,'empty bind station '+[low,level,lane]);
       return candidates.sort((a,b)=>dir*(base[b].z-base[a].z))[0];
     });pairs.push([...pair,base[pair[0]].distanceTo(base[pair[1]])]);
   }
   for(let j=0;j<g.index.count;j+=3)for(let k=0;k<3;k++){
     const i=g.index.getX(j+k),n=g.index.getX(j+(k+1)%3),key=Math.min(i,n)*pos.count+Math.max(i,n);
     if(!allowed.has(i)||!allowed.has(n)||seen.has(key))continue;seen.add(key);
     const d=base[i].distanceTo(base[n]);if(d>.0006*h)edges.push([i,n,d]);
   }
   if(stations.length<2)stations.push({low,high,edges:edges.length,pairs});
   const posed=ids.map(()=>v()),points=new Map(ids.map((id,i)=>[id,posed[i]]));
   return ()=>{for(const [i,p] of points)mesh.getVertexPosition(i,p).applyMatrix4(mesh.matrixWorld);
     const ratio=([a,b,d])=>points.get(a).distanceTo(points.get(b))/d;
     const sorted=edges.map(ratio).sort((a,b)=>a-b);
     return {span:pairs.map(ratio),p99:q(sorted,.99),max:sorted.at(-1)};
   };
 }
 return [band(.565,.69,.085,.045),band(.811,.884,.052,.027)];
}
function jointProbe(mesh){
 const {bones,boneInverses}=mesh.skeleton,states=[];
 for(const [i,b] of bones.entries()){
   const parent=bones.indexOf(b.parent);if(parent<0)continue; // Hips translation is root motion.
   const local=boneInverses[parent].clone().multiply(boneInverses[i].clone().invert()),p=v(),s=v();
   local.decompose(p,new T.Quaternion(),s);states.push([b,p,s]);
 }
 restPivots??=Object.fromEntries(states.filter(([b])=>boneNames.includes(b.name)).map(([b,p,s])=>[b.name,{parent:b.parent.name,offset:p.toArray(),scale:s.toArray(),length:p.length()}]));
 const a=v(),c=v();
 return ()=>{let localPosition=0,localScale=0,pivotDistance=0;
   for(const [b,p,s] of states){localPosition=Math.max(localPosition,b.position.distanceTo(p));localScale=Math.max(localScale,b.scale.distanceTo(s));
     const length=b.getWorldPosition(a).distanceTo(b.parent.getWorldPosition(c));pivotDistance=Math.max(pivotDistance,Math.abs(length-p.length()));}
   return {bones:states.length,localPosition,localScale,pivotDistance,hip:mesh.skeleton.bones[0].position.toArray(),hipScale:mesh.skeleton.bones[0].scale.toArray()};
 };
}
function poseHash(vis){const mesh=vis.model.getObjectByName('Body_Base'),parts=mesh.skeleton.bones.map(b=>b.matrixWorld.toArray());
 vis.model.traverse(o=>{if(/Held_|Hip_Saya/.test(o.name))parts.push([o.visible,o.matrixWorld.toArray()]);});return sha(JSON.stringify(parts));}
for(const route of ['ground','air','launch'])for(const face of [1,-1]){
 let seed=7561;Math.random=()=>((seed=(Math.imul(1664525,seed)+0x3c6ef35f)>>>0)/2**32);
 const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],cpu:{},rounds:1,timer:99},{visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try{
   for(let i=0;i<12;i++)await new Promise(setImmediate);
   m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());const [a,b]=m.f;
   a.x=-face*.36;b.x=face*.36;a.facing=face;b.facing=-face;m.render();
   const tick=(one={},two={})=>{input.prev=input.cur;input.cur={1:one,2:two};ramGuard();m.step();};
   for(let i=0;i<20;i++)tick();
   controls.push([route,face,'idle',poseHash(m.sprites[0])]);a.hp=1;
   const vis=m.sprites[0],mesh=vis.model.getObjectByName('Body_Base'),[waist,neck]=surface(mesh);
   if(route==='launch'){
     const toward=face>0?'left':'right';tick({},{[toward]:true});tick({},{down:true});tick({},{down:true,[toward]:true,A:true});
     assert.ok(b.move?.launch,'623A must start Victory of the Wind');
   }else tick(route==='air'?{up:true}:{},{A:true});
   const support=(await import('../../js/anim/impact-recovery.js')).supportSurface(mesh);
   const atom=v(),joints=jointProbe(mesh),attr=mesh.geometry.attributes;
   const hipID=mesh.skeleton.bones.findIndex(b=>b.name==='Hips');
   const pelvis=support.indices.filter(i=>{let w=0;for(let k=0;k<4;k++)if(attr.skinIndex.getComponent(i,k)===hipID)w+=attr.skinWeight.getComponent(i,k);return w>.5;});
   function contacts(){const out={};for(const region of ['Head','Trunk','Pelvis','RightFoot','LeftFoot']){let low=Infinity;for(const i of (region==='Pelvis'?pelvis:support.regions[region])){mesh.getVertexPosition(i,atom).applyMatrix4(mesh.matrixWorld);if(atom.y<low){low=atom.y;out[region]=atom.toArray();}}}return out;}
   const seen=new Set();
   for(let i=0;i<300;i++){
     tick();if(m.phase!=='ko')continue;
     assert.equal(m.koLoser,a);assert.equal(a.visualGroundKO,route==='ground');
     if(seen.has(m.pf))continue;seen.add(m.pf);vis.root.updateMatrixWorld(true);
     const row={route,face,pf:m.pf,state:a.state,sf:a.sf,waist:waist(),neck:neck(),support:contacts(),angles:boneNames.map(n=>vis.model.getObjectByName(n).quaternion.toArray()),combat:[m.hitstop,m.clock,...m.f.flatMap(f=>[f.hp,f.x,f.y,f.z,f.vy,f.state,f.sf,f.mf])]};row.bind=joints();row.rootPosition=vis.root.position.toArray();row.rootScale=vis.root.scale.toArray();row.modelScale=vis.model.scale.toArray();row.pose=poseHash(vis);
     rows.push(row);
     if(out && [0,6,12,18,24,40,94].includes(m.pf)){
       const name=join(out,`${route}-${face}-${m.pf}`);writeFileSync(name+'.png',capture(T,m));
       const pts=new Float32Array(mesh.geometry.attributes.position.count*3);
       for(let n=0;n<pts.length/3;n++){mesh.getVertexPosition(n,atom).applyMatrix4(mesh.matrixWorld);atom.x-=a.x;atom.z-=a.z;atom.toArray(pts,3*n);}
       writeFileSync(name+'.f32',Buffer.from(pts.buffer));
     }
     if(m.pf===94)break;
   }
   assert.equal(seen.size,95);assert.ok(m.clock>0 && a.hp===0 && a.state==='ko');
 }finally{m.dispose();}
}
// Nonlethal and timer controls: exercise the approved equipped Heavy through
// recovery, the defender's standing reaction, idle, and an actual timer expiry.
for(const face of [1,-1]){
 let seed=32989;Math.random=()=>((seed=(Math.imul(seed,1664525)+0x3c6ef35f)>>>0)/2**32);
 const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],cpu:{},rounds:1,timer:99},{visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try{
   for(let i=0;i<12;i++)await new Promise(setImmediate);
   m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());const [a,b]=m.f;
   const place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};place(2);m.render();
   const marks=new Set();
   const tick=(one={},two={})=>{input.prev=input.cur;input.cur={1:one,2:two};ramGuard();m.step();
     marks.add(a.move?.name+':'+a.mf);marks.add(a.state);controls.push([face,m.phase,m.pf,a.state,a.sf,a.mf,poseHash(m.sprites[0]),poseHash(m.sprites[1])]);};
   for(let i=0;i<20;i++)tick();tick({C:true});for(let i=0;i<92;i++)tick();
   place(.36);tick({},{B:true});for(let i=0;i<100;i++)tick();
   assert.ok(marks.has('hitstun')&&marks.has('heavy:15')&&a.state==='idle');
   m.clock=1;m.pf=119;tick();assert.equal(m.koLoser,a);assert.ok(a.hp>0 && m.clock===0);for(let i=0;i<95;i++)tick();
 }finally{m.dispose();}
}
visuals.dispose();if(out)writeFileSync(join(out,'trace.json'),JSON.stringify({actor,stock,noPack,minFree,pins,restPivots,stations,rows,controls}));
assert.equal(pins[`art/True3d/${actor}/${actor}_base.glb`],actor==='sachiko'?'7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4':'1da1c82f57bd9ae2a0f22147feef142e9e9619e43db0ed128f4705d5759d729f');
assert.equal(rows.length,570);
if(!noPack)assert.equal(pins[`js/anim/local-motions-pack/standing-death-left-01/${actor}.json`],actor==='chihaya'?'09aa19bef50fc5b52e0dc0f3a114c71d8b12d76ac6ee51e90c49a04222cd0134':'2e080fd9b6d8bd2a7e33dd8860218609e67cdf353fd854010d194311a3dc2fdc','licensed ground KO record');
for(const route of ['ground','air','launch'])for(const face of [1,-1]){
 const take=rows.filter(r=>r.route===route&&r.face===face);
 const peak=key=>Math.max(...take.flatMap(r=>r[key].span));
 if(!process.env.KO_COMPARE)console.log(actor,route,face,'peak waist/neck spans',peak('waist'),peak('neck'));
 assert.ok(take.every(r=>r.bind.localPosition<2e-6 && r.bind.localScale<2e-6 && r.bind.pivotDistance<2e-6),'bone length or scale changed');
 if(stock)continue;
 if(route==='ground'&&!noPack){
   assert.ok(take.every(r=>r.waist.p99<(actor==='chihaya'?3:2.6)&&r.neck.p99<1.4),'ground KO skin edge stretch');
 }
 if(actor==='sachiko' && route==='ground'){
   const end=take.at(-1);assert.ok(end.support.Trunk[1]<.03 && end.support.Head[1]<.07 && end.support.Pelvis[1]<.35 && end.support.LeftFoot[1]<.04 && end.support.RightFoot[1]<.04,'Settled Sachiko must not bridge the pelvis above her shoulders and feet');
 }
 assert.ok(peak('waist')<(actor==='sachiko'?1.28:route==='ground'?1.32:1.2),'excessive KO waist stretch');
 assert.ok(peak('neck')<(actor==='sachiko'?(route==='ground'&&!noPack?1.18:1.23):route==='ground'&&!noPack?1.15:1.28),'excessive KO neck stretch');
}

const witnessed=sha(JSON.stringify([controls,rows.map(r=>[r.route,r.face,r.pf,r.state,r.sf,r.combat])]));
if(process.env.KO_COMPARE)console.log(witnessed);
else if(!stock){
 const check=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{encoding:'utf8',env:{...process.env,KO_OUT:'',KO_STOCK:'1',KO_COMPARE:'1'}});
 assert.equal(check.status,0,check.stderr);assert.equal(check.stdout.trim(),witnessed,'combat or non-KO body/equipment changed');
 console.log(`${actor}: ${rows.length} KO frames; ${controls.length} matched nonlethal/timeout pose witnesses; combat and equipped controls identical.`);
}

