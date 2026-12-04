// CPU replay: node tools/playtest/standing-back.mjs sachiko (or chihaya).
// STRETCH_OUT=<external folder> stores a keyed receipt. STRETCH_PUBLIC=1 forces fallback.
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {createHash} from 'node:crypto';
import {mkdirSync,readFileSync,writeFileSync,renameSync,existsSync} from 'node:fs';
import {freemem} from 'node:os';
import {join,resolve,relative,sep,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href,file=fileURLToPath(import.meta.url);
const out=process.env.STRETCH_OUT&&resolve(process.env.STRETCH_OUT);if(out){const rel=relative(fileURLToPath(repo),out);assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep));mkdirSync(out,{recursive:true});}
const sha=x=>createHash('sha256').update(x).digest('hex'),pins={},pack=process.env.STRETCH_PUBLIC?'public':'installed';
if(process.argv[2])assert.match(process.argv[2],/^[a-z]+$/);
const put=(name,data)=>{const dest=join(out,name);writeFileSync(dest+'.tmp',JSON.stringify(data));renameSync(dest+'.tmp',dest);};
let minFree=Infinity;function ram(){minFree=Math.min(minFree,freemem()/2**30);assert.ok(minFree>8.4,`RAM reserve: ${minFree} GiB`);}
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){const m=n(u,c);if(u.startsWith(repo.href+'js/')&&m.source!=null)pins[u.slice(repo.href.length)]=sha(m.source);return m;}});
const {ROSTER}=await import('../../js/roster.js'),{NORMALS}=await import('../../js/fighter.js');
const actor=process.argv[2],def=ROSTER.find(d=>d.id===actor);assert.ok(def);ram();
const T=await import(three),Req=Request,origFetch=fetch,noop=new Proxy({projectileMesh:()=>new T.Group(),dropWeapon:()=>new T.Group()},{get:(o,k)=>o[k]??(()=>0)});
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return origFetch(req);assert.ok(u.href.startsWith(repo.href));if(pack==='public'&&u.href.includes('/local-motions-pack/'))return new Response(null,{status:404});try{ram();const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{loadFighters}=await import('../../js/live-fighter.js'),{Showcase}=await import('../../js/showcase.js');
const hydrate=async()=>{for(let i=0;i<6;i++)await new Promise(setImmediate);};
const assets=await loadFighters([def]),view=assets.views[0];assert.ok(view.bindPose);const hsh=sha(readFileSync(file)),v=()=>new T.Vector3();
const {restoreStandingBack,applyStandingBack}=await import('../../js/anim/standing-back.js');
assert.ok(['chihaya','sachiko'].includes(actor));const deg=T.MathUtils.radToDeg,rez={},v3=()=>new T.Vector3();const trace=[],errors=[];
for(const face of [1,-1])for(const kit of ['stock','disarmed']){
 const input={cur:{1:{},2:{}},prev:{},pressed(i,k){return !!this.cur[i][k]&&!this.prev[i]?.[k];},rumble(){}};
 const m=new Match({p1:def,p2:def,timer:99,rounds:2,cpu:{}},{input,scene:new T.Scene(),camera:new T.PerspectiveCamera(36,16/9,.1,900),fx:noop,hud:noop,audio:noop,visuals:{views:[view,view],dispose(){}}});try{
 await hydrate();const [f,b]=m.f,s=m.sprites[0],get=n=>s.model.getObjectByName(n),h=get('Hips'),sp=get('Spine'),mi=get('Spine1'),ch=get('Spine2'),sc=['Left','Right'].map(k=>get(k+'Shoulder')), gear=actor==='sachiko'?get('Held_Tetsubo'):get('Held_Tanto')||get('Held_Kodachi')||get('Held_Katana');assert.ok(gear);
 const sk=get('Body_Base').skeleton,bind=n=>v3().setFromMatrixPosition(sk.boneInverses[sk.bones.indexOf(n)].clone().invert());const restTop=bind(sc[0]).lerp(bind(sc[1]),.5),local=(n,p=h.parent)=>{const q=new T.Quaternion();for(let x=n;x&&x!==p;x=x.parent)q.premultiply(x.quaternion);return q;},w=n=>n.getWorldPosition(v3());
 // Only distinguish a free hand from a grip when the actual posed hand skin
 // is positively separated from BOTH blade and sheath. Bound in prop space;
 // overlapping boxes fail closed. Never exempt the gripping right hand.
 const body=get('Body_Base'),geo=body.geometry,si=geo.attributes.skinIndex,sw=geo.attributes.skinWeight;
 const handVerts=new Set();if(actor==='chihaya'){
   const hand=Array.from({length:si.count},(_,i)=>[0,1,2,3].some(k=>sw.getComponent(i,k)>.05&&/^LeftHand/.test(sk.bones[si.getComponent(i,k)].name)));
   const ix=geo.index;for(let i=0;i<ix.count;i+=3){const tri=[ix.getX(i),ix.getX(i+1),ix.getX(i+2)];if(tri.some(j=>hand[j]))tri.forEach(j=>handVerts.add(j));}}
 const props=[];for(const g of [gear,get('Hip_Saya')].filter(Boolean))g.traverse(o=>{if(o.isMesh){if(!o.geometry.boundingBox)o.geometry.computeBoundingBox();props.push(o);}});
 function handClearance(){const pts=[...handVerts].map(i=>body.getVertexPosition(i,v3()).applyMatrix4(body.matrixWorld));let gap=Infinity;
   for(const obj of props){const box=new T.Box3(),inv=obj.matrixWorld.clone().invert(),p=v3();for(const pt of pts)box.expandByPoint(p.copy(pt).applyMatrix4(inv));const b=obj.geometry.boundingBox,d=['x','y','z'].map(k=>Math.max(0,b.min[k]-box.max[k],box.min[k]-b.max[k]));gap=Math.min(gap,Math.hypot(...d)*Math.min(...obj.getWorldScale(v3()).toArray().map(Math.abs)));}return gap;}
 const protectedNodes=['LeftFoot','RightFoot','LeftToeBase','RightToeBase','Head','LeftHand','RightHand','Hip_Saya'].map(get).filter(Boolean);const snap=()=>({pitch:deg(Math.atan2(f.facing*(w(sc[0]).lerp(w(sc[1]),.5).x-w(h).x),w(sc[0]).lerp(w(sc[1]),.5).y-w(h).y)),waist:local(ch,h),head:local(get('Head')).normalize(),hands:['Left','Right'].map(k=>gear.worldToLocal(w(get(k+'Hand')))),prop:gear.matrixWorld.clone(),prot:protectedNodes.map(n=>[n.name,n.matrixWorld.clone()]),trunk:[h,sp,mi,ch,...sc].map(n=>n.matrixWorld.clone())});
 let tag='',n=0;const fw=face===1?'right':'left',bk=face===1?'left':'right';const step=(one={},two={})=>{input.prev=input.cur;input.cur={1:one,2:two};m.step();check();};
 function check(){if(++n%30===0)ram();s.root.updateMatrixWorld(true);const on=m.phase==='fight'&&f.hp>0&&!m.grasp&&f.grounded&&!f.crouching&&!f.move?.air&&['idle','walk','blockstun','attack'].includes(f.state);const a=snap(),angle=q=>deg(2*Math.atan2(q.y,q.w)),waist=angle(a.waist),signed=((waist+540)%360)-180, tilt=p=>deg(Math.atan2(f.facing*p.x,p.y));
 // Per rig's curved bind links, subtract the rest chord in the measured chest
 // attitude, then add actual overall inclination: a counterbent lower and upper
 // back cannot cancel in this comparison. Also measure intervertebral rotation.
 const rr=local(ch),frame=d=>{const x=d.applyQuaternion(rr);return h.parent.localToWorld(x).sub(h.parent.localToWorld(v3()));},base=tilt(frame(restTop.clone().sub(bind(h)))),lo=tilt(w(mi).sub(w(h)))-tilt(frame(bind(mi).sub(bind(h))))+base,hi=tilt(w(sc[0]).lerp(w(sc[1]),.5).sub(w(mi)))-tilt(frame(restTop.clone().sub(bind(mi))))+base;
 restoreStandingBack(m);s.root.updateMatrixWorld(true);const old=snap();const freeProbe=on&&!f.disarmed&&actor==='chihaya'&&a.hands[0].distanceTo(old.hands[0])>.0001;const gapBefore=freeProbe?handClearance():null;applyStandingBack(m);s.root.updateMatrixWorld(true);const gapAfter=freeProbe?handClearance():null;
 const diff=(a,b)=>Math.max(...a.elements.map((v,i)=>Math.abs(v-b.elements[i]))),pe=a.prot.map(([name,mat],i)=>[name,diff(mat,old.prot[i][1])]);const max=(arr)=>Math.max(0,...arr);const frameId=`${tag}:${f.state}:${f.move?.name||''}:${f.mf}:${f.sf}`;const key=[face,kit,tag,f.state,f.move?.name||'',on?'on':'off'].join('/');const row=rez[key]??={n:0,min:{},max:{},at:{}};row.n++;const bindUp=n=>{const v=v3().set(0,1,0).applyQuaternion(local(n));return tilt(h.parent.localToWorld(v).sub(h.parent.localToWorld(v3())));};const delta=(a,b)=>((a-b+540)%360)-180;
 const vals={lumbarFlex:delta(bindUp(mi),bindUp(sp)),upperFlex:delta(bindUp(ch),bindUp(mi)),hipLumbar:delta(bindUp(sp),bindUp(h)),pitch:a.pitch,twist:signed,lower:lo,upper:hi,rawPitch:old.pitch,feet:max(pe.filter(([k])=>/Foot|Toe/.test(k)).map(x=>x[1])),headAngle:deg(a.head.clone().invert().multiply(old.head).normalize().angleTo(new T.Quaternion())),hands:max(pe.filter(([k])=>/Hand/.test(k)).map(x=>x[1])),grip:max(a.hands.map((p,i)=>p.distanceTo(old.hands[i]))),sheath:max(pe.filter(([k])=>k==='Hip_Saya').map(x=>x[1])),gripL:a.hands[0].distanceTo(old.hands[0]),gripR:a.hands[1].distanceTo(old.hands[1]),facing:f.facing,prop:diff(a.prop,old.prop),exclude:max(a.trunk.map((p,i)=>diff(p,old.trunk[i])))};if(freeProbe){vals.freeBefore=gapBefore;vals.freeAfter=gapAfter;row.freeChecks=(row.freeChecks||0)+1;}for(const [k,v] of Object.entries(vals)){if(!Number.isFinite(v))throw Error(frameId+k);row.min[k]=Math.min(row.min[k]??Infinity,v);if(v>(row.max[k]??-Infinity)){row.max[k]=v;row.at[k]=frameId;}}
 if((on&&(a.pitch<-.001||a.pitch>10.001||Math.abs(signed)>10.001||vals.hipLumbar<-.01||vals.lumbarFlex<-.01||vals.upperFlex<-.01||lo<-.01||lo>10.01||hi<-.01||hi>10.01||vals.feet>1e-5||vals.sheath>1e-5||vals.headAngle>.01||(!f.disarmed&&(vals.gripR>.0001 || (actor==='sachiko' && vals.gripL>.0001) || (freeProbe && Math.min(gapBefore,gapAfter)<.025)))))||(!on&&vals.exclude>1e-5)){if(errors.length<30)errors.push({face,kit,frameId,on,...vals});}}
 function reset(){restoreStandingBack(m);m.phase='fight';m.pf=100;m.freeze=0;m.grasp=null;for(const x of m.f){x.reset(x===f?-face*2:face*2);x.facing=x===f?face:-face;x.toNeutral();x.emoteCue=null;}f.disarmed=kit==='disarmed';input.cur={1:{},2:{}};m.render();}
 reset();tag='idle';for(let i=0;i<70;i++)step();for(const x of [-1,0,1])for(const z of [-1,0,1])if(x||z){tag=`walk${x}:${z}`;for(let i=0;i<32;i++)step({...x&&{[x>0?fw:bk]:true},depth:z});for(let i=0;i<6;i++)step();}
 tag='turn';reset();f.z=-.85;b.z=.85;f.x=-.28*face;b.x=.28*face;for(let i=0;i<54;i++)step({[fw]:true});
 tag='standingGuard';reset();b.x=f.x+face*.8;b.startNormal('medium');for(let i=0;i<40;i++)step({[bk]:true});
 for(const [name,begin] of [...Object.keys(NORMALS).map(n=>[n,()=>f.startNormal(n)]),...def.specials.flatMap(z=>(z.btn==='S'?[0,1,2]:[1]).map(i=>[z.id+':'+i,()=>f.startSpecial(z,i,false)])),[def.super.id,()=>f.startSpecial(def.super,2,true)]]){tag=name;reset();if(NORMALS[name]?.air){step({up:true});step();}begin();checkAfterRender();const ticks=(f.move?.total||40)+12;for(let i=0;i<ticks;i++)step();}
 tag='heavyContact';reset();b.x=f.x+face*.62;f.startNormal('heavy');checkAfterRender();let hit=false;for(let i=0;i<80;i++){step();hit||=b.hp<b.maxHp;}assert.ok(hit,'Heavy must land');
 function checkAfterRender(){m.render();check();}for(const [k,cmd] of [['crouch',{down:true}],['roll',{evade:true,[fw]:true}],['dodge',{evade:true,depth:1}]]){tag=k;reset();step(cmd);for(let i=0;i<50;i++)step(k==='crouch'?cmd:{});}
 }finally{m.dispose();}}
assets.dispose();const result={actor,pack,rows:rez,errors,pins,minFree};if(out)put(`${actor}-${pack}.json`,result);console.log(actor,pack,'keys',Object.keys(rez).length,'bad examples',errors.length,JSON.stringify(errors.slice(0,1)));assert.equal(errors.length,0);
