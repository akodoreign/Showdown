// CPU only, installed native meshes + local records. Run with Node >=24:
// node --test tools/playtest/gendo-heavy-recovery.mjs
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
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
const BODY='3ae027c8b0c08cdf625f41f989c0d4918e6366da11bd89228c5e4934827e5204';
// Noncontiguous bind regions; includes wrist seam, excludes intended skin/jitte contact.
// Per-cell torso triangle broad phase with reciprocal finite segment/triangle tests.
function connectedRibs(geometry, scale) {
  // At native bind Y=.378 the rib cage and both arms are three separate rings.
  // Flood just the central band through welded edges that actually meet the slab.
  // This recovers mixed shoulder/arm-weighted ribs missed by any simple weight mask.
  const y0=-.09*scale,y1=.378*scale,ix=geometry.index,pt=geometry.attributes.position;
  const adj=[],edges=new Map(),weld=new Map();
  const vertices=Array.from({length:pt.count},(_,i)=>{
    const key=`${pt.getX(i)},${pt.getY(i)},${pt.getZ(i)}`;
    if(!weld.has(key))weld.set(key,weld.size);return weld.get(key);
  });
  for(let k=0;k<ix.count;k+=3){
    const id=k/3,v=[ix.getX(k),ix.getX(k+1),ix.getX(k+2)],ys=v.map(i=>pt.getY(i));
    if(Math.min(...ys)>=y1||Math.max(...ys)<=y0)continue;adj[id]=[];
    for(let j=0;j<3;j++){
      const l=(j+1)%3;
      if(Math.min(ys[j],ys[l])>=y1||Math.max(ys[j],ys[l])<=y0)continue;
      const a=vertices[v[j]],b=vertices[v[l]],key=a<b?`${a}:${b}`:`${b}:${a}`;
      if(!edges.has(key))edges.set(key,[]);
      for(const n of edges.get(key)){adj[id].push(n);adj[n].push(id);}edges.get(key).push(id);
    }
  }
  const todo=[14893],ribs=new Set(todo);while(todo.length){for(const n of adj[todo.pop()])if(!ribs.has(n)){ribs.add(n);todo.push(n);}}
  assert.ok(ribs.has(15086)&&ribs.has(15090)&&!ribs.has(18557));return ribs;
}
function prepare(model,scale){
  model.updateMatrixWorld(true);
  const body=model.getObjectByName('Body_Base'),jitte=model.getObjectByName('Held_Jitte');
  assert.ok(body.isSkinnedMesh);assert.equal(jitte.parent.name,'LeftHand');
  assert.equal(model.getObjectByName('Held_Bo').parent.name,'RightHand');
  const {skinWeight,skinIndex}=body.geometry.attributes;
  const vote=Array.from({length:skinWeight.count},(_,i)=>{
    const w={arm:0,trunk:0};for(let j=0;j<4;j++){
      const n=body.skeleton.bones[skinIndex.getComponent(i,j)].name,k=skinWeight.getComponent(i,j);
      if(n.startsWith('LeftHand')||n==='LeftForeArm')w.arm+=k;
      if(/^(Hips|Spine[12]?)$/.test(n))w.trunk+=k;
    }return w;
  });
  const ribs=connectedRibs(body.geometry,scale),trunk=[],sources=[],updates=[];
  function mesh(o,isBody){
    const g=o.geometry,ix=g.index,pos=g.attributes.position,vs=new Map();
    const vertex=i=>{if(!vs.has(i))vs.set(i,vec());return vs.get(i);};
    for(let k=0;k<(ix?.count??pos.count);k+=3){
      const ids=[0,1,2].map(d=>ix?ix.getX(k+d):k+d);
      const into=!isBody?sources:(ribs.has(k/3)||ids.every(i=>vote[i].trunk>.25))?trunk:ids.every(i=>vote[i].arm>.25)?sources:null;
      if(into)into.push({name:o.name,id:k/3,v:ids.map(vertex),box:new T.Box3()});
    }
    updates.push(()=>{for(const [i,v] of vs){if(isBody)o.getVertexPosition(i,v);else v.fromBufferAttribute(pos,i);v.applyMatrix4(o.matrixWorld);}});
  }
  mesh(body,true);jitte.traverseVisible(o=>{if(o.isMesh)mesh(o,false);});assert.ok(trunk.length>3000&&sources.length>10000);
  const ray=new T.Ray(),at=vec();
  function pierces(a,b){for(let j=0;j<3;j++){
    const p=a.v[j],dir=ray.direction.subVectors(a.v[(j+1)%3],p),length=dir.length();if(length<1e-7)continue;
    ray.origin.copy(p);dir.divideScalar(length);if(!ray.intersectTriangle(...b.v,false,at))continue;
    const t=p.distanceTo(at);if(t>1e-7&&t<length-1e-7)return true;
  }return false;}
  return ()=>{
    model.updateMatrixWorld(true);for(const update of updates)update();
    const bins=new Map(),cell=x=>Math.floor(x/.04);
    for(const t of trunk){t.box.setFromPoints(t.v);for(let i=cell(t.box.min.x);i<=cell(t.box.max.x);i++){
      if(!bins.has(i))bins.set(i,[]);bins.get(i).push(t);
    }}
    for(const a of sources){a.box.setFromPoints(a.v);for(let i=cell(a.box.min.x);i<=cell(a.box.max.x);i++)for(const b of bins.get(i)??[]){
      if(a.box.intersectsBox(b.box)&&(pierces(a,b)||pierces(b,a)))return `${a.name}:${a.id} crosses torso:${b.id}`;
    }}return null;
  };
}

