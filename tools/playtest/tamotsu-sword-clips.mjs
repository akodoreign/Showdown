// Node 24+. Run directly (installed pack), or TAMOTSU_NO_SWORD=1 to force a missing manifest.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {registerHooks} from 'node:module';
const root=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',root).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const T=await import(three),blobFetch=fetch,missing=process.env.TAMOTSU_NO_SWORD==='1';
const hash=b=>createHash('sha256').update(b).digest('hex');
Object.assign(globalThis,{self:globalThis,location:{href:root.href},ProgressEvent:class{},
 Request:class extends Request{constructor(u,o){super(typeof u==='string'?new URL(u,root):u,o);}},
 createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>new Proxy({},{get:(_,k)=>/Gradient$/.test(k)?()=>({addColorStop(){}}):()=>{}})})},
 async fetch(req){const u=new URL(req.url??req,root);if(u.protocol==='blob:')return blobFetch(req);assert.ok(u.href.startsWith(root.href));
  if(missing&&u.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
  try{return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js');
const {loadFighters}=await import('../../js/live-fighter.js'),{FX}=await import('../../js/fx.js');
const defs=[BY_ID.tamotsu,BY_ID.yasurugi],visuals=await loadFighters(defs),noop=new Proxy({},{get:()=>()=>0});
const meshList=o=>{const a=[];o?.traverse(m=>{if(m.isMesh)a.push(m);});return a;};
function fixture(){const scene=new T.Scene(),input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return this.cur[p][k]&&!this.prev[p][k];},rumble(){}},slashes=[];
 const fx=new Proxy({scene,unitPlane:new T.PlaneGeometry(),projectileMesh:FX.prototype.projectileMesh,dressProjectile:FX.prototype.dressProjectile,slash(f){slashes.push([f.side,f.move.name,f.mf]);},dropWeapon(){const o=new T.Group();scene.add(o);return o;}},{get:(o,k)=>o[k]??noop[k]});
 const m=new Match({p1:defs[0],p2:defs[1],arena:'kakita_garden',training:true,cpu:{},timer:0},{scene,camera:new T.PerspectiveCamera(32,16/9,.1,100),input,visuals,fx,audio:noop,hud:noop});
 const [a,b]=m.f, model=m.sprites[0].model,get=n=>model.getObjectByName(n);
 return {m,a,b,model,get,scene,slashes,async tick(raw={},other={}){input.prev=input.cur;input.cur={1:raw,2:other};m.step();await new Promise(setImmediate);scene.updateMatrixWorld(true);}};}
const v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z), pos=o=>o.getWorldPosition(v());
async function reset(q,face,gap){q.m.startRound();q.m.slow=q.m.freeze=q.m.hitstop=0;q.a.x=-face*gap/2;q.b.x=face*gap/2;q.a.facing=face;q.b.facing=-face;
 for(let i=0;i<130;i++)await q.tick();assert.equal(q.a.facing,face);assert.equal(q.a.state,'idle');}
const {localMotions,nativeRecord,nativePose}=await import('../../js/anim/local-motions.js');
const library=await localMotions(),available=library.length>0;
const body=hash(readFileSync(new URL('art/True3d/tamotsu/tamotsu_base.glb',root)));
const inward=['stable-sword-inward-slash',1.183333,1.24,'4c683fabd0b1593f54d6bca2d804dc7012cea9ab5603a4eb22e2598974917734',.8],
 outward=['stable-sword-outward-slash',.90,.97,'27a5a5c03f072a49c77cabf35899a2a8a038dede8b0ea2b25ffdc4f7fd64685d',.44],
 combo=['one-hand-sword-combo',3.016667,3.10,'3f7ea043c4e6abee4a50e059732e288af2100330329eb7bab9252d2577205a0b',.55];
