// Node 24+. Socketless real Match / installed motion pack. No feature imports or pose overrides.
// GAZE_OUT=<new external directory> [GAZE_BASELINE=<stock output>] node tools/playtest/opponent-gaze-roster.mjs [fighter-id]
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {setImmediate as turn} from 'node:timers/promises';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const out=process.env.GAZE_OUT,base=process.env.GAZE_BASELINE;
if(out){const rel=path.relative(fileURLToPath(repo),path.resolve(out));assert.ok(path.isAbsolute(rel)||rel.startsWith('..'+path.sep),'external evidence only');mkdirSync(out,{recursive:true});}
function save(name,data){if(out)writeFileSync(path.join(out,name),typeof data==='string'?data:JSON.stringify(data),{flag:'wx'});}
const modules={},assets={},sha=b=>createHash('sha256').update(b).digest('hex'),hash=j=>sha(JSON.stringify(j));
let minGiB=Infinity;function ram(margin=0){const gb=freemem()/2**30;minGiB=Math.min(minGiB,gb);assert.ok(gb>=8+margin,`RAM floor: ${gb} GiB`);}
// Exact pre-feature Match blob. Keep current installed bodies, clips, loader and any unrelated local fixes.
// GAZE_STOCK=1 is a negative control and must return red. Never check out or write production files.
const stock=process.env.GAZE_STOCK==='1'?execFileSync('git',['cat-file','blob','63cef51e17ed4ea97a28a84cd081b3949be62ac1'],{cwd:fileURLToPath(repo)}):null;
ram(.55);registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){let m=n(u,c);if(stock&&u===repo.href+'js/game.js')m={...m,source:stock};if(m.source&&u.startsWith(repo.href)&&(u.includes('/js/')||u.includes('/vendor/')))modules[u.slice(repo.href.length)]=sha(m.source);return m;}});
const T=await import(three),Req=Request,fetch0=fetch;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return fetch0(req);assert.ok(u.href.startsWith(repo.href),'nonlocal fetch');ram(.25);try{const buf=readFileSync(u);assets[decodeURIComponent(u.href.slice(repo.href.length))]=sha(buf);return new Response(buf);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{ROSTER,BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const requested=process.argv[2],roster=requested?[BY_ID[requested]]:ROSTER;assert.ok(roster.every(Boolean));
const receipt=JSON.parse(readFileSync(new URL('art/True3d/roster-receipt.json',repo))).fighters;
assert.deepEqual(ROSTER.map(d=>d.id).sort(),receipt.map(d=>d.id).sort());
const quiet=new Proxy({},{get:()=>()=>0}),v=()=>new T.Vector3(),pos=b=>b.getWorldPosition(v()),D=180/Math.PI;
const yaw=(v,f)=>D*Math.atan2(v[2],f*v[0]),pitch=v=>D*Math.atan2(v[1],Math.hypot(v[0],v[2])),wrap=x=>(x+540)%360-180;
const med=a=>{assert.ok(a.length);return [...a].sort((x,y)=>x-y)[Math.floor(a.length/2)];};
const angle=(a,b)=>Math.acos(Math.max(-1,Math.min(1,a.reduce((s,x,j)=>s+x*b[j],0)/(Math.hypot(...a)*Math.hypot(...b)))))*D;
const collect=process.env.GAZE_COLLECT==='1', collected={};
const failures=[],scores=[];function expect(ok,message){if(!ok)failures.push(message);}
const meta={walk:'forward 18 ticks, retreat 14, depth travel 14',medium:'B, isolated whiff',trials:['target walks to -z then stands','target walks to +z then stands','target walks to +z then crouches'],behind:'opponent translated behind at medium mf=1 while facing locked; synthetic crossing',protected:'Sachiko Heavy hit and whiff; Yasurugi standing recoil from Sachiko B, knockdown from crouching C. Hashes cover actual bones and mounted prop, not skin or pixel approval.'};
// Anatomical forward in each installed GLB bind pose: transverse shoulder line crossed with up.
// Disambiguate against this same body's ankles-to-toes; convert to Head local BEFORE posing.
function bindAxis(body){body.updateMatrixWorld(true);const get=n=>pos(body.getObjectByName(n)),h=body.getObjectByName('Head');const up=get('Head').sub(get('Hips')).setZ(0).setX(0).normalize(),left=get('LeftShoulder').sub(get('RightShoulder'));left.y=0;
 const f=left.cross(up).normalize(),toes=['Left','Right'].map(s=>get(s+'ToeBase').sub(get(s+'Foot')));assert.ok(toes.every(t=>t.dot(f)>0),'GLB front inconsistent with toes');return f.transformDirection(h.matrixWorld.clone().invert());}
const arr=o=>o.matrixWorld.elements; const mats=objects=>{const h=createHash('sha256');for(const o of objects)h.update(Buffer.from(Float64Array.from(arr(o)).buffer));return h.digest('hex');};
async function match(defs,views,face,fn){const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},timer:0},{input,visuals:{views,dispose(){}},scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:quiet,hud:quiet,fx:quiet});
 try{await turn();await turn();m.phase='fight';m.pf=100;m.f.forEach((f,i)=>{f.toNeutral();f.facing=i?-face:face;f.x=(i?1:-1)*face*1.6;});m.render();const tick=(k={},l={})=>{ram();input.prev=input.cur;input.cur={1:k,2:l};m.step();};return await fn(m,tick);}finally{m.dispose();}}
