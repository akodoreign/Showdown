import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import { freemem } from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

// node tools/playtest/stowed-arm-clearance.mjs [fighter]
// ARM_SHOWCASE=1 node tools/playtest/stowed-arm-clearance.mjs [fighter]
// Each stock/live pair replays serially, with only the relevant application
// disabled in memory. Title uses two real menu slots. No server or renderer.
const fitted=['rensei','shogen','sayo','mitsue','shizue','yasurugi','chihaya','tamotsu','natsuko'];
if(!process.env.ARM_REPLAY){
  for(const id of process.argv[2]?[process.argv[2]]:fitted){
    assert.ok(fitted.includes(id));
    const replay=mode=>{
      const r=spawnSync(process.execPath,[fileURLToPath(import.meta.url),id],{encoding:'utf8',env:{...process.env,ARM_REPLAY:mode}});
      assert.equal(r.status,0,r.stderr||r.stdout);return JSON.parse(r.stdout.trim().split('\n').at(-1));
    };
    let stock=replay('stock'),live=replay('live');
    // A live checkout can change between child processes. Retry only on byte
    // drift, never on pose or mesh failures. Require identical final inputs.
    if(Object.keys(stock.pins).some(k=>live.pins[k]!==stock.pins[k])){stock=replay('stock');live=replay('live');}
    assert.deepEqual(live.pins,stock.pins,'loaded inputs changed during comparison');
    if(process.env.ARM_PUBLIC)assert.equal(live.pins.publicFallback,true);
    assert.equal(live.controls,stock.controls,'opposite arm, feet, prop, combat or protected pose changed');
    const worst=a=>Math.max(...a.rows.map(r=>r.max));
    console.log(id,JSON.stringify({stockMax:worst(stock),liveMax:worst(live),stockBad:stock.rows.reduce((n,r)=>n+r.bad,0),
      ticks:live.rows.reduce((n,r)=>n+r.ticks,0),samples:live.rows.reduce((n,r)=>n+(r.samples??r.ticks),0),minGapMM:Math.min(...live.rows.map(r=>r.mm)),controls:live.controls}));
    if(process.env.ARM_DETAIL)console.log(JSON.stringify({stock,live}));
    assert.ok(worst(stock)>0,'negative control did not reproduce');assert.equal(worst(live),0,'distal arm cuts abdomen');
    assert.ok(live.rows.every(r=>r.mm>=2),'less than 2 mm of surface clearance');
  }
  process.exit(0);
}
let seed=17;Math.random=()=>((seed=(1664525*seed+1013904223)>>>0)/2**32);
const pins={};

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
const hash = data => createHash('sha256').update(data).digest('hex');
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
},load(url,context,next){
  const r=next(url,context);
  if(url.startsWith(repo.href+'js/')&&r.source!=null)pins[url.slice(repo.href.length)]=hash(r.source);
  // The title A/B switches off only the menu opt-in; prior Match fixes stay installed.
  if(process.env.ARM_SHOWCASE){
    if(process.env.ARM_REPLAY==='stock'&&url===repo.href+'js/showcase.js'){
      const src=String(r.source),cue="f.titleShowcase = this.mode === 'title';";
      assert.equal(src.split(cue).length,2);return {...r,source:src.replace(cue,'f.titleShowcase = false;')};
    }
    return r;
  }
  if(url===repo.href+'js/live-fighter.js'&&process.env.ARM_REPLAY==='stock'){
    const src=String(r.source),call='freeArm?.apply();';assert.equal(src.split(call).length,2);
    return {...r,source:src.replace(call,'')};
  }
  if(url===repo.href+'js/anim/natsuko-yari.js'&&process.env.ARM_REPLAY==='stock'){
    const src=String(r.source),cue='? .12*weight : 0;';assert.equal(src.split(cue).length,2);
    return {...r,source:src.replace(cue,'? 0 : 0;')};
  }
  return r;
}});
const T = await import(three);
const localRequest = globalThis.Request;
const networkFetch = globalThis.fetch;
Object.assign(globalThis, {
  self: globalThis, location: {href: new URL('index.html', repo).href},
  Request: class extends localRequest {
    constructor(url, options) { super(typeof url === 'string' ? new URL(url, repo) : url, options); }
  },
  ProgressEvent: class {},
  createImageBitmap: async () => ({width: 1, height: 1, close() {}}),
  document: {createElement: () => ({getContext: () => new Proxy({}, {get: (_, k) => /Gradient$/.test(k) ? () => ({addColorStop() {}}) : () => {}})})},
  async fetch(request) {
    const url = new URL(request?.url ?? request, repo);
    if (url.protocol === 'blob:') return networkFetch(request);
    assert.ok(url.href.startsWith(repo.href), `Unexpected request: ${url}`);
    if(process.env.ARM_PUBLIC&&url.pathname.includes('/local-motions-pack/')){pins.publicFallback=true;return new Response(null,{status:404});}
    try { const data=readFileSync(url); pins[url.href.slice(repo.href.length)]=hash(data);return new Response(data); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});

// Distal arm vs. the connected bind-space abdomen/rib surface. Ignore UV seams
// when flooding the torso; arm skin weights alone cannot identify lateral ribs.
function surfaces(mesh,distalBones) {
  const g=mesh.geometry, {position,skinWeight,skinIndex}=g.attributes;
  g.computeBoundingBox(); const lo=g.boundingBox.min.y, h=g.boundingBox.max.y-lo;
  const distal=[], verts=[], welded=[], weld=new Map(), edges=new Map(), arm=[], upperCore=[];
  for(let i=0;i<position.count;i++) {
    const p=new T.Vector3().fromBufferAttribute(position,i); verts.push(new T.Vector3());
    const key=p.toArray().map(x=>Math.round(x*1e5/h)).join(':');
    if(!weld.has(key))weld.set(key,weld.size); welded[i]=weld.get(key);
    let w=0;for(let k=0;k<4;k++)if(distalBones.test(mesh.skeleton.bones[skinIndex.getComponent(i,k)].name))w+=skinWeight.getComponent(i,k);
    distal[i]=w>.8;
  }
  let seed, best=Infinity;
  for(let j=0;j<g.index.count;j+=3){
    const ids=[0,1,2].map(k=>g.index.getX(j+k));
    const t={ids,p:ids.map(i=>verts[i]),box:new T.Box3(),adj:[]};
    if(ids.every(i=>distal[i]))arm.push(t);
    // Tamotsu's walk folds the empty left hand onto the ribs above the arm/torso
    // bind join. Extend the connected belly mask with upper trunk triangles.
    if(leftFree&&ids.every(i=>{
      const y=(position.getY(i)-lo)/h;if(y<.62||y>.84)return false;
      let w=0;for(let k=0;k<4;k++)if(/^(Hips|Spine[12]?)$/.test(mesh.skeleton.bones[skinIndex.getComponent(i,k)].name))w+=skinWeight.getComponent(i,k);
      return w>.5||Math.abs(position.getX(i))<.115*h;
    }))upperCore.push(t);
    // Shogen's arm joins the torso lower in bind pose. Stop the flood just below the join.
    const ceiling=(id==='shogen'||leftFree)?.64:.69;
    if(!ids.every(i=>{const y=(position.getY(i)-lo)/h;return y>.47&&y<ceiling;}))continue;
    const x=ids.reduce((s,i)=>s+position.getX(i),0)/(3*h), y=(position.getY(ids[0])-lo)/h;
    const d=x*x+(y-.61)**2;if(d<best){seed=t;best=d;}
    for(let k=0;k<3;k++){const a=welded[ids[k]],b=welded[ids[(k+1)%3]],key=Math.min(a,b)*weld.size+Math.max(a,b);
      const others=edges.get(key)??[];for(const other of others){other.adj.push(t);t.adj.push(other);}others.push(t);edges.set(key,others);}
  }
  const core=new Set([seed]);for(const t of core)for(const other of t.adj)core.add(other);
  for(const t of upperCore)core.add(t);
  assert.ok(core.size>50&&arm.length>50&&!arm.some(t=>core.has(t)),'distinct arm and central torso masks');
  const used=new Set([...arm,...core].flatMap(t=>t.ids)), ray=new T.Ray(),hit=new T.Vector3();
  function cuts(p,q){for(let k=0;k<3;k++){
    ray.origin.copy(p[k]);ray.direction.subVectors(p[(k+1)%3],p[k]);const len=ray.direction.length();if(!len)continue;ray.direction.divideScalar(len);
    if(ray.intersectTriangle(...q,false,hit)&&hit.distanceTo(ray.origin)<len)return true;
  }return false;}
  // Cap the distance search at 12 mm. For closer pairs consider all six
  // vertex-to-face projections and all nine finite edge pairs, in world metres.
  const cap=.012,near=new T.Box3(),tri=new T.Triangle(),point=new T.Vector3(),onRay=new T.Vector3();
  function distance2(p,q,best){
    tri.set(...q);for(const a of p)best=Math.min(best,tri.closestPointToPoint(a,point).distanceToSquared(a));
    tri.set(...p);for(const b of q)best=Math.min(best,tri.closestPointToPoint(b,point).distanceToSquared(b));
    for(let i=0;i<3;i++){
      ray.origin.copy(p[i]);ray.direction.subVectors(p[(i+1)%3],p[i]);const len=ray.direction.length();if(!len)continue;
      ray.direction.divideScalar(len);
      for(let j=0;j<3;j++){
        const d=ray.distanceSqToSegment(q[j],q[(j+1)%3],onRay);
        if(onRay.distanceToSquared(ray.origin)<=len*len)best=Math.min(best,Math.max(0,d));
      }
    }
    return best;
  }
  return ()=>{
    for(const i of used)mesh.getVertexPosition(i,verts[i]).applyMatrix4(mesh.matrixWorld);
    const region=new T.Box3();for(const t of arm)region.union(t.box.setFromPoints(t.p));region.expandByScalar(cap);
    let crossings=0,gap2=cap*cap;
    for(const t of core){t.box.setFromPoints(t.p);if(!region.intersectsBox(t.box))continue;
      near.copy(t.box).expandByScalar(Math.sqrt(gap2));
      for(const a of arm)if(near.intersectsBox(a.box)){
        if(t.box.intersectsBox(a.box)&&(cuts(t.p,a.p)||cuts(a.p,t.p))){crossings++;gap2=0;}
        else if(gap2)gap2=distance2(t.p,a.p,gap2);
      }
    }
    return {crossings,gap:Math.sqrt(gap2)};
  };
}
const id=process.argv[2],def=BY_ID[id],leftFree=id==='tamotsu'||id==='natsuko',controls=createHash('sha256'),rows=[];
assert.ok(freemem()>8.5*2**30,'RAM floor');
if(process.env.ARM_SHOWCASE){
  const {titleReplay}=await import('./title-arm-replay.mjs');
  const rows=await titleReplay(def,surfaces,leftFree,controls);
  console.log(JSON.stringify({rows,pins,controls:controls.digest('hex')}));process.exit(0);
}
const visuals=await loadFighters([def,def]);
for(const face of [1,-1]){
 const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
 const m=new Match({p1:def,p2:def,training:true,cpu:{}},{visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
 try {
  for(let i=0;i<6;i++)await new Promise(setImmediate);
  const [f,opp]=m.f, model=m.sprites[0].model,mesh=model.getObjectByName('Body_Base'),probe=surfaces(mesh,leftFree?/^Left(ForeArm|Hand)/:/^Right(ForeArm|Hand)/);
  const gear=[];model.traverse(o=>{if(/^(Hip_Saya|Held_)/.test(o.name))gear.push(o);});assert.equal(gear.length,leftFree?1:2);
  if(leftFree)assert.equal(gear[0].name,id==='tamotsu'?'Held_Scimitar':'Held_Yari');
  const arm=leftFree?/^Left(Arm|ForeArm|Hand)/:/^Right(Arm|ForeArm|Hand)/;
  const bones=mesh.skeleton.bones,keep=bones.filter(b=>!arm.test(b.name));
  function tick(k1={},k2={},protect=false){
    input.prev=input.cur;input.cur={1:k1,2:k2};m.step();model.parent.updateMatrixWorld(true);
    const seated=!leftFree&&['idle','walk'].includes(f.state),saya=gear.find(o=>o.name==='Hip_Saya');
    const nodes=(protect?bones:keep).concat(seated?[saya]:gear);
    if(seated){const blade=gear.find(o=>o!==saya);
      assert.ok(blade.matrixWorld.elements.every((x,i)=>Math.abs(x-saya.matrixWorld.elements[i])<1e-6),'blade moved out of the seated mount');}
    for(const o of nodes)controls.update(JSON.stringify(o.matrixWorld.elements.map(x=>Math.round(x*1e7))));
    controls.update(JSON.stringify([m.hitstop,m.pf,gear.map(o=>o.visible),...m.f.map(a=>[a.state,a.sf,a.mf,a.hp,a.x,a.y,a.z,a.isActive(),a.hurtbox()])]));
  }
  f.x=-face*3;opp.x=face*3;f.facing=face;opp.facing=-face;
  for(let i=0;i<125;i++)tick();
  const toward={[face>0?'right':'left']:true},away={[face<0?'right':'left']:true};
  for(const [phase,keys,ticks] of [['idle',{},90],['advance',toward,48],['stop',{},20],['retreat',away,48],['stopRetreat',{},20],['near',{depth:1},26],['far',{depth:-1},35]]){
    let max=0,bad=0,mm=Infinity;
    for(let i=0;i<ticks;i++){
      tick(keys);assert.equal(f.facing,face);assert.equal(f.state,['idle','stop','stopRetreat'].includes(phase)?'idle':'walk');
      const {crossings,gap}=probe();max=Math.max(max,crossings);bad+=Number(crossings>0);mm=Math.min(mm,1000*gap);
    }
    rows.push({face,phase,ticks,max,bad,mm});
  }
  // A real draw and incoming blocked strike must keep every bone and the blade
  // on their stock paths, including the first attack tick after walking.
  tick({C:true},{},true);assert.equal(f.state,'attack');let active=false;
  while(f.state==='attack'){active ||= f.isActive(); tick({}, {}, f.mf<f.move.total-1);}
  assert.ok(active);f.x=-face*.39;opp.x=face*.39;f.z=opp.z=0;
  tick(away,{B:true},true);assert.equal(opp.state,'attack');let blocked=false;
  for(let i=0;i<30;i++){const protectedTick=opp.state==='attack'&&opp.mf<opp.move.total-1||f.state==='blockstun'&&f.stun>1;
    tick(away,{},protectedTick);blocked ||= f.state==='blockstun';}
  assert.ok(blocked,'did not exercise guard');
 }finally{m.dispose();}
}
console.log(JSON.stringify({rows,pins,controls:controls.digest('hex')}));