const cases={light:['A',inward],medium:['B',outward],heavy:['C',combo],crLight:['A',inward],crMedium:['B',outward],crHeavy:['C',combo],jLight:['A',inward],jHeavy:['C',combo]};
const signature=['Spine','Spine1','Spine2','Neck','Head','LeftShoulder','LeftArm','LeftForeArm','RightShoulder'];
const mirrors=new Map();let ticks=0,activeTicks=0;
for(const face of [1,-1]){const q=fixture(),ref=fixture(),rs=ref.m.sprites[0],ss=q.m.sprites[0],poses=new Map();
try{
 for(const spec of [inward,outward,combo])if(available){const [folder,,,source]=spec,row=library.find(e=>e.folder===folder);
  const rec=await nativeRecord(row,'tamotsu');assert.equal(rec.source.sha256,source);assert.equal(rec.targetSha256,body);assert.equal(rec.clip.tracks.length,63);
  assert.equal(rec.source.action,'Armature|mixamo.com|Layer0');poses.set(folder,nativePose(rs,rec));}
 const blade=q.get('Held_Scimitar'),art=meshList(blade)[0],points=art.geometry.attributes.position,tip=v();let best=Infinity;
 for(let i=0;i<points.count;i++){const p=v().fromBufferAttribute(points,i),d=p.distanceToSquared(v(-.876,-.989,-.014));if(d<best){tip.copy(p);best=d;}}
 for(const [name,[key,[folder,start,end,,yaw]]] of Object.entries(cases)){
  await reset(q,face,6.8);const air=name.startsWith('j'),low=name.startsWith('cr');if(air||low)await q.tick(air?{up:true}:{down:true});
  await q.tick({[key]:true,down:low});assert.equal(q.a.move?.name,name);const move=q.a.move,feet=['LeftToeBase','RightToeBase'].map(n=>pos(q.get(n))),x=q.a.x;
  let maxForward=-Infinity,firstHip,firstFree,phaseRotation=0,freeRotation=0;const count=[];
  while(q.a.move===move){const k=q.a.mf,apex=art.localToWorld(tip.clone());ticks++;
   assert.equal(q.a.x,x);assert.ok(Math.abs(ss.root.position.x-x)<1e-7,'double root travel');assert.ok(apex.y>.015,`${name} blade tip below floor`);
   assert.ok(blade.visible&&blade.parent===q.get('RightHand'));const palm=pos(blade.parent).lerp(pos(q.get('RightHandMiddle1')),.76);assert.ok(pos(blade).distanceTo(palm)<.012);
   if(available&&!air){for(const [i,n] of ['LeftToeBase','RightToeBase'].entries()){const p=pos(q.get(n));assert.ok(Math.hypot(p.x-feet[i].x,p.z-feet[i].z)<.001,`${name}: planted ball slid`);}}
   if(q.a.isActive()){
    activeTicks++;count.push(k);maxForward=Math.max(maxForward,(apex.x-x)*face);
    if(available){const t=T.MathUtils.lerp(start,end,(k-move.startup-1)/(move.active-1));poses.get(folder).sample(t);
     for(const n of signature){const d=q.get(n).quaternion.angleTo(ref.get(n).quaternion);assert.ok(d<.0014,`${name} ${face} f${k} ${n}: diverged from ${folder} at ${t}s (${d} rad)`);}
     const hip=q.get('Hips').quaternion,refHip=new T.Quaternion().setFromAxisAngle(v(0,1,0),yaw).multiply(ref.get('Hips').quaternion);
     assert.ok(hip.angleTo(refHip)<.0014,`${name}: pelvis turn discarded`);
     firstHip??=hip.clone();firstFree??=q.get('LeftArm').quaternion.clone();phaseRotation=Math.max(phaseRotation,hip.angleTo(firstHip));freeRotation=Math.max(freeRotation,q.get('LeftArm').quaternion.angleTo(firstFree));
    }
   }
   const id=name+'/'+k,mp=v((apex.x-x)*face,apex.y,apex.z);if(face===1)mirrors.set(id,mp);else assert.ok(mp.distanceTo(mirrors.get(id))<.003,`${id}: not an arena reflection`);
   await q.tick();}
  assert.deepEqual(count,Array.from({length:move.active},(_,i)=>move.startup+i+1));assert.ok(maxForward>.35);
  if(available){assert.ok(phaseRotation>.17&&freeRotation>.10,`${name}: expected whole-body sweep, not held torso and off hand`);}
 }
 // A live disarm takes precedence even when the three private sword records are resident.
 await reset(q,1,6.8);q.m.disarm(q.a);await q.tick({A:true});assert.equal(q.a.move?.name,'light');while(q.a.mf<=q.a.move.startup)await q.tick();assert.ok(q.a.disarmed&&!blade.visible);
 if(available){poses.get(inward[0]).sample(inward[1]);assert.ok(q.get('LeftArm').quaternion.angleTo(ref.get('LeftArm').quaternion)>.15);}
}finally{q.m.dispose();ref.m.dispose();}}
console.log(`${available?'Installed sword takes':'No local manifest: packaged cuts'}: 8 normal routes × 2 facings, ${ticks} move frames, ${activeTicks} active samples; disarm passed.`);