function probe(m,axis){const [a,b]=m.f,[av,bv]=m.sprites,head=av.model.getObjectByName('Head'),other=bv.model.getObjectByName('Head'),mesh=av.model.getObjectByName('Body_Base');assert.ok(mesh?.isSkinnedMesh&&head?.isBone&&other?.isBone);
 const bones=mesh.skeleton.bones,gear=[];av.model.traverse(o=>{if(/^(Held_|Hip_Saya$)/.test(o.name))gear.push(o);});const neck=av.model.getObjectByName('Neck');const ctrl=[av.root,av.model,...bones.filter(b=>{for(let n=b;n;n=n.parent)if(n===neck)return false;return true;}),...gear];
 return (label,t,protectedPose=false)=>{av.root.updateMatrixWorld(true);bv.root.updateMatrixWorld(true);const dir=axis.clone().transformDirection(head.matrixWorld).toArray(),at=pos(head),target=pos(other).sub(at), key=[a.state,a.move?.name??'',a.mf,a.sf,a.facing,m.pf,m.hitstop,a.x,a.y,a.z,a.hp,a.frame];return {label,t,key,dir,head:at.toArray(),target:target.toArray(),other:[b.state,b.x,b.y,b.z,b.hp],control:mats(ctrl),attackerNeck:protectedPose?other.parent.quaternion.toArray():undefined,protected:protectedPose?mats([...bones,...gear]):undefined};};}
async function trial(def,view,otherView,axis,face,sign,crouch){return match([def,BY_ID.yasurugi],[view,otherView],face,(m,tick)=>{const shot=probe(m,axis),rows=[];const forward=face>0?'right':'left',back=face>0?'left':'right',k2=crouch?{down:true}:{};
 for(let t=0;t<32;t++)tick({},{depth:sign});for(let t=0;t<12;t++)tick({},k2);
 for(const [name,key,count] of [['advance',{[forward]:true},18],['retreat',{[back]:true},14],['depth',{depth:.6},14],['rest',{},18],['medium',{},36],['spin',{},51],['behind',{},30]])for(let t=0;t<count;t++){
   if(name==='behind'&&t===2)m.f[1].x=m.f[0].x-2*face;
   if(out&&def.id==='yasurugi'&&face===1&&sign===-1&&!crouch&&name==='advance'&&t===0){const mesh=m.sprites[0].model.getObjectByName('Body_Base');save('walk-topology.json',Array.from(mesh.geometry.index.array));}
   const keys=t===0&&['medium','behind'].includes(name)?{B:true}:name==='spin'?(t===0?{down:true,hkPressed:true}:{down:true}):key;tick(keys,k2);if(name!=='rest')rows.push(shot(name,t));
   if(out&&def.id==='yasurugi'&&face===1&&sign===-1&&!crouch&&name==='advance'&&t%2===0){const mesh=m.sprites[0].model.getObjectByName('Body_Base'),pts=new Float32Array(mesh.geometry.attributes.position.count*3),at=v();for(let i=0;i<pts.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=m.f[0].x;at.z-=m.f[0].z;at.toArray(pts,i*3);}writeFileSync(path.join(out,`walk-${t}.f32`),Buffer.from(pts.buffer),{flag:'wx'});}}
 return rows;});}
