// CPU-only replay of the installed rig through Match.step/render (no WebGL).
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {test} from 'node:test';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c)});
const T=await import(three),RequestBase=globalThis.Request,fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends RequestBase{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},ProgressEvent:class{},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async request=>{const url=new URL(request?.url??request,repo);if(url.protocol==='blob:')return fetchBlob(request);
    assert.ok(url.href.startsWith(repo.href));try{return new Response(readFileSync(url));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const actor=BY_ID.natsuko,visuals=await loadFighters([actor,actor]),noop=new Proxy({},{get:()=>()=>0});
// Select the skin by bind weights, not by proximity to the animated floor.
function soleProbe(skin){
  const {skinIndex,skinWeight}=skin.geometry.attributes,p=new T.Vector3();
  const ids=['Left','Right'].map(side=>{
    const foot=skin.skeleton.bones.map(b=>b.name.startsWith(side+'Foot')||b.name.startsWith(side+'Toe'));
    const list=[];for(let i=0;i<skinIndex.count;i++){
      let w=0;for(let j=0;j<4;j++)if(foot[skinIndex.getComponent(i,j)])w+=skinWeight.getComponent(i,j);
      if(w>.8)list.push(i);
    }assert.ok(list.length);return list;
  });
  return ()=>{skin.updateMatrixWorld(true);return ids.map(list=>{
    let y=Infinity;for(const i of list)y=Math.min(y,skin.getVertexPosition(i,p).applyMatrix4(skin.matrixWorld).y);return y;
  });};
}
for(const face of [1,-1])test(`Hiruma anatomical footwork facing ${face}`,async t=>{
  const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return !!this.cur[p][k]&&!this.prev[p][k];},rumble(){}};
  const m=new Match({p1:actor,p2:actor,training:true,arena:'kakita_garden',cpu:{}},{scene:new T.Scene(),camera:new T.PerspectiveCamera(32,16/9,.1,100),visuals,input,fx:noop,audio:noop,hud:noop});
  try{
    await new Promise(setImmediate);
    const [a,b]=m.f,model=m.sprites[0].model;assert.ok(model.getObjectByName('Body_Base').isSkinnedMesh);
    const bones=['LeftFoot','RightFoot','LeftToeBase','RightToeBase'].map(n=>model.getObjectByName(n));
    const sole=soleProbe(model.getObjectByName('Body_Base'));
    const blade=model.getObjectByName('steel_leaf'),pts=blade.geometry.attributes.position;
    const tip=new T.Vector3();let highest=-Infinity;for(let i=0;i<pts.count;i++)if(pts.getY(i)>highest){highest=pts.getY(i);tip.fromBufferAttribute(pts,i);}
    function sample(){return bones.map(b=>b.getWorldPosition(new T.Vector3()));}
    function tick(raw={}){input.prev=input.cur;input.cur={1:raw,2:{}};m.step();assert.equal(a.facing,face);}
    for(const [name,key] of [['light','A'],['medium','B'],['crLight','A'],['crMedium','B']])await t.test(name,()=>{
      m.startRound();a.x=-1.9*face;b.x=1.9*face;a.facing=face;b.facing=-face;
      for(let i=0;i<130;i++)tick();const down=name.startsWith('cr');if(down)for(let i=0;i<12;i++)tick({down});
      const ready=sample();tick({down,[key]:true});assert.equal(a.move?.name,name);
      const {startup,active,total}=a.move, frames=[];
      do{model.parent.updateWorldMatrix(true,true);frames.push({f:a.mf,active:a.isActive(),p:sample(),knee:model.getObjectByName('LeftLeg').getWorldPosition(new T.Vector3()),hip:model.getObjectByName('LeftUpLeg').getWorldPosition(new T.Vector3()),sole:sole(),tipX:face*blade.localToWorld(tip.clone()).x});tick({down});assert.ok(frames.length<=total+1);}while(a.move);
      const recovery=sample(),start=frames[0].p, contacts=frames.filter(r=>r.active);
      assert.equal(contacts.length,active);assert.equal(contacts[0].f,startup+1);
      const untilLand=frames.filter(r=>r.f<=contacts.at(-1).f),reach=p=>(p[0].x-start[0].x)*face;
      const returning=frames.filter(r=>r.f>contacts.at(-1).f);
      const metrics={rightDrift:Math.max(...untilLand.flatMap(({p})=>[1,3].map(i=>p[i].distanceTo(start[i])))),
        leftStep:Math.min(...contacts.map(({p})=>reach(p))),leftLift:Math.max(...untilLand.map(({p})=>p[0].y-start[0].y)),
        leftLead:Math.min(...contacts.map(({p})=>(p[0].x-p[1].x)*face)),
        leftSideDrift:Math.max(...untilLand.flatMap(({p})=>[0,2].map(i=>Math.abs(p[i].z-start[i].z)))),
        landHeight:Math.max(...contacts.map(({p})=>Math.abs(p[0].y-start[0].y))),
        landDrift:Math.max(...contacts.map(({p})=>p[2].distanceTo(contacts[0].p[2]))),
        soleFloorError:Math.max(...contacts.map(r=>Math.abs(r.sole[0])),...untilLand.map(r=>Math.abs(r.sole[1]))),
        rightOnReturn:Math.max(...returning.map(({p})=>p[3].distanceTo(start[3]))),
        exitSeam:Math.max(...recovery.map((p,i)=>p.distanceTo(frames.at(-1).p[i]))),
        returnError:Math.max(...recovery.map((p,i)=>p.distanceTo(ready[i])))};
      t.diagnostic(`${name} ${contacts[0].f}–${contacts.at(-1).f} ${JSON.stringify(Object.fromEntries(Object.entries(metrics).map(([k,x])=>[k,+x.toFixed(4)])))}`);
      if(process.env.HIRUMA_FOOT_TRACE)console.log(name,face,JSON.stringify([['ready',ready],...frames.map(r=>[r.f,r.p]),['release',recovery]].map(([f,p])=>[f,...p.map(v=>v.toArray().map(x=>+x.toFixed(3)))])));
      const plant=frames.find(r=>r.f===startup),before=frames.find(r=>r.f===startup-1);
      const concurrent=frames.filter((r,i)=>i&&r.f<=startup&&r.tipX>frames[i-1].tipX+.002&&reach(r.p)>reach(frames[i-1].p)+.002);
      assert.ok(concurrent.length>=2,'left step must travel with the visible spear tip');
      assert.ok(Math.abs(plant.sole[0])<.003 && plant.p[0].distanceTo(contacts[0].p[0])<.001 && plant.p[2].distanceTo(contacts[0].p[2])<.001,'left ankle and toe must finish planting one frame before the first active frame');
      assert.ok(before.p[0].distanceTo(plant.p[0])>.002,'step must be arriving, not parked early');
      assert.ok(metrics.rightDrift<.012,'right ankle and ball must remain planted throughout windup and contact');
      assert.ok(metrics.leftStep>(key==='B'?.18:.13),'left foot must take the step toward the opponent');
      const frontHip=contacts.map(({p,hip})=>(p[0].x-hip.x)*face);
      assert.ok(contacts.every(({knee,hip})=>(knee.x-hip.x)*face>.12),'left knee should lead from the hip rather than folding down behind the planted ankle');
      assert.ok(Math.min(...frontHip)>.32,`left ankle must plant visibly ahead of its hip: ${frontHip}`);
      assert.ok(metrics.leftLead>.075 && metrics.leftSideDrift<.001,'left ankle and toe must advance directly toward the opponent without a lateral step');
      assert.ok(metrics.leftLift>.025 && metrics.landHeight<.016 && metrics.landDrift<.009,'left foot must lift and settle through contact');
      assert.ok(metrics.soleFloorError<.005 && untilLand.some(r=>r.sole[0]>.035),'the actual soles must clear and contact the floor');
      assert.ok(metrics.rightOnReturn<.015,'support foot must not skid while the left foot returns');
      assert.ok(returning.some(({p})=>reach(p)>.25*metrics.leftStep && reach(p)<.75*metrics.leftStep && p[0].y>start[0].y+.018),'missing airborne intermediate return');
      returning.reduce((prev,{p})=>{assert.ok(p[0].distanceTo(prev[0])<.075,'skipped return frames');return p;},contacts.at(-1).p);
      assert.ok(metrics.exitSeam<.045 && metrics.returnError<.055,'release must return continuously to the original stance');
    });
  }finally{m.dispose();}
});
