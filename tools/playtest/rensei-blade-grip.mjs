// CPU only, installed native meshes + local records. Run with Node >=24:
// node --test tools/playtest/rensei-blade-grip.mjs
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {test} from 'node:test';
import {freemem} from 'node:os';

const repo = new URL('../../', import.meta.url), three = new URL('vendor/three.module.js', repo).href;
const hash = data => createHash('sha256').update(data).digest('hex');
const pins = {};
registerHooks({resolve(s, ctx, next) {
  return s === 'three' ? {url:three, shortCircuit:true} : next(s, ctx);
}, load(url, ctx, next) {
  const r = next(url, ctx);
  if (url.startsWith(new URL('js/', repo).href) && r.source != null) pins[url.slice(repo.href.length)] = hash(r.source);
  if(url===new URL('js/live-fighter.js',repo).href){
    const src=String(r.source),needle='const draw=drawAmount();',hook='clearFreeArm?.();';
    assert.equal(src.split(needle).length,2);assert.equal(src.split(hook).length,2);
    let changed=src.replace(needle,needle+' globalThis.__renseiDraw.set(sword,draw);');
    if(process.env.RENSEI_BEFORE==='1')changed=changed.replace(hook,'');
    pins.instrumentedLoader=hash(changed);return {...r,source:changed};
  }
  return r;
}});
const T = await import(three), NativeRequest = globalThis.Request, blobFetch = globalThis.fetch;
Object.assign(globalThis, {
  self:globalThis, location:{href:new URL('index.html', repo).href},
  Request:class extends NativeRequest { constructor(u, opts) { super(typeof u === 'string' ? new URL(u, repo) : u, opts); } },
  ProgressEvent:class {}, createImageBitmap:async () => ({width:1, height:1, close(){}}),
  document:{createElement:() => ({getContext:() => ({createRadialGradient:() => ({addColorStop(){}}), fillRect(){}})})},
  async fetch(req) {
    assert.ok(freemem()>8.3*2**30, 'stop before the 8 GiB RAM floor');
    const u = new URL(req?.url ?? req, repo);
    if (u.protocol === 'blob:') return blobFetch(req);
    assert.ok(u.href.startsWith(repo.href), `Unexpected network request: ${u}`);
    try { const b = readFileSync(u); pins[u.href.slice(repo.href.length)] = hash(b); return new Response(b); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status:404}); }
  }
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const {localMotions, nativeRecord} = await import('../../js/anim/local-motions.js');
const vec=()=>new T.Vector3(), noop=new Proxy({}, {get:()=>()=>0});
// Subdivide real finite triangles and refit their bounding boxes after posing. No renderer or network.
const axes=['x','y','z'];
const faces=(g,fn)=>{const ix=g.index;for(let k=0;k<(ix?.count??g.attributes.position.count);k+=3)fn([0,1,2].map(j=>ix?ix.getX(k+j):k+j),k/3);};
function tree(ts){
  if(!ts.length)return null;
  const box=new T.Box3();for(const t of ts)box.union(t.box);
  if(ts.length<=8)return {box,ts};
  const size=box.getSize(vec()),axis=axes.reduce((a,b)=>size[a]>size[b]?a:b);
  ts.sort((a,b)=>a.box.min[axis]+a.box.max[axis]-b.box.min[axis]-b.box.max[axis]);
  const mid=ts.length>>1;return {box,l:tree(ts.slice(0,mid)),r:tree(ts.slice(mid))};
}
function refit(n){n.box.makeEmpty();if(n.ts){for(const t of n.ts){t.box.setFromPoints(t.v);n.box.union(t.box);}}else n.box.union(refit(n.l)).union(refit(n.r));return n.box;}
const ray=new T.Ray(),pt=vec();
function pierce(a,b){for(let j=0;j<3;j++){
  const v=a.v[j];ray.origin.copy(v);const l=ray.direction.subVectors(a.v[(j+1)%3],v).length();if(l<1e-7)continue;
  ray.direction.divideScalar(l);if(ray.intersectTriangle(...b.v,false,pt)){const d=pt.distanceTo(v);if(d>1e-7&&d<l-1e-7)return true;}
}return false;}
function screen(a,b,out={pairs:0,first:null}){if(!a.box.intersectsBox(b.box))return out;
 if(a.ts&&b.ts){for(const x of a.ts)for(const y of b.ts)if(x.box.intersectsBox(y.box)&&(pierce(x,y)||pierce(y,x))){out.pairs++;out.first??=[x.id,y.id,pt.toArray()];}}
 else if(b.ts||(!a.ts&&a.box.getSize(pt).lengthSq()>b.box.getSize(pt).lengthSq())){screen(a.l,b,out);screen(a.r,b,out);}else{screen(a,b.l,out);screen(a,b.r,out);}return out;
}
// Unsigned distance to the closest actual triangle in a finite mesh.
function nearest(n,p,best=Infinity){
  if(n.box.distanceToPoint(p)**2>=best)return best;
  if(n.ts){for(const t of n.ts)best=Math.min(best,t.tri.closestPointToPoint(p,pt).distanceToSquared(p));return best;}
  const left=n.l.box.distanceToPoint(p)<n.r.box.distanceToPoint(p);return nearest(left?n.r:n.l,p,nearest(left?n.l:n.r,p,best));
}
function tri(v,id){return {v,id,box:new T.Box3().setFromPoints(v),tri:new T.Triangle(...v)};}
// Recover the center bind-surface island below the armpits. Lateral rib
// triangles can have arm weights even when they belong to the torso surface.
function ribBand(g){
 const pos=g.attributes.position,h=g.boundingBox.max.y-g.boundingBox.min.y,lo=-.04*h,hi=.17*h;
 const weld=new Map(),ids=[];for(let i=0;i<pos.count;i++){const k=[pos.getX(i),pos.getY(i),pos.getZ(i)].join(',');if(!weld.has(k))weld.set(k,weld.size);ids.push(weld.get(k));}
 const adj=new Map(),edges=new Map();let seed=null,score=Infinity;
 faces(g,(v,id)=>{const y=v.map(i=>pos.getY(i));if(Math.min(...y)>=hi||Math.max(...y)<=lo)return;adj.set(id,[]);
  const center=Math.abs(v.reduce((s,i)=>s+pos.getX(i),0)/3)+Math.abs((y[0]+y[1]+y[2])/3-(hi+lo)/2);
  if(center<score){seed=id;score=center;}
  for(let j=0;j<3;j++){const a=j,b=(j+1)%3;if(Math.min(y[a],y[b])>=hi||Math.max(y[a],y[b])<=lo)continue;
   const k=[ids[v[a]],ids[v[b]]].sort((a,b)=>a-b).join('/'),other=edges.get(k)??[];for(const n of other){adj.get(id).push(n);adj.get(n).push(id);}other.push(id);edges.set(k,other);}});
 const band=new Set([seed]),queue=[seed];while(queue.length)for(const n of adj.get(queue.pop()))if(!band.has(n)){band.add(n);queue.push(n);}
 assert.ok(band.size>500&&adj.size>band.size+300,'rib and lower-arm bands are not distinct');return band;
}
function prepare(model){const skin=model.getObjectByName('Body_Base'),sword=model.getObjectByName('Held_Katana'),saya=model.getObjectByName('Hip_Saya');
 assert.ok(skin.isSkinnedMesh&&sword?.visible&&saya?.visible);assert.equal(sword.parent.name,'RightHand');assert.equal(saya.parent.name,'Hips');
 const g=skin.geometry,{position,skinWeight,skinIndex}=g.attributes,votes=[],right=new Map(),points=new Map(),groups={hand:[],forearm:[],torso:[],blade:[],saya:[]},updates=[];
 const rightSeen=new Set();for(let i=0;i<position.count;i++){
  const w={hand:0,forearm:0,torso:0},digits={};let sum=0;
  for(let j=0;j<4;j++){const n=skin.skeleton.bones[skinIndex.getComponent(i,j)].name,x=skinWeight.getComponent(i,j);if(!x)continue;
   if(n.startsWith('LeftHand'))w.hand+=x;if(n==='LeftForeArm')w.forearm+=x;if(/^(Hips|Spine[12]?)$/.test(n))w.torso+=x;
   if(n.startsWith('RightHand')){const d=n.slice(9).replace(/\d/g,'')||'Palm';digits[d]=(digits[d]??0)+x;sum+=x;}}
  votes.push(w);if(sum>.5){const d=Object.keys(digits).sort((a,b)=>digits[b]-digits[a])[0],key=[position.getX(i),position.getY(i),position.getZ(i),...Array.from({length:4},(_,j)=>skinIndex.getComponent(i,j)+':'+skinWeight.getComponent(i,j))].join('/');if(!rightSeen.has(key)){rightSeen.add(key);right.set(i,d);}}
 }
 function vert(i){if(!points.has(i))points.set(i,vec().fromBufferAttribute(position,i));return points.get(i);}
 const ribs=ribBand(g);faces(g,(ids,id)=>{const w=ids.map(i=>votes[i]);const label=ribs.has(id)?'torso':w.every(x=>x.hand+x.forearm>.4)?(w.reduce((s,x)=>s+x.hand-x.forearm,0)>0?'hand':'forearm'):w.every(x=>x.torso>.25)?'torso':null;
  if(label)groups[label].push(tri(ids.map(vert),id));});
 const core=sword.getObjectByName('braided_hilt_core'),coreTris=[];assert.ok(core?.isMesh);faces(core.geometry,ids=>coreTris.push(new T.Triangle(...ids.map(i=>vec().fromBufferAttribute(core.geometry.attributes.position,i)))));
 for(const [label,root] of [['blade',sword],['saya',saya]])root.traverseVisible(o=>{if(!o.isMesh)return;const pos=o.geometry.attributes.position,raw=Array.from({length:pos.count},(_,i)=>vec().fromBufferAttribute(pos,i)),vs=raw.map(v=>v.clone());faces(o.geometry,(ids,id)=>groups[label].push(tri(ids.map(i=>vs[i]),o.name+':'+id)));updates.push(()=>{for(let i=0;i<vs.length;i++)vs[i].copy(raw[i]).applyMatrix4(o.matrixWorld);});});
 // Validate every boundary of the real core before classifying its cross-sections.
 const edgeUse=new Map();for(const t of coreTris){const names=[t.a,t.b,t.c].map(v=>v.toArray().map(x=>Math.round(x*1e7)).join(','));
  if(new Set(names).size!==3)continue;for(let i=0;i<3;i++){const k=[names[i],names[(i+1)%3]].sort().join('/');edgeUse.set(k,(edgeUse.get(k)??0)+1);}}
 // Only the two horizontal end rings are open. Cast in the cross-section
 // plane and limit interior depth by both end planes; don't use 3D parity
 // on an open mesh or treat decorative braid as a solid tube.
 const rings=new Map();for(const [k,n] of edgeUse){if(n===2)continue;assert.equal(n,1);
  const [u,v]=k.split('/').map(s=>s.split(',').map(Number));assert.equal(u[1],v[1]);rings.set(u[1],(rings.get(u[1])??0)+1);}
 assert.deepEqual([...rings.values()],[48,48]);const [bottom,top]=[...rings.keys()].sort((a,b)=>a-b).map(y=>y*1e-7);
 const armPoints=Object.fromEntries(['hand','forearm'].map(k=>[k,[...new Set(groups[k].flatMap(t=>t.v))]]));
 const trees=Object.fromEntries(Object.entries(groups).map(([key,ts])=>[key,tree(ts)])),rc=vec(),q=vec(),dir=vec().set(1,0,.0173).normalize();
 model.parent.updateMatrixWorld(true);
 const localSurface=names=>tree(names.flatMap(name=>{const o=sword.getObjectByName(name),tris=[],mat=core.matrixWorld.clone().invert().multiply(o.matrixWorld);
   faces(o.geometry,(ids,id)=>tris.push(tri(ids.map(i=>vec().fromBufferAttribute(o.geometry.attributes.position,i).applyMatrix4(mat)),id)));return tris;}));
 const braid=localSurface(['braided_hilt_braid_1','braided_hilt_braid_2']),guard=localSurface(['floral_guard','guard_inlay']);
 function grip(){const mat=core.matrixWorld.clone().invert().multiply(skin.matrixWorld),sc=core.matrixWorld.getMaxScaleOnAxis(),rows={};
 for(const [i,d] of right){skin.getVertexPosition(i,rc).applyMatrix4(mat);let best=Infinity;const hits=[];ray.set(rc,dir);
  for(const t of coreTris){best=Math.min(best,t.closestPointToPoint(rc,q).distanceToSquared(rc));if(ray.intersectTriangle(t.a,t.b,t.c,false,q))hits.push(q.distanceTo(rc));}
  hits.sort((a,b)=>a-b);const inside=rc.y>bottom&&rc.y<top&&hits.filter((x,j)=>!j||x-hits[j-1]>1e-7).length%2,dist=(inside?-Math.min(Math.sqrt(best),rc.y-bottom,top-rc.y):Math.sqrt(best))*sc*1000;const row=rows[d]??={samples:0,deep:0,min:Infinity,nearest:Infinity,braidMm:Infinity,guardMm:Infinity};row.samples++;row.braidMm=Math.sqrt(nearest(braid,rc,(row.braidMm/(sc*1000))**2))*sc*1000;row.guardMm=Math.sqrt(nearest(guard,rc,(row.guardMm/(sc*1000))**2))*sc*1000;row.min=Math.min(row.min,dist);row.nearest=Math.min(row.nearest,Math.abs(dist));if(dist< -2)row.deep++;}
 return rows;}
 return (draw,detail)=>{model.parent.updateMatrixWorld(true);for(const [i,v] of points)skin.getVertexPosition(i,v).applyMatrix4(skin.matrixWorld);for(const fn of updates)fn();for(const n of Object.values(trees))refit(n);
 const pairs={};for(const a of ['hand','forearm'])for(const b of ['torso','blade','saya'])if(b!=='blade'||sword.visible){const row=pairs[a+'/'+b]=screen(trees[a],trees[b]);
  if(detail){let best=row.pairs?0:Infinity;for(const v of armPoints[a])best=nearest(trees[b],v,best);row.vertexToSurfaceMm=Math.sqrt(best)*1000;}}
 const mat=model.matrixWorld.clone().invert();const pose=Object.fromEntries(['LeftShoulder','LeftArm','LeftForeArm','LeftHand','LeftHandMiddle3','RightHand','Spine2','Hips','Hip_Saya','Held_Katana'].map(n=>[n,model.getObjectByName(n).getWorldPosition(vec()).applyMatrix4(mat).toArray()]));
 const protectedPose=hash(JSON.stringify(skin.skeleton.bones.filter(b=>!/^Left(?:Arm|ForeArm|Hand)/.test(b.name)).map(b=>b.matrixWorld.toArray()).concat([sword.matrixWorld.toArray(),saya.matrixWorld.toArray(),...skin.skeleton.bones.filter(b=>/^LeftHand/.test(b.name)).map(b=>b.quaternion.toArray())])));
 return {pose,protectedPose,draw:sword.visible?draw:null,visible:sword.visible,saya:saya.visible,pairs,grip:detail&&sword.visible?grip():null};};}