function score(def,face,trials,prior){const [lo,hi,low]=trials,id=def.id;for(let i=0;i<lo.length;i++){for(const row of [hi[i],low[i]]){assert.deepEqual(row.key,lo[i].key,`${id} ${face}: actor simulation differs between target branches at ${row.label}:${row.t}`);assert.equal(row.control,lo[i].control,`${id}: non-head pose differs across branches ${row.label} ${row.t}`);}}
 let walk;prior??=trials;for(const label of ['advance','retreat','depth','medium','behind','spin']){const ids=lo.map((r,i)=>[r,i]).filter(([r])=>r.label===label&&(label==='medium'?r.key[0]==='attack'&&r.key[1]==='medium'&&r.key[2]>=3&&r.key[2]<=17:label==='behind'?r.key[0]==='attack'&&r.t>=17:label==='spin'?r.key[0]==='attack'&&r.key[1]==='sweep':r.t>=4)).map(x=>x[1]);assert.ok(ids.length>=5,`${id} ${label} scored phases`);
   if(['advance','retreat','depth'].includes(label))assert.ok(ids.every(i=>lo[i].key[0]==='walk'));
   const dy=ids.map(i=>wrap(yaw(hi[i].dir,face)-yaw(lo[i].dir,face))),dp=ids.map(i=>pitch(hi[i].dir)-pitch(low[i].dir)),yawResponse=med(dy),pitchResponse=med(dp);
   let gain,improvements,depthSeparation,crouchSeparation;
   if(label!=='behind'&&label!=='spin'){assert.ok(ids.every(i=>hi[i].other[3]-lo[i].other[3]>1&&low[i].other[0]==='crouch'));const targetYaw=med(ids.map(i=>wrap(yaw(hi[i].target,face)-yaw(lo[i].target,face)))),targetPitch=med(ids.map(i=>pitch(hi[i].target)-pitch(low[i].target)));assert.ok(targetYaw>10&&targetPitch>1,`degenerate targets ${id} ${label} ${targetPitch}`);
     // Do not require signed inter-trial yaw for two targets on the SAME side of the
     // authored face: the further target may legitimately fade. Check actual 3D error
     // against each branch's uncorrected target, not magnitude or joint motion alone.
     improvements=trials.map((rr,k)=>med(ids.map(i=>angle(prior[k][i].dir,prior[k][i].target)-angle(rr[i].dir,prior[k][i].target))));
     gain=Math.max(...trials.map((rr,k)=>med(ids.map(i=>angle(rr[i].dir,prior[k][i].dir)))));
     depthSeparation=med(ids.map(i=>angle(hi[i].dir,lo[i].dir)));
     crouchSeparation=med(ids.map(i=>angle(hi[i].dir,low[i].dir)));
     const attack=label==='medium';
     expect(depthSeparation>(attack?.5:2)&&crouchSeparation>.12,`${id}/${face}/${label}: identical or negligible response to varying target`);
     expect(Math.max(...improvements)>(attack?1:3)&&Math.min(...improvements)>-.25,`${id}/${face}/${label}: failed to improve actor-to-target angle [${improvements}]`);
     if(!attack||id==='yasurugi')expect(pitchResponse>(attack?.03:.12),`${id}/${face}/${label}: did not lower head for crouch`);
     if(label==='advance')walk=gain;if(attack)expect(gain<walk,`${id}/${face}: normal aim exceeded walking correction`);}
   if(label==='behind'){assert.ok(ids.every(i=>(hi[i].other[1]-hi[i].key[7])*face<0));expect(Math.max(...dy.map(Math.abs))<2,`${id}/${face} failed to fade behind`);}
   scores.push({id,face,label,frames:ids.length,gain,improvements,depthSeparation,crouchSeparation,yawResponse,pitchResponse,maxAbsYawResponse:Math.max(...dy.map(Math.abs))});}
 if(prior)for(let k=0;k<trials.length;k++)for(let i=0;i<lo.length;i++){const a=trials[k][i],b=prior[k][i];assert.deepEqual(a.key,b.key);assert.equal(a.control,b.control,`${id} baseline pose control ${a.label}:${a.t}`);const diff=angle(a.dir,b.dir);expect(diff<65,`${id}/${face} backward correction ${a.label}:${a.t} ${diff}`);
   if(i&&a.label===trials[k][i-1].label){const extraStep=angle(a.dir,trials[k][i-1].dir)-angle(b.dir,prior[k][i-1].dir);expect(extraStep<15,`${id}/${face}: added per-tick head snap ${a.label}:${a.t}: ${extraStep.toFixed(2)} deg`);}
   if(id==='chihaya'&&a.label==='spin'&&[12,13,14].includes(a.t))assert.ok(b.key[1]==='sweep'&&b.dir[0]*face<-.65,'lost the pinned away-facing sweep');
   if(a.label==='spin'&&a.key[0]==='attack'&&b.dir[0]*face<-.65)expect(diff<5,`${id}/${face} away-facing sweep frame ${a.t}: ${diff.toFixed(2)}° correction`);}}
