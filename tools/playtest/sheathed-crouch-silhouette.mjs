import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { setMaxListeners } from 'node:events';

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
}});
const T = await import(three);
const localRequest = globalThis.Request;
const networkFetch = globalThis.fetch;
const events = new EventTarget(); setMaxListeners(100, events);
Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:()=>null}});
Object.assign(globalThis, {
  window: globalThis, addEventListener: events.addEventListener.bind(events),
  self: globalThis, location: {href: new URL('index.html', repo).href},
  Request: class extends localRequest {
    constructor(url, options) { super(typeof url === 'string' ? new URL(url, repo) : url, options); }
  },
  ProgressEvent: class {},
  createImageBitmap: async () => ({width: 1, height: 1, close() {}}),
  document: {createElement: () => ({getContext: () => (new Proxy({}, {get:()=>()=>({addColorStop(){}})}))})},
  async fetch(request) {
    const url = new URL(request?.url ?? request, repo);
    if (url.protocol === 'blob:') return networkFetch(request);
    assert.ok(url.href.startsWith(repo.href), `Unexpected request: ${url}`);
    try { return new Response(readFileSync(url)); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});

const {Input} = await import('../../js/input.js');
const point = (m,n) => m.getObjectByName(n).getWorldPosition(new T.Vector3());

// Fixed stations down the projected elbow–wrist segment. Test the frontmost
// rendered surface, not the existence of offscreen joints or total hand area.
function visibleStations(model, camera) {
  const elbow = point(model,'RightForeArm'), wrist = point(model,'RightHand');
  const stations = Array.from({length:8}, (_,i)=>elbow.clone().lerp(wrist,(i+2)/10).project(camera));
  const depths = stations.map(()=>Infinity), weights = stations.map(()=>0);
  model.traverseVisible(mesh=>{
    if (!mesh.isMesh || !mesh.material.visible) return;
    const g=mesh.geometry, {position, skinWeight, skinIndex}=g.attributes;
    const v=[], w=[];
    for(let i=0;i<position.count;i++) {
      v.push(mesh.localToWorld(mesh.getVertexPosition(i,new T.Vector3())).project(camera));
      let sum=0;
      for(let k=0;skinWeight && k<4;k++) if(/^Right(ForeArm|Hand)/.test(mesh.skeleton.bones[skinIndex.getComponent(i,k)].name)) sum+=skinWeight.getComponent(i,k);
      w.push(sum);
    }
    const sign=Math.sign(mesh.matrixWorld.determinant());
    for(let i=0;i<(g.index?.count ?? position.count);i+=3) {
      const [ia,ib,ic]=[i,i+1,i+2].map(j=>g.index?g.index.getX(j):j);
      const [a,b,c]=[v[ia],v[ib],v[ic]], bx=b.x-a.x,by=b.y-a.y,cx=c.x-a.x,cy=c.y-a.y,det=bx*cy-by*cx;
      if(!det || (mesh.material.side===T.FrontSide && det*sign<=0) || (mesh.material.side===T.BackSide && det*sign>=0))continue;
      for(const [j,p] of stations.entries()) {
        const dx=p.x-a.x,dy=p.y-a.y, u=(dx*cy-dy*cx)/det, t=(bx*dy-by*dx)/det;
        if(u<0 || t<0 || u+t>1)continue;
        const z=a.z+u*(b.z-a.z)+t*(c.z-a.z);
        if(z<depths[j]) {depths[j]=z;weights[j]=(1-u-t)*w[ia]+u*w[ib]+t*w[ic];}
      }
    }
  });
  return weights.map(w=>w>.5?'1':'0').join('');
}
// Screen distal right-arm skin against other posed body regions and visible gear.
// Mixed shoulder/upper-arm seams are excluded; this is not full-body CCD.
function obstacleCrossings(model) {
  const body=model.getObjectByName('Body_Base');
  const {position,skinWeight,skinIndex}=body.geometry.attributes, g=body.geometry;
  const pts=[],region=[];
  for(let i=0;i<position.count;i++) {
    pts.push(body.localToWorld(body.getVertexPosition(i,new T.Vector3())));
    let arm=0,core=0;
    for(let k=0;k<4;k++) {
      const name=body.skeleton.bones[skinIndex.getComponent(i,k)].name, w=skinWeight.getComponent(i,k);
      if(/^Right(ForeArm|Hand)/.test(name))arm+=w;
      if(!/^Right(Shoulder|Arm|ForeArm|Hand)/.test(name))core+=w;
    }
    region.push(arm>.85?'arm':core>.75?'core':null);
  }
  const arm=[],core=[];
  for(let i=0;i<(g.index?.count??position.count);i+=3) {
    const ids=[i,i+1,i+2].map(j=>g.index?g.index.getX(j):j), group=region[ids[0]];
    if(!group || !ids.every(j=>region[j]===group))continue;
    const p=ids.map(j=>pts[j]);(group==='arm'?arm:core).push({p,box:new T.Box3().setFromPoints(p)});
  }
  model.traverseVisible(m=>{
    if(!m.isMesh || m===body || !m.material.visible)return;
    const g=m.geometry, p=Array.from({length:g.attributes.position.count},(_,i)=>m.localToWorld(m.getVertexPosition(i,new T.Vector3())));
    for(let i=0;i<(g.index?.count??p.length);i+=3){const t=[i,i+1,i+2].map(j=>p[g.index?g.index.getX(j):j]);core.push({p:t,box:new T.Box3().setFromPoints(t)});}
  });
  assert.ok(arm.length && core.length);
  const ray=new T.Ray(), hit=new T.Vector3();
  function pierces(from,to) {
    for(let i=0;i<3;i++) {
      ray.origin.copy(from[i]);ray.direction.subVectors(from[(i+1)%3],from[i]);
      const length=ray.direction.length();if(!length)continue;ray.direction.divideScalar(length);
      if(ray.intersectTriangle(...to,false,hit)&&hit.distanceTo(ray.origin)<=length)return true;
    }
    return false;
  }
  let count=0;
  const regionBox=new T.Box3();for(const a of arm)regionBox.union(a.box);
  const nearby=core.filter(b=>regionBox.intersectsBox(b.box));
  for(const a of arm)for(const b of nearby)if(a.box.intersectsBox(b.box)&&(pierces(a.p,b.p)||pierces(b.p,a.p)))count++;
  return count;
}
// Frame 160 of the two unmodified floor-origin controls, facing left. X
// reflects with facing; world-space Y/Z do not. Do not tune these to pass a
// silhouette threshold: the controls verify the existing pose is unchanged.
const control={"yasurugi": [[1.636946508, 0.90629002, 0.19688722], [1.407767261, 0.790669178, 0.025666486]], "chihaya": [[1.657031728, 0.921254035, 0.186355881], [1.468645845, 0.817524336, 0.029832561]]};
// Original first startup and first active crHeavy wrist positions (facing left),
// sampled after releasing and re-entering crouch. Neither may inherit the ready trim.
const stockAttack = {
  rensei: [[1.50176, 0.658319, 0.031121], [1.314841, 0.53471, 0.179538]],
  shogen: [[1.54568, 0.732147, 0.081275], [1.319978, 0.530312, 0.290018]],
  sayo: [[1.494685, 0.625967, 0.033326], [1.332085, 0.494406, 0.199664]],
  shizue: [[1.516907, 0.626636, 0.026863], [1.337271, 0.52431, 0.202744]],
  mitsue: [[1.493758, 0.625096, 0.01218], [1.324243, 0.500824, 0.197716]],
  yasurugi: [[1.408148, 0.781369, -0.026135], [1.308954, 0.536879, 0.250764]],
  chihaya: [[1.50101, 0.812309, -0.039903], [1.320352, 0.535664, 0.252265]]
};
const ids=['rensei','shogen','sayo','shizue','mitsue','yasurugi','chihaya'];
for(const id of ids) test(`${id}: ${control[id]?'preserve floor-origin crouch':'settled sheathed crouch near forearm'}`,async()=>{
  const defs=[BY_ID[id],BY_ID.yosai], visuals=await loadFighters(defs), results=[];
  try {
    for(const facing of [-1,1]) {
      const scene=new T.Scene(), camera=new T.PerspectiveCamera(36,16/9,.1,900),input=new Input();
      const match=new Match({p1:defs[0],p2:defs[1],arena:'kakita_garden',training:true,cpu:{}},{scene,camera,visuals,input,audio:noop,hud:noop,fx:noop});
      const [f,opp]=match.f,model=match.sprites[0].model;
      f.x=-1.5*facing;opp.x=1.5*facing;f.facing=facing;opp.facing=-facing;
      for(let i=0;i<4;i++)await new Promise(setImmediate);
      const step=()=>{input.poll();match.step();match.render();};
      const key=(type,code)=>events.dispatchEvent(Object.assign(new Event(type),{code}));
      const checkTransition=()=>{
        if(id!=='rensei' && id!=='shogen')return;
        scene.updateMatrixWorld(true);camera.updateMatrixWorld(true);
        assert.equal(obstacleCrossings(model),0,`${id}/${facing} at frame ${match.pf}: crossing during crouch transition`);
        assert.equal(visibleStations(model,camera),'11111111',`${id}/${facing} at frame ${match.pf}: hidden forearm`);
      };
      for(let i=0;i<130;i++)step();key('keydown','KeyS');
      for(let i=0;i<30;i++){step();if(i<6)checkTransition();}
      scene.updateMatrixWorld(true); camera.updateMatrixWorld(true);
      assert.equal(f.state,'crouch');assert.equal(f.facing,facing);assert.equal(match.pf,160);
      if(control[id]) {
        assert.equal(visuals.views[0].floor,0);
        for(const [j,n] of ['RightForeArm','RightHand'].entries()) {
          const [x,y,z]=control[id][j];
          assert.ok(point(model,n).distanceTo(new T.Vector3(-facing*x,y,z))<1e-6,`${id} ${n}: floor-origin control changed`);
        }
      } else results.push({facing,stations:visibleStations(model,camera),crossings:obstacleCrossings(model)});
      key('keyup','KeyS');for(let i=0;i<27;i++){step();if(i<6)checkTransition();}assert.equal(f.state,'idle');
      key('keydown','KeyS');for(let i=0;i<21;i++)step();
      key('keydown','KeyL');step();
      assert.equal(f.move?.name,'crHeavy');assert.equal(f.mf,0);
      const assertWrist=([x,y,z])=>assert.ok(point(model,'RightHand').distanceTo(new T.Vector3(-facing*x,y,z))<2e-5,`${id}/${facing} crHeavy wrist mf=${f.mf}`);
      assertWrist(stockAttack[id][0]);
      key('keyup','KeyL');step();key('keyup','KeyS');
      for(let i=0;!f.isActive() && i<40;i++)step();
      assert.ok(f.isActive());assertWrist(stockAttack[id][1]);
    }
  } finally {visuals.dispose();}
  for(const {facing,stations,crossings} of results) {
    assert.equal(stations,'11111111',`${id}/${facing}: eight foreground stations elbow to wrist; crossing pairs ${crossings}`);
    assert.equal(crossings,0,`${id}/${facing}: distal arm cuts body or gear`);
  }
});
