// Shogen: reproduce the doubled nape span with actual two-press throw inputs.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {capture} from './grasp-native-sheet.mjs';
import {fileURLToPath} from 'node:url';
let minFree=Infinity;
function ramGuard(){minFree=Math.min(minFree,freemem());assert.ok(minFree>8.4*2**30,'RAM headroom');}
const stock=process.env.SHOGEN_BEFORE==='1',noPack=process.env.SHOGEN_PUBLIC==='1';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const sha=v=>createHash('sha256').update(v).digest('hex'),pins={};
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);if(stock && u===repo.href+'js/anim/impact-recovery.js'){
 const original=String(r.source),guard='if (shogenLaunch) {';assert.ok(original.includes(guard),'stock guard not found');
 return {...r,source:original.replace(guard,'if (false && shogenLaunch) {')};} return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(noPack && u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.SHOGEN_OUT;
if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const actor='shogen',defs=[BY_ID.shogen,BY_ID.shogen],assets=await loadFighters([defs[0]]),stations=[],rows=[];
function surface(mesh){
 const g=mesh.geometry,pos=g.attributes.position,lo=g.boundingBox.min.y,h=g.boundingBox.max.y-lo;
 const base=Array.from({length:pos.count},(_,i)=>v().fromBufferAttribute(pos,i));
 const x0=mesh.skeleton.bones.find(b=>b.name==='Hips').position.x;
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

for(const face of [1,-1])for(const variant of ['toss','lethalToss','backToss','shortFall','airHit','heavy','standing','groundKO']){
 let seed=179;Math.random=()=>((seed=(Math.imul(1664525,seed)+1013904223)>>>0)/2**32);
 const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],timer:99,rounds:2,cpu:{}},{visuals:{views:[assets.views[0],assets.views[0]],dispose(){}},input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try{for(let i=0;i<8;i++)await new Promise(setImmediate);m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());const [a,b]=m.f;a.x=-face*.36;b.x=face*.36;a.facing=face;b.facing=-face;m.render();const vis=m.sprites[0],mesh=vis.model.getObjectByName('Body_Base'),[waist,neck]=surface(mesh),bones=mesh.skeleton.bones,gear=[];vis.model.traverse(o=>{if(/^(Held_|Hip_Saya)/.test(o.name))gear.push(o);});assert.ok(gear.length>=2);
 const toward=face>0?'left':'right',away=face>0?'right':'left',toss=/toss/i.test(variant),fall=toss||variant==='shortFall'||variant==='airHit'||(noPack&&variant==='groundKO'),seen=new Set();let pressed=false;
 function tick(one={},two={}){input.prev=input.cur;input.cur={1:one,2:two};ramGuard();m.step();}
 for(let i=0;i<24;i++)tick();if(variant==='lethalToss'||variant==='groundKO')a.hp=1;
 for(let i=0;i<(variant==='lethalToss'||variant==='groundKO'?300:120);i++){
 let one={},two={};if(i===0){if(toss)two={[toward]:true,C:true};else if(variant==='heavy')one={C:true};else if(variant==='shortFall')two={down:true,C:true};else if(variant==='airHit'){one={up:true};two={A:true};}else two={B:true};}
 if(toss&&!pressed&&b.state==='graspHold'&&b.sf===6){two={[variant==='backToss'?away:toward]:true,C:true};pressed=true;}tick(one,two);
 const key=[m.phase,m.pf,a.state,a.sf].join(':');if(seen.has(key))continue;seen.add(key);vis.root.updateMatrixWorld(true);
 const parts=bones.filter(b=>!['Head','Neck'].includes(b.name)).map(b=>b.matrix.toArray()),prop=gear.map(g=>[g.visible,g.matrixWorld.toArray()]);
 // The landing interpolates the last airborne sample into floor rest for 13 ticks.
 const target=fall&&(a.state==='knockdown'||(['down','ko'].includes(a.state)&&a.sf<13)),metric=target?{neck:neck(),waist:waist()}:null;
 const row={face,variant,pf:m.pf,sf:a.sf,state:a.state,target,metric,pose:sha(JSON.stringify(bones.map(b=>b.matrixWorld.toArray()))),controls:sha(JSON.stringify([parts,prop,...m.f.map(f=>[f.hp,f.state,f.sf,f.mf,f.facing,f.x,f.y,f.z,f.hurtbox(),f.isActive()?f.hitbox():null]),m.hitstop,m.clock])),wrist:bones.filter(b=>b.name==='RightHand'||b.name==='LeftHand').map(b=>b.getWorldPosition(v()).toArray()),skull:vis.model.getObjectByName('Head').getWorldQuaternion(new T.Quaternion()).toArray()};rows.push(row);
 if(out&&toss&&a.state==='knockdown'&&[4,6,9,14].includes(a.sf)){
   const name=join(out,`${variant}-${face}-${a.sf}`);writeFileSync(name+'.png',capture(T,m));
   if(variant==='toss'&&[6,14].includes(a.sf)){const at=v(),pts=new Float32Array(mesh.geometry.attributes.position.count*3);
     for(let i=0;i<pts.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=a.x;at.z-=a.z;at.toArray(pts,3*i);}writeFileSync(name+'.f32',Buffer.from(pts.buffer));}
 }
 if(m.phase==='ko'&&m.pf===94)break;
 }
 if(toss)assert.ok(pressed&&rows.some(r=>r.face===face&&r.variant===variant&&r.target&&r.sf===6),'did not toss');
 }finally{m.dispose();}
}
assets.dispose();assert.equal(pins['art/True3d/shogen/shogen_base.glb'],'1bae8fc30cbc69d7cf204341bee909bf25d0201e5785a04ce992b39bd44fbcea');
const summary={};for(const face of [1,-1])for(const variant of ['toss','lethalToss','backToss','shortFall','airHit',...(noPack?['groundKO']:[])]){const take=rows.filter(r=>r.face===face&&r.variant===variant&&r.target);const peak=r=>Math.max(...r);summary[[face,variant]]={peakSpan:peak(take.flatMap(r=>r.metric.neck.span)),peakEdge99:peak(take.map(r=>r.metric.neck.p99)),sf6:take.find(r=>r.sf===6).metric.neck};}
if(out)writeFileSync(join(out,'trace.json'),JSON.stringify({pins,rows,stations,summary,minFree}));
if(process.env.SHOGEN_COMPARE){assert.ok(Object.values(summary).every(s=>s.peakSpan>1.78&&s.peakEdge99>3.0),'stock launch did not reproduce');console.log(JSON.stringify(rows.map(r=>[r.controls,r.target?null:r.pose,r.wrist])));}else{console.log(JSON.stringify(summary));if(!stock){assert.ok(Object.values(summary).every(s=>s.peakSpan<1.32 && s.peakEdge99<1.85),'Shogen: excessive rear neck skin span in thrown launch');
 const child=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{encoding:'utf8',maxBuffer:5e6,env:{...process.env,SHOGEN_OUT:'',SHOGEN_BEFORE:'1',SHOGEN_COMPARE:'1'}});assert.equal(child.status,0,child.stderr);const ref=JSON.parse(child.stdout);assert.equal(ref.length,rows.length);rows.forEach((r,i)=>{assert.equal(r.controls,ref[i][0],'combat, equipment, or trunk/limb locals changed '+[r.variant,r.sf]);if(ref[i][1])assert.equal(r.pose,ref[i][1],'non-target body changed '+[r.variant,r.sf]);assert.deepEqual(r.wrist,ref[i][2],'palm positions changed');});console.log('Matched combat, both wrists, gear, control poses at '+rows.length+' samples');}}