test('mounted Gendo Heavy clears the torso through the swing and return',async t=>{
  assert.ok(freemem()>9*2**30,'not enough free RAM for two native actors');
  const defs=[BY_ID.gendo,BY_ID.yasurugi],visuals=await loadFighters(defs);
  assert.equal(pins['art/True3d/gendo/gendo_base.glb'],BODY);
  assert.equal(pins['art/True3d/gendo/weapons/gendo_jitte.glb'],'f6163a67707e9f0993c0d574516b8c50ce0617351c4cc6c8ffba2909ff03512d');
  assert.equal(pins['art/True3d/gendo/weapons/gendo_bo.glb'],'f87bb70eeb99351ef5c8c7e1c176d14931c34ee2f0a68d1b12caab43f63abc69');
  for(const face of [1,-1])for(const hit of [true,false])await t.test(`${face} ${hit?'hit':'whiff'}`,async()=>{
    const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
    const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:noop,audio:noop,hud:noop});
    try{
      const intro=(await localMotions()).find(e=>e.role==='elder-intro');assert.ok(intro);
      assert.equal((await nativeRecord(intro,'gendo')).targetSha256,BODY);await new Promise(setImmediate);
      const [a,b]=m.f,place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};
      const tick=(heavy=false)=>{input.prev=input.cur;input.cur={1:{C:heavy},2:{}};m.step();};
      place(2.2);m.render();for(let j=0;j<105&&m.phase==='intro';j++)tick();assert.equal(m.phase,'fight');
      m.startRound();m.phase='fight';m.pf=100;m.hitstop=m.slow=m.freeze=m.time=0;m.f.forEach(f=>f.toNeutral());
      m.readers=m.readers.map(r=>new r.constructor());place(hit?.39:2.2);for(let j=0;j<23;j++)tick();
      const model=m.sprites[0].model,screen=prepare(model,visuals.views[0].bindScale),bad=[];tick(true);assert.equal(a.move?.name,'heavy');
      const seen=new Set();let clock=0;
      do{if(!seen.has(a.mf)){seen.add(a.mf);const witness=screen();if(witness)bad.push([a.mf,witness]);}
        assert.equal(a.facing,face);tick();assert.ok(++clock<100);
      }while(a.move);
      assert.equal(seen.size,51);assert.equal(a.state,'idle');assert.equal(screen(),null);assert.equal(b.hp<1000,hit);
      for(let j=0;j<14;j++)tick();assert.equal(screen(),null);
      assert.deepEqual(bad,[],'actual posed offhand/torso crossing');
    }finally{m.dispose();}
  });
});
