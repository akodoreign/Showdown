import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
const hash = data => createHash('sha256').update(data).digest('hex');
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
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
    try { const data=readFileSync(url); return new Response(data); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});

// Socketless native Match replay. Set STANDING_TRACE to retain a before/after geometry trace.
const v=()=>new T.Vector3(), def=BY_ID.natsuko, other=BY_ID.gendo;
const visuals=await loadFighters([def,other]);
const traces=[];
for(const face of [1,-1])test(`low planted and carried rear arm, facing ${face}`,async()=>{
  const scene=new T.Scene(), input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed:()=>false,rumble() {}};
  const match=new Match({p1:def,p2:other,arena:'kakita_garden',training:true,cpu:{}},
    {scene,visuals,camera:new T.PerspectiveCamera(),input,audio:noop,hud:noop,fx:noop});
  const [a,b]=match.f, {model}=match.sprites[0], bone=n=>model.getObjectByName(n);
  const controls=['LeftFoot','RightFoot','Hips','Head'];
  try {
    await new Promise(setImmediate);
    match.startRound();a.x=-face*.405;b.x=face*.405;a.facing=face;b.facing=-face;
    const rows=[];
    for(let i=0;i<240;i++){
      match.step();model.parent.updateMatrixWorld(true);
      assert.equal(a.facing,face);assert.ok(['intro','idle'].includes(a.state));
      const [shoulder,elbow,wrist,knuckle]=['Arm','ForeArm','Hand','HandMiddle1'].map(n=>bone('Right'+n).getWorldPosition(v()));
      const grip=bone('RightHand').localToWorld(new T.Vector3(-.024,-.11681,.03238));
      const elevation=(a,b)=>T.MathUtils.radToDeg(Math.asin(b.clone().sub(a).normalize().y));
      const local=n=>model.worldToLocal(bone(n).getWorldPosition(v()));
      const left=local('LeftHand'),ls=local('LeftArm'),hip=local('Hips'),lel=local('LeftForeArm');
      rows.push({freeDrop:ls.y-left.y,ownSide:(left.x-hip.x)*Math.sign(ls.x-hip.x),elbowFall:ls.y-lel.y,tick:match.pf,state:a.state,upper:elevation(shoulder,elbow),fore:elevation(elbow,wrist),
        gripRise:grip.y-elbow.y, hipDelta:grip.y-bone('RightUpLeg').getWorldPosition(v()).y,wristBend:T.MathUtils.radToDeg(wrist.clone().sub(elbow).angleTo(knuckle.clone().sub(wrist))),
        points:[shoulder,elbow,wrist,grip].map(p=>p.toArray()), matrices:controls.map(n=>bone(n).matrixWorld.toArray())});
    }
    traces.push({face,controls,rows});
    if(process.env.STANDING_TRACE)writeFileSync(process.env.STANDING_TRACE,JSON.stringify(traces));
    assert.deepEqual([...new Set(rows.map(x=>x.state))],['intro','idle']);
    const min=k=>Math.min(...rows.map(x=>x[k])),max=k=>Math.max(...rows.map(x=>x[k]));
    const invariant=hash(JSON.stringify(rows.map(r=>r.matrices.map(m=>m.map(x=>Math.round(x*1e6))))));
    console.log({face,invariant,upper:[min('upper'),max('upper')],fore:[min('fore'),max('fore')],gripRise:[min('gripRise'),max('gripRise')],maxWristBend:max('wristBend')});
    // Full world transforms at every tick, quantized to 1e-6, recorded before the arm fix.
    assert.equal(invariant,face===1?'39e73fa75f14c0ac392126b8b99c83ddcc602b5f8147a4c4b4cbf517f4c3d11f':
      '028b3a2a634cbc4d7adb27664b7ec61918f2b451da8249d17eea953644b49553','unaffected feet, hips and head must stay put');
    assert.ok(max('upper')< -55 && max('fore')< -22 && max('gripRise')<-.10 && min('hipDelta')>-.30 && max('hipDelta')<.05,'arm must descend to a low fist beside the hip or upper thigh, even with the spear planted');
    assert.ok(min('freeDrop')>.43 && min('ownSide')>.16 && min('elbowFall')>.18,'free hand must hang by its own hip, not across the chest');
    assert.ok(max('wristBend')<=35,'do not buy the elbow silhouette by kinking the wrist');
  }finally{match.dispose();}
});