async function protection(def,views,axis,face){return match([def,def.id==='yasurugi'?BY_ID.sachiko:def],views,face,(m,tick)=>{const shot=probe(m,axis),rows=[];const [a,b]=m.f;for(let i=0;i<24;i++)tick();for(const name of (def.id==='sachiko'?['heavy-whiff','heavy-hit']:['recoil','knockdown'])){a.x=-face*(name==='heavy-whiff'?2:.39);b.x=-a.x;a.z=b.z=0;const hp=b.hp;
 for(let t=0;t<95;t++){const own=name.startsWith('heavy')&&t===0?{C:true}:{},opp=t===0&&name==='recoil'?{B:true}:t===0&&name==='knockdown'?{down:true,C:true}:{};tick(own,opp);if((name.startsWith('heavy')&&a.state==='attack')||(!name.startsWith('heavy')&&['hitstun','knockdown','down','getup'].includes(a.state)))rows.push(shot(name,t,true));}
 const samples=rows.filter(r=>r.label===name);if(name.startsWith('heavy')){assert.ok(samples.every(r=>r.key[1]==='heavy'));assert.ok(samples[0].key[2]===0&&samples.at(-1).key[2]>=42);assert.equal(samples.some(r=>r.other[4]<hp),name==='heavy-hit');}else assert.ok(samples.some(r=>r.key[0]===(name==='recoil'?'hitstun':'knockdown')));if(name!=='heavy-whiff')assert.ok(samples.some(r=>r.key[6]>0));}return rows;});}
