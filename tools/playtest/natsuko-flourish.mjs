// CPU only: actual installed actor, equipment callbacks and deformed skeleton; no renderer.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {registerHooks} from 'node:module';
import {existsSync, readFileSync} from 'node:fs';
import {freemem} from 'node:os';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c)});
const T=await import(three), Base=globalThis.Request, fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends Base{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},ProgressEvent:class{},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.FLOURISH_PUBLIC && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    return existsSync(url)?new Response(readFileSync(url)):new Response(null,{status:404});}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js');
const {loadFighters}=await import('../../js/live-fighter.js');
assert.ok(freemem()>8.5*2**30,'8 GiB reserve');
const def=BY_ID.natsuko, assets=await loadFighters([def]),v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z);
const quiet=new Proxy({},{get:()=>()=>0});
function match(){
  const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(){return false;},rumble(){}};
  return new Match({p1:def,p2:def,timer:0,rounds:2},{input,audio:quiet,hud:quiet,fx:quiet,scene:new T.Scene(),
    camera:new T.PerspectiveCamera(),visuals:{views:[assets.views[0],assets.views[0]],dispose(){}}});
}
function rig(s){
  const get=n=>s.model.getObjectByName(n), prop=get('Held_Yari'),root=s.root;
  const lane=p=>root.worldToLocal(p), at=n=>lane(get(n).getWorldPosition(v()));
  const point=p=>lane(prop.localToWorld(p));
  const axis=()=>point(v(0,1)).sub(point(v())).normalize();
  return {get,prop,at,point,axis};
}
function travel(a){return a.slice(1).reduce((sum,x,i)=>sum+x.angleTo(a[i]),0);}
test('muted first speaker rolls the mounted yari before the 16-tick handoff',async t=>{
  t.mock.method(Math,'random',()=>.01);const m=match(),a=rig(m.sprites[0]),rows=[];
  try{await new Promise(setImmediate);m.render();assert.equal(m.replyFrame,16);assert.equal(m.fightFrame,100);
    for(let i=0;i<=16;i++){
      if(i)m.step();rows.push(a.axis());
      if(process.env.FLOURISH_TRACE && i===0){
        for(const n of ['RightArm','RightForeArm','RightHand','LeftArm','LeftForeArm','LeftHand','Hips','Spine','RightUpLeg','LeftUpLeg','Head'])console.log(n,a.at(n).toArray());
        for(const n of ['shaft','steel_leaf','primary_wrap']){const g=a.get(n);g.geometry.computeBoundingBox();console.log(n,a.prop.worldToLocal(g.localToWorld(g.geometry.boundingBox.min.clone())).toArray(),a.prop.worldToLocal(g.localToWorld(g.geometry.boundingBox.max.clone())).toArray());}
        console.log('mount',a.prop.scale.toArray(),a.point(v()).toArray(),m.sprites[0].model.quaternion.toArray());
      }
    }
    assert.equal(m.f[0].emoteCue,null);assert.equal(m.f[1].emoteCue.kind,'intro');
    assert.ok(travel(rows)>5.8,`actual shaft swept only ${travel(rows)} rad`);
    assert.ok(rows[16].y>.995,'grounded stock carry at handoff');
  }finally{m.dispose();}
});
test('second intro reverses the wheel and returns to the planted shaft before Fight',async t=>{
  t.mock.method(Math,'random',()=>.99);const m=match(),first=rig(m.sprites[0]),reply=rig(m.sprites[1]);
  try{await new Promise(setImmediate);m.render();const short=[],long=[];
    for(let pf=0;pf<100;pf++){
      if(pf)m.step();if(pf<16)short.push(first.axis());else long.push(reply.axis());
      if(pf>=80)assert.ok(reply.axis().y>.999,'stock carry after the cue');
    }
    for(const series of [short,long]){
      const sweep=series.slice(1).reduce((sum,d,i)=>sum+Math.atan2(d.x*series[i].y-d.y*series[i].x,d.x*series[i].x+d.y*series[i].y),0);
      assert.ok(sweep < -5.8,`second line should reverse the first wheel, got ${sweep}`);
      assert.ok(Math.max(...series.map(d=>Math.abs(d.z)))>.15,'second line uses a distinct tilted plane');
    }
    m.step();assert.equal(m.phase,'fight');assert.equal(m.f[1].emoteCue,null);
  }finally{m.dispose();}
});
function ko(m,side){while(m.phase!=='fight')m.step();m.f[1-side].hp=1;m.timeUp();}
function toPF(m,pf){while(m.pf<pf)m.step();}
test('intermediate KO: one quick palm wheel then a steady catch',async()=>{
  const m=match();try{await new Promise(setImmediate);ko(m,0);toPF(m,110);
    const a=rig(m.sprites[0]),series=[];assert.equal(m.f[0].emoteCue.kind,'roundWin');
    for(let t=0;t<=60;t++){
      if(t)m.step();series.push(a.axis());
      if(process.env.FLOURISH_TRACE&&[0,10,20,40].includes(t))console.log('round',t,m.f[0].sf,a.axis().toArray(),a.at('RightHand').toArray(),a.point(v()).toArray(),a.at('Hips').toArray());
    }
    assert.ok(travel(series.slice(0,35))>5.9,`round flourish travel: ${travel(series.slice(0,35))}`);
    assert.ok(travel(series.slice(36))<.08,'shaft not caught');
  }finally{m.dispose();}
});
test('displayed quote: quick two-lobed blade path, catch, then three distinct hip finishes in both facings',async t=>{
  let index=0;t.mock.method(Math,'random',()=>(index+.5)/3);
  for(const side of [0,1]){const catches=[];
    for(index=0;index<3;index++){const m=match();try{await new Promise(setImmediate);ko(m,side);const f=m.f[side],r=rig(m.sprites[side]);
      f.wins=1;toPF(m,140);assert.equal(f.emoteCue.startFrame,30);assert.equal(m.quote,def.quotes[index]);
      const rows=[];for(let age=0;age<=90;age++){
        if(age)m.step();rows.push(r.axis());
        if(age===31){const p=r.at('RightHand');m.hitstop=2;m.step();m.step();assert.ok(rows[age].distanceTo(r.axis())<1e-6 && p.distanceTo(r.at('RightHand'))<1e-6);}
      }
      // Signed areas of the real blade direction as seen in the arena side view.
      // Two windmills retracing the same disk do not qualify as a figure eight.
      function area(part){return part.reduce((a,d,i)=>{const next=part[(i+1)%part.length];return a+(d.x*next.y-d.y*next.x)/2;},0);}
      const lobe=[area(rows.slice(10,31)),area(rows.slice(30,51))];
      assert.ok(lobe[0]*lobe[1]<-.04,`opposed projected lobes: ${lobe}`);
      assert.ok(rows[10].distanceTo(rows[30])<.14&&rows[30].distanceTo(rows[50])<.14,'lobes miss their crossing');
      assert.ok(travel(rows.slice(65))<.05,'blade still moving after catch');
      const hip=r.at('LeftUpLeg'),palm=r.at('LeftHandMiddle1');
      assert.ok(palm.distanceTo(hip)<.23,`free palm ${palm.distanceTo(hip)} m from hip`);
      assert.ok(r.at('LeftForeArm').z<palm.z-.045,'elbow must read outside the hip');
      for(const prev of catches)assert.ok(r.axis().angleTo(prev)>.3,'different line, same catch attitude');
      catches.push(r.axis());
    }finally{m.dispose();}}
  }
});
