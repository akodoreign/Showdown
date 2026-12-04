// CPU only, installed native meshes + local records. Run with Node >=24:
// node --test tools/playtest/rensei-katana-right-grip.mjs
// Default: installed vs isolated stock subprocess. RENSEI_STOCK=1 alone runs
// the negative control (expected RED). RENSEI_RIGHT_TRACE=path saves the rows;
// RENSEI_IMAGE=prefix writes actual posed triangles for both facing close-ups.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {test} from 'node:test';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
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
    if(process.env.RENSEI_STOCK==='1'){const fit='renseiKatanaGrip(sword,gripFingers)';assert.equal(changed.split(fit).length,2);changed=changed.replace(fit,'null');}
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
// Exact finite triangle distance: reciprocal vertex/face projections and all
// edge/edge pairs. Crossing triangles are handled by the separate pierce test.
const d1=vec(),d2=vec(),rel=vec(),ap=vec(),bp=vec();const sat=x=>Math.max(0,Math.min(1,x));
function segments(a,b,c,d){d1.subVectors(b,a);d2.subVectors(d,c);rel.subVectors(a,c);const aa=d1.lengthSq(),bb=d1.dot(d2),cc=d2.lengthSq(),dd=d1.dot(rel),ee=d2.dot(rel),den=aa*cc-bb*bb;
 let s=den>1e-24?sat((bb*ee-cc*dd)/den):0,t=cc>1e-20?(bb*s+ee)/cc:0;
 if(t<0){t=0;s=aa?sat(-dd/aa):0;}else if(t>1){t=1;s=aa?sat((bb-dd)/aa):0;}ap.copy(a).addScaledVector(d1,s);bp.copy(c).addScaledVector(d2,t);return ap.distanceToSquared(bp);}
function closest(a,b,out={ds:Infinity,p:vec()}){let ds=0;for(const k of axes){const d=Math.max(0,a.box.min[k]-b.box.max[k],b.box.min[k]-a.box.max[k]);ds+=d*d;}if(ds>=out.ds)return out;
 if(a.ts&&b.ts){const save=(ds,p)=>{if(ds<out.ds){out.ds=ds;out.p.copy(p);}};for(const x of a.ts)for(const y of b.ts){for(const v of x.v){y.tri.closestPointToPoint(v,pt);save(pt.distanceToSquared(v),pt);}for(const v of y.v){x.tri.closestPointToPoint(v,pt);save(pt.distanceToSquared(v),v);}for(let i=0;i<3;i++)for(let j=0;j<3;j++)save(segments(x.v[i],x.v[(i+1)%3],y.v[j],y.v[(j+1)%3]),bp);}}
 else if(b.ts||(!a.ts&&a.box.getSize(pt).lengthSq()>b.box.getSize(pt).lengthSq())){closest(a.l,b,out);closest(a.r,b,out);}else{closest(a,b.l,out);closest(a,b.r,out);}return out;}
