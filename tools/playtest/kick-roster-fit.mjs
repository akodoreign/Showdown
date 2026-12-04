// node tools/playtest/kick-roster-fit.mjs [actor-id]; KICK_QA_OUT must be outside checkout.
// Whiffs, one native fighter at a time. Scene-graph drawability and attachment are not pixel or finger-contact tests.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises';
import {registerHooks} from 'node:module';
import {freemem,homedir,tmpdir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {setImmediate as turn} from 'node:timers/promises';

const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
const sha=b=>createHash('sha256').update(b).digest('hex');
const scratch=process.platform==='win32'?path.join(homedir(),'AppData/Local/hermes/cache/scratch'):(process.env.TMPDIR||tmpdir());
const out=process.env.KICK_QA_OUT?path.resolve(process.env.KICK_QA_OUT):await mkdtemp(path.join(scratch,'kick-fit-'));
const rel=path.relative(fileURLToPath(repo),out);
assert.ok(path.isAbsolute(rel)||rel==='..'||rel.startsWith('..'+path.sep),'KICK_QA_OUT must be outside checkout');
await mkdir(out,{recursive:true});console.log('Kick witnesses:',out);
const modules={},assets={},tracks=new Map(); let revision=0,pending=0,samples=null,minRAM=Infinity;
const trackId=(name,t,v)=>name+':'+sha(Buffer.concat([t,v].map(a=>Buffer.from(Float32Array.from(a).buffer))));
// Private, actor-targeted stock routes: (record folder, swing side, seconds at
// first/last damage). These are independent test fixtures, not solver output.
const route={kick:['mma-kick','Right',.647,.70], crKick:['downloads--kicking-2-97f5df12d5','Right',.67,.735],
  heavyKick:['downloads--kicking-1a57d8c175','Left',1.14,1.20],sweep:['downloads--leg-sweep-1e185c8609','Right',.956,1.14]};
function ram(reserve=0){minRAM=Math.min(minRAM,freemem()/2**30);assert.ok(freemem()/2**30>=8+reserve,'8 GiB free RAM floor');}
ram(.5);
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){const m=n(u,c);if(m.source && u.startsWith(repo.href+'js/'))modules[u.slice(repo.href.length)]=sha(m.source);return m;}});
const T=await import(three),Request0=globalThis.Request,fetch0=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},ProgressEvent:class{},
  Request:class extends Request0{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  async fetch(req){const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetch0(req);assert.ok(url.href.startsWith(repo.href));
    const key=decodeURIComponent(url.href.slice(repo.href.length));revision++;pending++;try{const b=await readFile(url);assets[key]=sha(b);const r=new Response(b);
      if(key.endsWith('.json'))r.json=async()=>{const data=JSON.parse(b);if(data.clip && data.targetSha256)for(const t of data.clip.tracks){if(/^(Left|Right)Leg\.quaternion$/.test(t.name))tracks.set(trackId(t.name,t.times,t.values),key);}return data;};return r;
    }catch(e){if(e.code==='ENOENT')return new Response(null,{status:404});throw e;}finally{pending--;}}});
async function hydrate(){for(let quiet=0;quiet<3;){const r=revision;await turn();quiet=(!pending&&r===revision)?quiet+1:0;}}
const {HumanoidPlayback}=await import('../../js/anim/humanoid-playback.js');
// Observe actual sample calls without changing their input, output or route. Native
// upper-only guard bindings discard the leg track and cannot impersonate a kick.
const origSample=HumanoidPlayback.prototype.sample;
HumanoidPlayback.prototype.sample=function(t,...args){samples?.push([`bank:${this.entry.id}:${this.entry.name}`,t]);return origSample.call(this,t,...args);};
const qt=T.QuaternionKeyframeTrack.prototype,make=qt.InterpolantFactoryMethodLinear;
qt.InterpolantFactoryMethodLinear=function(...args){const i=make.apply(this,args);if(!/^(Left|Right)Leg\.quaternion$/.test(this.name))return i;
  const key=tracks.get(trackId(this.name,this.times,this.values)),ev=i.evaluate,name=this.name;if(key)i.evaluate=function(t){samples?.push([key,t,name]);return ev.call(this,t);};return i;};