globalThis.__renseiDraw=new WeakMap();
const rows=[],defs=[BY_ID.rensei,BY_ID.shizue];
test('Rensei real mounted heavy, disarm and pickup, both facings',async()=>{
 assert.ok(freemem()>9*2**30);const visuals=await loadFighters(defs),manifest=await localMotions();
 for(const face of [1,-1])for(const hit of [false,true]){
 const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:noop,audio:noop,hud:noop});
 try{await nativeRecord(manifest.find(e=>e.folder==='great-sword--great-sword-idle'),'rensei');await new Promise(setImmediate);
 const [a,b]=m.f,place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};const tick=(keys={})=>{input.prev=input.cur;input.cur={1:keys,2:{}};m.step();};
 m.startRound();m.phase='fight';m.pf=100;m.hitstop=m.slow=m.freeze=m.time=0;m.f.forEach(f=>f.toNeutral());place(hit?.39:2.2);m.render();
 const s=m.sprites[0],scan=prepare(s.model),record=phase=>{const detail=['seated','settled','pickup','pickup-settle'].includes(phase)||phase==='heavy'&&[0,8,16,17,18,21,22,23,36,42,50].includes(a.mf);
 const data=scan(globalThis.__renseiDraw.get(s.model.getObjectByName('Held_Katana')),detail);
 const combat=hash(JSON.stringify([m.time,m.hitstop,m.f.map(f=>[f.x,f.y,f.z,f.facing,f.state,f.sf,f.mf,f.hp,f.hurtbox(),f.isActive()?f.hitbox():null]),m.drops.map(d=>[d.x,d.z,d.t]),m.projectiles.length]));
 rows.push({face,hit,phase,pf:m.pf,mf:a.mf,state:a.state,combat,...data});};
 for(let i=0;i<19;i++)tick();assert.equal(a.facing,face);record('seated');tick({C:true});assert.equal(a.move?.name,'heavy');
 const seen=new Set();for(let i=0;a.move&&i<110;i++){if(!seen.has(a.mf)){seen.add(a.mf);record('heavy');if([17,22,37,44].includes(a.mf)){const joints=['LeftArm','LeftForeArm','LeftHand','RightHand','Held_Katana','Hip_Saya'].map(n=>s.model.getObjectByName(n));const local=()=>joints.flatMap(j=>[...j.position.toArray(),...j.quaternion.toArray()]);const before=local();for(let j=0;j<3;j++)s.update();assert.ok(Math.max(...local().map((x,i)=>Math.abs(x-before[i])))<1e-7,'same tick drift '+a.mf);}}else record('hitstop');tick();}
 assert.equal(seen.size,51);assert.equal(a.state,'idle');assert.equal(b.hp<1000,hit);for(let i=0;i<20;i++){tick();record('release');}record('settled');
 place(2.2);for(let i=0;i<47;i++){tick(face===1?{right:true}:{left:true});record('walk');}
 const random=Math.random;try{Math.random=()=>.38;m.disarm(a);}finally{Math.random=random;}
 m.render();record('disarmed');assert.ok(a.disarmed);const drop=a.weaponDrop;assert.ok(drop.mesh.userData.liveWeapon);
 for(let i=0;a.disarmed&&i<180;i++){tick(a.x>drop.x?{left:true}:{right:true});if(a.disarmed)record('dropped-walk');}
 assert.ok(!a.disarmed);assert.equal(drop.mesh.parent,null);record('pickup');for(let i=0;i<15;i++){tick();record('pickup-release');}record('pickup-settle');for(let i=0;i<120;i++){tick();if(i%6===0)record('sustained-idle');}
 }finally{m.dispose();}}
 const before=process.env.RENSEI_BEFORE==='1';
 if(process.env.RENSEI_TRACE)writeFileSync(process.env.RENSEI_TRACE,JSON.stringify({before,pins,rows}));
 assert.equal(pins['art/True3d/rensei/rensei_base.glb'],'74b8fe53087dbdf3ccd1788ba3f7a391e0311490418e01f9773536b3bc962f0c');
 for(const r of rows){assert.equal(r.saya,true);assert.equal(r.visible,!['disarmed','dropped-walk'].includes(r.phase));
  if(r.phase==='seated'||r.phase==='pickup-settle')assert.equal(r.draw,0);
  if(r.grip)for(const k of ['Thumb','Index','Middle','Ring','Pinky','Palm'])assert.ok(r.grip[k]?.samples>0&&Number.isFinite(r.grip[k].braidMm));}
 if(process.env.RENSEI_COMPARE){const stock=JSON.parse(readFileSync(process.env.RENSEI_COMPARE));assert.equal(stock.before,true);assert.equal(before,false);
  assert.deepEqual(rows.filter(r=>['seated','settled','pickup-settle','sustained-idle'].includes(r.phase)).map(r=>r.pose), stock.rows.filter(r=>['seated','settled','pickup-settle','sustained-idle'].includes(r.phase)).map(r=>r.pose));
  assert.deepEqual(rows.map(r=>[r.face,r.hit,r.phase,r.pf,r.mf,r.draw,r.protectedPose,r.combat,r.grip]),stock.rows.map(r=>[r.face,r.hit,r.phase,r.pf,r.mf,r.draw,r.protectedPose,r.combat,r.grip]));} 
 for(const row of rows.filter(r=>r.phase==='heavy'&&[16,17,18,21,22,23].includes(r.mf)))assert.equal(row.draw,1);
 const failures=rows.flatMap(r=>Object.entries(r.pairs).filter(([,v])=>v.pairs).map(([k,v])=>[r.face,r.hit,r.phase,r.mf,k,v.pairs]));
 assert.deepEqual(failures.slice(0,4),[],`${failures.length} limb/surface markers have reciprocal crossings`);
});