const get=(o,n)=>o.getObjectByName(n), groups=['Palm','Thumb','Index','Middle','Ring','Pinky'];
function handProbe(model){
 const skin=get(model,'Body_Base'),sword=get(model,'Held_Katana'),hand=sword.parent,g=skin.geometry,{position,skinIndex,skinWeight}=g.attributes,bones=skin.skeleton.bones;
 const tags=[],influences=[],src=[],vertices=[],tris=[],idx=new Map();
 for(let i=0;i<position.count;i++){let votes={},s=0;const list=[];for(let j=0;j<4;j++){const w=skinWeight.getComponent(i,j),b=skinIndex.getComponent(i,j),n=bones[b].name;if(!w)continue;list.push([b,w]);if(n.startsWith('RightHand')){const k=n.slice(9).replace(/\d/g,'')||'Palm';votes[k]=(votes[k]??0)+w;s+=w;}}influences.push(list);tags.push(s>.25?Object.keys(votes).sort((a,b)=>votes[b]-votes[a])[0]:null);}
 faces(g,(ids,id)=>{if(!ids.some(i=>tags[i]))return;const tag=ids.map(i=>tags[i]).filter(Boolean).sort((a,b)=>ids.filter(i=>tags[i]===b).length-ids.filter(i=>tags[i]===a).length)[0];const v=ids.map(i=>{if(!idx.has(i)){idx.set(i,vertices.length);vertices.push(vec());src.push(i);}return idx.get(i);});tris.push({i:v,k:tag,id});});
 // Deduplicate >50% hand-weighted skin exactly as in the independent
 // left-arm playtest, additionally classifying interior depth of the finite core.
 const strong=[],seen=new Set();for(const [i,j] of idx){const w=influences[i].filter(([b])=>bones[b].name.startsWith('RightHand')).reduce((s,[,x])=>s+x,0);if(w<=.5)continue;
  const key=[position.getX(i),position.getY(i),position.getZ(i),...influences[i].flat()].join('/');if(!seen.has(key)){seen.add(key);strong.push([j,tags[i]]);}}
 const cells=Object.fromEntries(groups.map(k=>[k,tree(tris.filter(t=>t.k===k).map(t=>tri(t.i.map(i=>vertices[i]),t.id)))]));
 const gear={};model.parent.updateMatrixWorld(true);sword.traverse(o=>{if(!o.isMesh)return;const name=o.name,k=name.includes('braid_')?'braid':name.includes('_core')?'core':name.includes('guard')?'guard':name==='pommel'||name==='fuchi_collar'?'fittings':'blade';const mat=sword.matrixWorld.clone().invert().multiply(o.matrixWorld),list=(gear[k]??=[]);faces(o.geometry,(ids,id)=>list.push(tri(ids.map(i=>vec().fromBufferAttribute(o.geometry.attributes.position,i).applyMatrix4(mat)),id)));});
 const trees=Object.fromEntries(Object.entries(gear).map(([k,v])=>[k,tree(v)]));const uv=new T.Matrix4();
 function pose(){model.parent.updateMatrixWorld(true);uv.copy(sword.matrixWorld).invert().multiply(skin.matrixWorld);for(const [i,v] of vertices.entries())skin.getVertexPosition(src[i],v).applyMatrix4(uv);for(const n of Object.values(cells))refit(n);}
 function measure(detail){pose();const row={};for(const k of groups){row[k]={};for(const [n,target] of Object.entries(trees)){const cross=screen(cells[k],target), crossings=cross.pairs;if(!detail){row[k][n]=[crossings];continue;}let best=Infinity;for(const [i,v] of vertices.entries())if(tags[src[i]]===k)best=nearest(target,v,best);const sc=1000*sword.matrixWorld.getMaxScaleOnAxis();row[k][n]=[crossings,Math.sqrt(best)*sc];if(n==='braid'){const bound=crossings?{ds:0,p:vec().fromArray(cross.first[2])}:closest(cells[k],target);row[k][n].push(Math.sqrt(bound.ds)*sc,bound.p.toArray());}}}
 if(!detail)return row;
 const sc=1000*sword.matrixWorld.getMaxScaleOnAxis(),lo=trees.core.box.min.y,hi=trees.core.box.max.y,dir=new T.Vector3(1,0,.0173).normalize();
 for(const k of groups)row[k].insideCore={samples:0,deep:0,worstMm:0};
 for(const [i,k] of strong){const p=vertices[i],stat=row[k].insideCore;stat.samples++;if(p.y<=lo||p.y>=hi)continue;ray.set(p,dir);const hits=[];
  for(const t of gear.core)if(ray.intersectTriangle(...t.v,false,pt))hits.push(pt.distanceTo(p));hits.sort((a,b)=>a-b);
  if(hits.filter((x,j)=>!j||x-hits[j-1]>1e-7).length%2){const depth=Math.min(Math.sqrt(nearest(trees.core,p)),p.y-lo,hi-p.y)*sc;stat.worstMm=Math.max(stat.worstMm,depth);if(depth>2)stat.deep++;}}

 const thumb=row.Thumb.braid[3],norm=Math.hypot(thumb[0],thumb[2]),opposed=tree(gear.braid.filter(t=>t.v.every(v=>(v.x*thumb[0]+v.z*thumb[2])/(Math.hypot(v.x,v.z)*norm)<-.09)));
 for(const k of ['Index','Middle','Ring','Pinky']){const cross=screen(cells[k],opposed);const near=cross.pairs?{ds:0,p:vec().fromArray(cross.first[2])}:closest(cells[k],opposed);row[k].opposed=[Math.sqrt(near.ds)*1000*sword.matrixWorld.getMaxScaleOnAxis(),near.p.toArray()];}
 return row;}
 function snapshot(fit){pose();const mat=sword.matrixWorld.clone().invert();const out={tags:src.map(i=>tags[i]),tris:tris.map(t=>[...t.i,t.k]),v:vertices.map(v=>v.toArray()),gear:Object.fromEntries(Object.entries(gear).map(([k,ts])=>[k,ts.map(t=>t.v.map(v=>v.toArray()))])),scale:sword.matrixWorld.getMaxScaleOnAxis()};
 if(fit){out.bones=bones.map(b=>({name:b.name,parent:bones.indexOf(b.parent),world:mat.clone().multiply(b.matrixWorld).toArray(),local:b.matrix.toArray()}));out.skin=src.map(i=>influences[i].map(([b,w])=>[b,w,...vec().fromBufferAttribute(position,i).applyMatrix4(skin.bindMatrix).applyMatrix4(skin.skeleton.boneInverses[b]).toArray()]));}return out;}
 return {measure,snapshot};}