const {ROSTER}=await import('../../js/roster.js'),{Fighter,NORMALS}=await import('../../js/fighter.js'),{loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const names=['kick','crKick','heavyKick','sweep'],sides=['Left','Right'];
const landmarks=['Hips','Spine2','Head',...sides.flatMap(s=>['Arm','ForeArm','Hand','UpLeg','Leg','Foot','ToeBase'].map(n=>s+n))];
const rnd=x=>Math.round(x*1e5)/1e5,dist=(a,b)=>Math.hypot(...a.map((v,i)=>v-b[i])),xz=(a,b)=>Math.hypot(a[0]-b[0],a[2]-b[2]);
const drawable=o=>{for(let p=o;p;p=p.parent)if(!p.visible)return false;return true;};
const quiet=new Proxy({}, {get:()=>()=>{}}),v=new T.Vector3(),w=new T.Vector3();
const receipts=JSON.parse(await readFile(new URL('art/True3d/roster-receipt.json',repo))).fighters;
const mounted={natsuko:['Held_Yari'],gendo:['Held_Bo','Held_Jitte'],haruki:['Held_Bo'],sachiko:['Held_Tetsubo'],katsuo:['Held_Nodachi'],mitsue:['Held_Tanto','Hip_Saya'],chihaya:['Held_Kodachi','Hip_Saya']};
for(const id of ['shizue','yasurugi','sayo','shogen'])mounted[id]=['Held_Katana','Hip_Saya'];
async function actor(def,view,face,receipt){
  const game={pf:0,phase:'fight',f:[],projectiles:[],audio:quiet,fx:quiet},f=new Fighter(def,face===1?1:2,game);game.f=[f];f.toNeutral();f.x=.37*face;f.z=-.13;
  const visual=createFighterVisual(f,new T.Scene(),view);await hydrate();const model=visual.model,mesh=model.getObjectByName('Body_Base');assert.ok(mesh?.isSkinnedMesh && drawable(mesh));
  const skins=[];model.traverse(n=>{if(n.isSkinnedMesh)skins.push(n);});
  const bones=Object.fromEntries(landmarks.map(n=>{const b=model.getObjectByName(n);assert.ok(b?.isBone,n);return [n,b];}));
  const expected=[...(mounted[def.id]??[]),...(receipt.armor?[path.basename(receipt.armor.file,'.glb')]:[])];
  model.traverse(n=>{if(/^(Held_|Hip_Saya$)/.test(n.name)&&!expected.includes(n.name))expected.push(n.name);});
  const props=expected.map(n=>{const obj=model.getObjectByName(n);assert.ok(obj,`stock mount missing: ${n}`);return {obj,parent:obj.parent,local:obj.matrix.clone()};});
  function tick(down,btn){f.update({x:0,down,btn},{x:3*face,z:f.z,grounded:true});game.pf++;samples=[];visual.update();visual.root.updateMatrixWorld(true);const d=samples;samples=null;assert.equal(visual.root.scale.x,face);return d;}
  function pose(){return Object.fromEntries(Object.entries(bones).map(([n,b])=>[n,v.setFromMatrixPosition(b.matrixWorld).toArray().map(rnd)]));}
  function equipment(){return props.map(({obj,parent,local})=>{let count=0,finite=true;obj.traverseVisible(n=>{if(n.isMesh&&drawable(n)&&[n.material].flat().some(m=>m?.visible!==false&&m?.opacity!==0)){count++;finite&&=n.matrixWorld.elements.every(Number.isFinite)&&Math.abs(n.matrixWorld.determinant())>1e-10;}});
    const same=obj.parent===parent&&model.getObjectById(obj.id)===obj;const n=obj.name,seat=model.getObjectByName('Hip_Saya');
    if(n==='Hip_Saya'||n===path.basename(receipt.armor?.file??'none','.glb'))return {n,same,drawables:count,finite,anchor:parent.name,error:obj.matrix.equals(local)?0:1};
    // Measure the actual held/stowed origin relative to its socket. Tetsubo's
    // primary grip is 15 cm above its authored origin; a seated blade is at saya.
    const side=n==='Held_Jitte'?'Left':'Right',p=bones[side+'Hand'].getWorldPosition(new T.Vector3()).lerp(model.getObjectByName(side+'HandMiddle1').getWorldPosition(w),.8);
    obj.localToWorld(v.set(0,n==='Held_Tetsubo'?.15:0,0));let error=v.distanceTo(p),anchor=side+'Hand';
    if(seat&&n!=='Hip_Saya'){const stow=v.distanceTo(seat.getWorldPosition(w));if(stow<error){error=stow;anchor='Hip_Saya';}}
    return {n,same,drawables:count,finite,anchor,error:rnd(error)};});}
  return {f,visual,mesh,skins,tick,pose,equipment};
}
// Unique indexed edges; same edge and exact control tick, not maxima from
// unrelated triangles. Dominant skin joints identify witnesses, not just limbs.
function skinProbe(mesh,h){const {position:pos,skinIndex:ix,skinWeight:wt}=mesh.geometry.attributes,idx=mesh.geometry.index,N=pos.count;
  const xyz=new Float64Array(N*3),label=[],foot=new Int8Array(N).fill(-1),edges=[],seen=new Set();
  for(let i=0;i<N;i++){let best=0;for(let j=1;j<4;j++)if(wt.getComponent(i,j)>wt.getComponent(i,best))best=j;const n=mesh.skeleton.bones[ix.getComponent(i,best)].name;label[i]=n;
    for(const [s,side] of sides.entries())if(n.startsWith(side)&&/Foot|Toe/.test(n))foot[i]=s;}
  for(let i=0;i<(idx?.count??N);i+=3)for(let j=0;j<3;j++){const a=idx?idx.getX(i+j):i+j,b=idx?idx.getX(i+(j+1)%3):i+(j+1)%3,k=Math.min(a,b)*N+Math.max(a,b);if(seen.has(k))continue;seen.add(k);edges.push([a,b,v.fromBufferAttribute(pos,a).distanceTo(w.fromBufferAttribute(pos,b))]);}
  return function measure(stock,learn=false,hit=null){const lengths=learn?new Float32Array(edges.length):null;let min=Infinity,low=-1,added=0,edge=null;const sole=[{y:Infinity},{y:Infinity}];
    const feet=sides.map(()=>({count:0,center:[0,0,0],hitVerts:0,hitWitness:null}));
    for(let i=0;i<N;i++){mesh.getVertexPosition(i,v).applyMatrix4(mesh.matrixWorld);if(!Number.isFinite(v.x+v.y+v.z))throw Error(`${mesh.name} nonfinite v${i} ${label[i]}`);v.toArray(xyz,3*i);
      if(v.y<min){min=v.y;low=i;}if(foot[i]>=0){const side=foot[i],f=feet[side];if(v.y<sole[side].y)sole[side]={y:rnd(v.y),v:i,j:label[i]};
        if(!learn){f.count++;f.center[0]+=v.x;f.center[1]+=v.y;f.center[2]+=v.z;
          if(hit&&v.x>=hit.x0&&v.x<=hit.x1&&v.y>=hit.y0&&v.y<=hit.y1){f.hitVerts++;if(!f.hitWitness)f.hitWitness={v:i,j:label[i],xyz:v.toArray().map(rnd)};}}}}
    for(let i=0;i<edges.length;i++){const [a,b,rest]=edges[i],l=v.fromArray(xyz,a*3).distanceTo(w.fromArray(xyz,b*3));if(learn){lengths[i]=l;continue;}
      const extra=l-Math.max(rest,stock[i]);if(l>3*rest&&extra>added){added=extra;edge={v:[a,b],j:[label[a],label[b]],rest:rnd(rest),stock:rnd(stock[i]),posed:rnd(l)};}}
    if(!learn)for(const f of feet)f.center=f.count?f.center.map(x=>rnd(x/f.count)):null;
    return learn?lengths:{mesh:mesh.name,vertices:N,min:rnd(min),low:[low,label[low]],sole,feet,added:rnd(added),edge};};
}
const warm=32,tail=20;
async function control(def,view,face,receipt,down,duration){const a=await actor(def,view,face,receipt);try{const probes=a.skins.map(m=>skinProbe(m,view.height));for(let i=0;i<warm;i++)a.tick(down);
  const rows=[];for(let t=0;t<duration+tail;t++){a.tick(down);rows.push({pose:a.pose(),edges:probes.map(p=>p(null,true))});}return rows;
}finally{a.visual.dispose();}}
// Native idle restarts its own clock when a move ends. A never-interrupted
// breathing loop at the same fight tick is NOT the matched recovery phase.
// Enter via a non-attacking crouch, then follow the actual idle / held-down exit.
async function releaseControl(def,view,face,receipt,down,total){const a=await actor(def,view,face,receipt);try{const probes=a.skins.map(m=>skinProbe(m,view.height));
  for(let t=0;t<warm+total;t++)a.tick(true);const rows=[];for(let t=0;t<tail;t++){a.tick(t>0&&down);rows.push({pose:a.pose(),edges:probes.map(p=>p(null,true))});}return rows;
}finally{a.visual.dispose();}}
function judge(c,h){const {frames:F,first,last,total,face,name,pre,hitY}=c;const active=F.slice(first,last+1),swing=sides.map(side=>{
  const toe=side+'ToeBase';return active.reduce((sum,r)=>sum+face*(r.pose[toe][0]-pre[toe][0]),0);});
  const i=swing[0]>=swing[1]?0:1,k=sides[i],s=sides[1-i],toe=k+'ToeBase',ankle=k+'Foot',plant=s+'Foot';c.swing=k;c.support=s;
  const issue=(gate,r,j,value,limit)=>c.failures.push({gate,frame:r.t,j,value,limit});
  const forward=r=>face*(r.pose[toe][0]-pre[toe][0]),extent=r=>face*(r.pose[toe][0]-r.pose['Hips'][0]);
  const far=active.reduce((a,b)=>forward(a)>forward(b)?a:b),low=name==='sweep'||name==='crKick';
  c.strike={mf:far.t,j:toe,forward:rnd(forward(far)),height:far.pose[toe][1],reachFromHips:rnd(extent(far))};
  // Foot must enter the actual vertical damage band during the active window.
  // Allow the ankle/toe segment one ball-of-foot radius (~2.5% of height).
  const patch=r=>r.skin.find(b=>b.mesh==='Body_Base').feet[i];
  for(const r of active){const ys=[r.pose[toe][1],r.pose[ankle][1]],gap=Math.max(hitY[0]-Math.max(...ys),Math.min(...ys)-hitY[1],0);
    if(!patch(r).hitVerts)issue('no-striking-foot-skin-in-hitbox',r,toe,patch(r),r.hitbox);
    const skinAdvance=face*(patch(r).center[0]-patch(F[0]).center[0]);if(skinAdvance<.075*h)issue('skinned-foot-excursion',r,ankle,rnd(skinAdvance),rnd(.075*h));
    if(gap>.025*h)issue('strike-height',r,ankle+'/'+toe,{ys,hitY,gap:rnd(gap)},rnd(.025*h));
    if(extent(r)<.16*h)issue('reach-ahead-of-hips',r,toe,rnd(extent(r)),rnd(.16*h));
    if(forward(r)<.075*h)issue('advance-from-stance',r,toe,rnd(forward(r)),rnd(.075*h));}
  if(forward(far)<.14*h)issue('strike-excursion',far,toe,rnd(forward(far)),rnd(.14*h));
  const lift=Math.max(...F.slice(0,last+1).map(r=>r.pose[ankle][1]-pre[ankle][1]));if(lift<(low?.025:.12)*h)issue('foot-lift',far,ankle,rnd(lift),rnd((low?.025:.12)*h));
  if(name==='sweep'){const range=Math.max(...active.map(r=>r.pose[toe][2]))-Math.min(...active.map(r=>r.pose[toe][2]));c.sweepArc=rnd(range);
    if(range<.065*h)issue('sweep-lateral-arc',far,toe,rnd(range),rnd(.065*h));}
  const peak=F.slice(0,total).reduce((a,b)=>forward(a)>forward(b)?a:b);if(forward(peak)-forward(far)>.06*h)issue('peak-outside-active',peak,toe,rnd(forward(peak)-forward(far)),rnd(.06*h));
  let maxDelta=0;for(const r of F){const b=r.skin.find(x=>x.mesh==='Body_Base');
    if(!r.drawable)issue('body-hidden',r,'Body_Base',false,true);
    for(const skin of r.skin){if(skin.added>.065*h)issue('edge-strain-over-stock',r,skin.edge.j,skin.edge,rnd(.065*h));
      if(skin.min<-.04)issue('skin-below-floor',r,skin.low[1],{v:skin.low[0],y:skin.min},-.04);}
    if(r.t<total){const sole=b.sole[1-i];if(!(sole.y<=.035*h))issue('support-sole-airborne',r,plant,sole,rnd(.035*h));}
    if(r.t<=last){const drift=xz(r.pose[plant],pre[plant]);if(drift>.095*h)issue('support-skid-from-stance',r,plant,rnd(drift),rnd(.095*h));}
    if(r.active){const drift=xz(r.pose[plant],active[0].pose[plant]);if(drift>.045*h)issue('support-skid-during-contact',r,plant,rnd(drift),rnd(.045*h));}
    for(const g of r.gear)if(!g.same||!g.finite||!g.drawables||g.error>.065*h)issue('mounted-equipment',r,g.n+'/'+g.anchor,g,rnd(.065*h));
    if(r.t>=total-1){const prev=r.t?F[r.t-1]:null;if(prev)maxDelta=Math.max(maxDelta,dist(r.pose[ankle],prev.pose[ankle]));}
  }
  const late=F.at(-1);if(late.guardMax>.065*h)issue('unrecovered-stock-stance',late,late.guardJoint,late.guardMax,rnd(.065*h));
  if(maxDelta>.14*h){const r=F.slice(total-1).find(r=>dist(r.pose[ankle],F[r.t-1].pose[ankle])>.14*h);issue('recovery-snap',r,ankle,rnd(dist(r.pose[ankle],F[r.t-1].pose[ankle])),rnd(.14*h));}
  const [folder,side,tFirst,tLast]=route[name],expected=`js/anim/local-motions-pack/${folder}/${c.actor}.json`;
  if(k!==side)issue('wrong-swing-foot',far,toe,k,side);
  const kickSample=r=>r.samples.find(([key,,joint])=>key===expected&&joint===side+'Leg.quaternion');
  let source=null,prev=null;for(const r of F.slice(0,total)){const sample=kickSample(r);if(!sample){issue('no-sampled-kick',r,side+'Leg',r.samples,expected);continue;}
    if(r.t>=first&&r.t<=last){const wanted=tFirst+(tLast-tFirst)*(r.t-first)/(last-first);if(Math.abs(sample[1]-wanted)>.012)issue('contact-source-time',r,side+'Leg',sample[1],wanted);}
    const [id,t]=sample;if(source&&id!==source)issue('changed-donor',r,k+'Leg',id,source);if(prev!==null&&t<prev-1e-6)issue('reversed-playhead',r,k+'Leg',t,prev);prev=t;source=id;}
  c.source=source;const clock=new Set(active.map(kickSample).filter(Boolean).map(x=>x[1]));if(clock.size<2)issue('frozen-active-playhead',active[0],k+'Leg',[...clock],'>=2 source times');
  for(const r of F.slice(total))if(kickSample(r))issue('kick-sampled-after-exit',r,k+'Leg',kickSample(r),'no kick donor');
}
const arg=process.argv.slice(2);assert.ok(arg.length<=1,'usage: node tools/playtest/kick-roster-fit.mjs [actor-id]');const selected=ROSTER.filter(f=>!arg.length||arg[0]===f.id);
assert.equal(ROSTER.length,15);assert.ok(selected.length,'unknown actor');const summary=[];
for(const def of selected){ram(.5);const result={id:def.id,cases:[],issues:[]},receipt=receipts.find(r=>r.id===def.id);const pack=await loadFighters([def]);const view=pack.views[0];
  try{assert.ok(view.bindPose&&view.height>0);assert.equal(assets[view.source],receipt.glb_sha256);result.body={path:view.source,sha256:assets[view.source],h:view.height};
    for(const face of [1,-1])for(const down of [false,true]){const relevant=names.filter(n=>!!NORMALS[n]&&!!NORMALS[n].crouch===down),defs=[];
      // Derive duration from the real weapon-scaled normal, not a hard-coded bank length.
      for(const n of relevant){const tmp=new Fighter(def,1,{audio:quiet});tmp.startNormal(n);defs.push(tmp.move);}if(!defs.length)continue;
      const stock=await control(def,view,face,receipt,down,Math.max(...defs.map(m=>m.total)));
      for(const m of defs){ram();const name=m.name,c={actor:def.id,name,face,first:m.startup+1,last:m.startup+m.active,total:m.total,frames:[],failures:[]};result.cases.push(c);let a,t=-1;
        try{const release=await releaseControl(def,view,face,receipt,down,m.total);a=await actor(def,view,face,receipt);const probes=a.skins.map(x=>skinProbe(x,view.height));for(let i=0;i<warm;i++)a.tick(down);c.pre=a.pose();
          for(t=0;t<m.total+tail;t++){if(t%8===0)ram();const d=a.tick(down,t===0?(name==='heavyKick'||name==='sweep'?'HK':'D'):undefined),f=a.f;
            if(t<m.total){assert.equal(f.move?.name,name,'ordinary button routing');assert.equal(f.mf,t);assert.equal(f.isActive(),t>=c.first&&t<=c.last);if(t===0){const b=f.hitbox();c.hitY=[b.y0,b.y1];}}
            else{assert.ok(f.free&&!f.move,'failed to return to an actionable stance');}
            const pose=a.pose(),ref=t<m.total?stock[t]:release[t-m.total];let guardMax=0,guardJoint='';for(const [j,p] of Object.entries(pose)){const e=dist(p,ref.pose[j]);if(e>guardMax){guardMax=e;guardJoint=j;}}
            const hitbox=f.isActive()?f.hitbox():null;c.frames.push({t,mf:f.move?f.mf:null,state:f.state,active:f.isActive(),hitbox,pose,guardMax:rnd(guardMax),guardJoint,samples:d,drawable:drawable(a.mesh),gear:a.equipment(),skin:probes.map((p,i)=>p(ref.edges[i],false,hitbox))});}
          judge(c,view.height);
        }catch(e){c.failures.push({gate:'case-error',frame:t,j:'simulation/visual',value:String(e)});}finally{a?.visual.dispose();}
      }
    }
    for(const face of [1,-1])for(const key of names)if(!result.cases.some(c=>c.face===face&&c.name===key))result.issues.push({face,name:key,gate:'missing move',frame:0});
    for(const face of [1,-1])for(const [light,heavy] of [['kick','heavyKick'],['crKick','sweep']]){const [a,b]=[light,heavy].map(n=>result.cases.find(c=>c.face===face&&c.name===n));if(!a?.strike||!b?.strike)continue;
      const rel=(c,r)=>r.pose[c.swing+'ToeBase'].map((v,i)=>v-c.pre[c.swing+'ToeBase'][i]);let delta=0,at=0;
      for(const u of [.35,.65,.85,1]){const j=Math.round(b.first*u),d=dist(rel(a,a.frames[Math.round(a.first*u)]),rel(b,b.frames[j]));if(d>delta){delta=d;at=j;}}
      if(delta<.055*view.height&&a.swing===b.swing)b.failures.push({frame:at,gate:'indistinguishable-from-'+light,j:b.swing+'ToeBase',value:rnd(delta),limit:rnd(.055*view.height)});}
  }finally{pack.dispose();}
  result.modules=modules;result.assets=Object.fromEntries(Object.entries(assets).filter(([p])=>!p.includes('local-motions-pack/')||p.endsWith('/manifest.json')||p.endsWith('/'+def.id+'.json')));
  result.minFreeGiB=rnd(minRAM);await writeFile(path.join(out,def.id+'.json'),JSON.stringify(result));
  const cases=result.cases.map(c=>({name:c.name,face:c.face,frames:c.frames.length,failures:c.failures.length,firstByGate:c.failures.filter((f,i,all)=>all.findIndex(g=>g.gate===f.gate)===i)}));
  summary.push({id:def.id,cases,issues:result.issues});console.log(def.id,JSON.stringify({cases:cases.map(c=>[c.name,c.face,c.failures]),issues:result.issues}));
  await writeFile(path.join(out,'summary.json'),JSON.stringify(summary,null,2));}
const cases=summary.reduce((s,r)=>s+r.cases.length,0),failures=summary.reduce((s,r)=>s+r.issues.length+r.cases.reduce((v,c)=>v+c.failures,0),0);
console.log(`${summary.length} actors, ${cases}/${selected.length*8} cases, ${failures} frame-level findings. ${out}`);if(failures||cases!==selected.length*8)process.exitCode=1;