// Golden protected sequence: each local CPU step of the approved attack/reaction,
// including startup, impact holds, recovery, every world joint and the mounted weapon.
const approved={yasurugi:['5d9de58a6e0fe0326ab4371e7cf1eee5ec8bcdc08e499904a7364a10c4f67832','2456aeaea12e9b38af954b2cc738ce19f56bce77660a5885984f58c6145bec98'],sachiko:['db9ccfae2288a7deb5081796eb5b736c01c63279fa4710d34f774924a056b65f','0b94cf353852183eb87c817bac8f714b03ed9af4a616686aa4dd1c3b07943fbb']};
function protectedCheck(def,face,live,old){
 const sig=rr=>rr.map(r=>[r.label,r.t,r.key,r.protected]);
 assert.equal(hash(sig(live)),approved[def.id][face===1?0:1],`approved whole-bout ${def.id} samples`);
 if(!old)return;assert.deepEqual(sig(live),sig(old));
 if(def.id!=='yasurugi')return;
 const q=a=>new T.Quaternion().fromArray(a).normalize();let held=0,nonzero=false,previous;
 for(let i=0;i<live.length;i++){
   // The hitter is allowed to aim: compare only its extra neck rotation against
   // the corresponding authored tick; do not freeze native recoil or hit-shake.
   const r=live[i],delta=q(r.attackerNeck).multiply(q(old[i].attackerNeck).invert());
   if(i&&r.label==='recoil'&&r.key[5]===live[i-1].key[5]){held++;nonzero||=delta.angleTo(new T.Quaternion())>.0001;assert.ok(delta.angleTo(previous)*D<.1,'gaze accumulated during real impact hitstop');}previous=delta;
 }assert.ok(held>=4&&nonzero,'positive normal-attack correction held at contact');
}
function motionPlot(before,after){const series=[before,after].filter(Boolean).map(rr=>rr.filter(r=>r.label==='advance'));const lines=series.map((rr,i)=>`<polyline fill="none" stroke="${['#26718c','#b64a13'][series.length===1?0:i]}" stroke-width="3" points="${rr.map((r,t)=>`${52+t*20},${140-yaw(r.dir,1)}`).join(' ')}"/>`);return `<svg xmlns="http://www.w3.org/2000/svg" width="490" height="245" viewBox="0 0 490 245"><rect width="490" height="245" fill="white"/><g font-family="sans-serif" fill="#222"><text x="18" y="24">Yasurugi · forward walk · −Z opponent · facing +X</text><text x="18" y="46">World skull heading (degrees toward +Z)</text>${[0,30,60,90,-30].map(d=>`<path d="M48 ${140-d} h350" stroke="#ddd"/><text x="8" y="${144-d}">${d}</text>`).join('')}${lines.join('')}<text x="50" y="202">1</text><text x="362" y="202">18 ticks</text><text x="50" y="232" fill="#26718c">${before?'Stock':'Installed'}</text>${before?'<text x="156" y="232" fill="#b64a13">Installed</text>':''}</g></svg>`;}
for(const def of roster){ram(.55);const auto=!stock&&!base?JSON.parse(execFileSync(process.execPath,[fileURLToPath(import.meta.url),def.id],{encoding:'utf8',maxBuffer:8*2**20,env:{...process.env,GAZE_OUT:'',GAZE_STOCK:'1',GAZE_COLLECT:'1'}})):null;
 const defs=def.id==='yasurugi'?[def,BY_ID.sachiko]:[def,BY_ID.yasurugi],source=await loadFighters(defs);try{const view=source.views[0],axis=bindAxis(view.body),rec=receipt.find(f=>f.id===def.id);assert.ok(view.bindPose);assert.equal(assets['art/True3d/'+rec.file],rec.glb_sha256);
 for(const face of [1,-1]){const file=`${def.id}-${face}.json`,old=base?JSON.parse(readFileSync(path.join(base,file))):auto?.[face],trials=[];for(const [sign,c] of [[-1,false],[1,false],[1,true]])trials.push(await trial(def,view,def.id==='yasurugi'?view:source.views[1],axis,face,sign,c));let protectedRows=[];
 if(['yasurugi','sachiko'].includes(def.id)){protectedRows=await protection(def,[view,def.id==='yasurugi'?source.views[1]:view],axis,face);protectedCheck(def,face,protectedRows,old?.protectedRows);}
 if(collect)collected[face]={trials,protectedRows};save(file,{axis:axis.toArray(),trials,protectedRows});if(def.id==='yasurugi'&&face===1)save('walk-heading.svg',motionPlot(old?.trials[0],trials[0]));score(def,face,trials,old?.trials);}
 if(!collect)console.log(`${def.id}: both facings sampled`);}finally{source.dispose();}}
if(base){const s=JSON.parse(readFileSync(path.join(base,'summary.json')));assert.equal(s.stock,true,'baseline must be a stock run');for(const [key,v] of Object.entries(assets))assert.equal(v,s.assets[key],`asset drift: ${key}`);for(const [key,v] of Object.entries(s.modules))if(key!=='js/game.js')assert.equal(modules[key],v,`dependency drift: ${key}`);}
if(collect){console.log(JSON.stringify(collected));}else{save('summary.json',{meta,stock:!!stock,roster:roster.map(d=>d.id),modules,assets,minGiB,scores,failures,baseline:base??null});console.log(`${roster.length} fighters, ${scores.length} case/facing summaries; min available RAM ${minGiB.toFixed(2)} GiB; ${failures.length} failed gates.`);if(failures.length){console.error(failures.slice(0,12).join('\n'));process.exitCode=1;}}