const rows=[],defs=[BY_ID.rensei,BY_ID.shizue];globalThis.__renseiDraw=new WeakMap();
test('Rensei finite wrap and stock sword path',async()=>{
 const visuals=await loadFighters(defs),manifest=await localMotions();
 for(const face of [1,-1])for(const hit of [false,true]){const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:noop,audio:noop,hud:noop});
 try{await nativeRecord(manifest.find(e=>e.folder==='great-sword--great-sword-idle'),'rensei');await new Promise(setImmediate);
 const [a,b]=m.f,place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};const tick=(keys={})=>{input.prev=input.cur;input.cur={1:keys,2:{}};m.step();};m.startRound();m.phase='fight';m.pf=100;m.hitstop=m.slow=m.freeze=m.time=0;m.f.forEach(f=>f.toNeutral());place(hit?.39:2.2);m.render();
 const model=m.sprites[0].model,sword=get(model,'Held_Katana'),skin=get(model,'Body_Base'),saya=get(model,'Hip_Saya'),probe=handProbe(model);
 function record(phase){model.parent.updateMatrixWorld(true);const draw=globalThis.__renseiDraw.get(sword),active=phase==='heavy'&&draw===1,scored=active&&[13,17,22,33].includes(a.mf);const metric=phase==='heavy'&&sword.visible?probe.measure(scored):null;
 if(hit&&phase==='heavy'&&a.mf===17&&process.env.RENSEI_IMAGE)writeFileSync(`${process.env.RENSEI_IMAGE}-${face}.json`,JSON.stringify(probe.snapshot(face===1&&!!process.env.RENSEI_FIT)));
 const all=skin.skeleton.bones,protectedBones=all.filter(b=>!/^Right(?:Shoulder|Arm|ForeArm|Hand)/.test(b.name));
 rows.push({face,hit,phase,mf:a.mf,pf:m.pf,state:a.state,active,reach:['RightShoulder','RightArm','RightForeArm','RightHand'].map(n=>sword.worldToLocal(get(model,n).getWorldPosition(vec())).toArray()),draw:sword.visible?draw:null,visible:sword.visible,metric,sword:sword.matrixWorld.toArray(),saya:saya.matrixWorld.toArray(),drop:m.drops.flatMap(d=>{d.mesh.updateMatrixWorld(true);return [d.mesh,...d.mesh.children].map(o=>o.matrixWorld.toArray());}),protected:hash(JSON.stringify(protectedBones.map(b=>b.matrixWorld.toArray()))),right:hash(JSON.stringify(all.filter(b=>/^Right(?:Shoulder|Arm|ForeArm|Hand)/.test(b.name)).map(b=>b.matrixWorld.toArray()))),combat:hash(JSON.stringify([m.hitstop,m.time,...m.f.map(f=>[f.state,f.sf,f.mf,f.facing,f.hp,f.x,f.y,f.z,f.hurtbox(),f.isActive()?f.hitbox():null])]))});}
 for(let i=0;i<19;i++){tick();record('seated');}tick({C:true});assert.equal(a.move?.name,'heavy');for(let i=0;a.move&&i<110;i++){record('heavy');tick();}assert.equal(a.state,'idle');assert.equal(b.hp<1000,hit);for(let i=0;i<18;i++){tick();record('release');}
 place(2.2);tick({D:true});assert.ok(a.move?.kick);for(let i=0;a.move&&i<100;i++){record('kick');tick();}
 const random=Math.random;try{Math.random=()=>.38;m.disarm(a);}finally{Math.random=random;}m.render();record('drop');const drop=a.weaponDrop;assert.ok(drop.mesh.userData.liveWeapon);for(let i=0;a.disarmed&&i<180;i++){tick(a.x>drop.x?{left:true}:{right:true});record(a.disarmed?'drop':'pickup');}assert.ok(!a.disarmed);assert.equal(drop.mesh.parent,null);for(let i=0;i<15;i++){tick();record('settled');}
 // Also release while the fitted wrist is applied, not only from a seated kick.
 place(2.2);tick({C:true});assert.equal(a.move?.name,'heavy');for(let i=0;i<17;i++)tick();record('pre-disarm');
 assert.equal(globalThis.__renseiDraw.get(sword),1);const mats=()=>[sword.matrixWorld.toArray(),get(model,'RightHand').matrixWorld.toArray()];const saved=mats();for(let j=0;j<3;j++){m.sprites[0].update();model.parent.updateMatrixWorld(true);assert.ok(Math.max(...mats().flat().map((x,i)=>Math.abs(x-saved.flat()[i])))<1e-8);}
 const random2=Math.random;try{Math.random=()=>.38;m.disarm(a);}finally{Math.random=random2;}m.render();record('active-drop');assert.equal(sword.visible,false);
 for(let i=0;i<120&&a.disarmed;i++){const d=a.weaponDrop;tick(a.x>d.x?{left:true}:{right:true});record(a.disarmed?'active-drop':'active-pickup');}assert.ok(!a.disarmed);
 }finally{m.dispose();}}
 if(process.env.RENSEI_RIGHT_TRACE)writeFileSync(process.env.RENSEI_RIGHT_TRACE,JSON.stringify({pins,rows}));
 const body='art/True3d/rensei/rensei_base.glb',katana='art/True3d/rensei/weapons/rensei_katana.glb';
 assert.equal(pins[body],'74b8fe53087dbdf3ccd1788ba3f7a391e0311490418e01f9773536b3bc962f0c');assert.equal(pins[katana],'07d08960a2649e831d4dc3a08e8ed0df15759fd1bdbc321ce482eaa40273de86');
 const full=rows.filter(r=>r.metric?.Thumb.insideCore);
 const slim=r=>({lengths:r.reach.slice(1).map((v,j)=>Math.hypot(...v.map((x,k)=>x-r.reach[j][k]))),face:r.face,hit:r.hit,phase:r.phase,mf:r.mf,pf:r.pf,draw:r.draw,visible:r.visible,combat:r.combat,protected:r.protected,right:r.right,sword:r.sword,saya:r.saya,drop:r.drop,cross:r.metric&&Object.fromEntries(['core','guard','blade','fittings'].map(k=>[k,Object.values(r.metric).reduce((s,v)=>s+v[k][0],0)]))});
 if(process.env.RENSEI_AB_CHILD==='1'){
   assert.ok(full.every(r=>r.metric.Ring.core[0]>0&&r.metric.Ring.insideCore.worstMm>11&&r.metric.Thumb.braid[1]>18&&r.metric.Thumb.guard[0]>0));
   console.log('RENSEI_AB:'+JSON.stringify(rows.map(slim)));return;
 }
 if(process.env.RENSEI_STOCK!=='1'){
   const run=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{env:{...process.env,RENSEI_AB_CHILD:'1',RENSEI_STOCK:'1',RENSEI_IMAGE:'',RENSEI_FIT:'',RENSEI_RIGHT_TRACE:''},encoding:'utf8',maxBuffer:32*1024*1024});
   assert.equal(run.status,0,run.stderr||run.stdout.slice(-1800));const payload=run.stdout.split('\n').find(l=>l.includes('RENSEI_AB:'));const stock=JSON.parse(payload.slice(payload.indexOf('RENSEI_AB:')+10));
   for(const face of [1,-1])for(const hit of [false,true]){const frames=rows.filter(r=>r.face===face&&r.hit===hit&&r.phase==='heavy').map(r=>r.mf);assert.deepEqual([...new Set(frames)],Array.from({length:51},(_,i)=>i));}
   assert.equal(rows.length,stock.length);let pathError=0;for(const [i,r] of rows.map(slim).entries()){const b=stock[i];for(const k of ['face','hit','phase','mf','pf','draw','visible','combat','protected','saya'])assert.deepEqual(r[k],b[k],k+' at '+i);
     assert.ok(r.lengths.every((l,j)=>Math.abs(l-b.lengths[j])<1e-9),'a reach joint changed segment length');
     if(!r.visible||r.draw===0||r.phase==='kick')assert.equal(r.right,b.right,'stock free/kick right chain');
     assert.equal(r.drop.length,b.drop.length);for(const [target,ctrl] of [[r.sword,b.sword],...r.drop.map((d,j)=>[d,b.drop[j]])])pathError=Math.max(pathError,...target.map((x,j)=>Math.abs(x-ctrl[j])));
     if(r.phase==='kick')assert.equal(r.draw,0);if(r.cross)for(const k of ['core','guard','blade','fittings'])assert.equal(r.cross[k],0,`${k} crossing at heavy ${r.mf} (stock ${b.cross[k]})`);
   }assert.ok(pathError<1e-10,'max matrix entry drift: '+pathError);console.log(`${rows.length} matched samples; max held/drop world matrix difference ${pathError}`);
 }
 assert.ok(full.length>=8);for(const r of full){assert.ok(r.metric.Thumb.braid[2]<1&&r.metric.Palm.braid[2]<1);assert.ok(['Index','Middle','Ring','Pinky'].filter(k=>r.metric[k].opposed[0]<1).length>=2,'at least two fingers on opposite side of the finite wrap');for(const k of groups){assert.equal(r.metric[k].insideCore.deep,0);assert.equal(r.metric[k].guard[0],0,'skin crosses guard: '+k);assert.equal(r.metric[k].blade[0],0,'skin crosses blade: '+k);assert.equal(r.metric[k].core[0],0,'skin crosses hilt core: '+k);assert.ok(r.metric[k].braid[1]<4,'missed braid: '+k+': '+r.metric[k].braid[1]);}}
});
