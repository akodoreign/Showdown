// Final installed visual update on real roster GLBs; feed position/state samples,
// never advance a Match, run AI, open a socket, or construct a renderer.
import assert from 'node:assert/strict';
import {after,test} from 'node:test';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {freemem} from 'node:os';
import {registerHooks} from 'node:module';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const receipt=process.env.SIDE_WALK_RECEIPT,pins={},cases=[];
const pin=(url,bytes)=>{if(receipt && url.startsWith(repo.href))pins[decodeURIComponent(url.slice(repo.href.length))]=createHash('sha256').update(bytes).digest('hex');};
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c),
  load(url,ctx,next){const result=next(url,ctx);if(result.source!=null)pin(url,result.source);return result;}});
after(()=>{if(receipt){
  const rel=path.relative(fileURLToPath(repo),path.resolve(receipt));
  assert.ok(rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'keep QA receipts outside the checkout');
  writeFileSync(receipt,JSON.stringify({pack:denied?'missing':'installed',pins,cases}));
}});
const T=await import(three),RequestBase=globalThis.Request,fetchBlob=globalThis.fetch;
let denied=0;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends RequestBase{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},
  ProgressEvent:class{},createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.SIDE_WALK_PUBLIC && url.pathname.includes('/local-motions-pack/')){denied++;return new Response(null,{status:404});}
    try{const bytes=readFileSync(url);pin(url.href,bytes);return new Response(bytes);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Fighter}=await import('../../js/fighter.js'),{ROSTER}=await import('../../js/roster.js');
const {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const sides=['Left','Right'];
for(const def of ROSTER)test(def.id+' step out then gather',async()=>{
  assert.ok(freemem()/2**30>8.5,'RAM reserve');
  const pack=await loadFighters([def]);
  try{for(const face of [1,-1])for(const z of [1,-1])for(const x of [0,1,-1]){
    const game={phase:'fight',pf:0,time:0},f=new Fighter(def,face===1?1:2,game);game.f=[f];
    Object.assign(f,{state:'idle',x:0});const view=pack.views[0],h=view.height;
    const s=createFighterVisual(f,new T.Scene(),view);
    try{await new Promise(setImmediate);assert.ok(s.model.getObjectByName('Body_Base').isSkinnedMesh);
      const legs=sides.map(k=>s.model.getObjectByName(k+'Foot'));
      const feet=()=>legs.map(b=>b.getWorldPosition(new T.Vector3()));
      const tick=(state,forward=0,depth=0)=>{
        f.sf=f.state===state?f.sf+1:0;f.state=state;f.intent={x:forward,depth};game.pf++;game.time++;
        const speed=def.stats.walk/60/Math.max(1,Math.hypot(forward,depth));
        f.vx=face*forward*(forward<0?.78:1)*speed;f.vz=depth*.84*speed;f.x+=f.vx;f.z+=f.vz;
        s.update();return feet();
      };
      for(let t=0;t<18;t++)tick('idle');
      const idle=feet();
      const start=tick('walk',x,z),lead=(start[0].z-start[1].z)*z>0?0:1,trail=1-lead;
      const label=`${def.id} face=${face} x=${x} z=${z}`;
      let maxLead=0,leadSwings=0,followSwings=0,moving=-1,prev=start;
      const at=n=>s.model.getObjectByName(n).getWorldPosition(new T.Vector3());
      const toes=()=>sides.map(k=>at(k+'ToeBase'));
      let prevToe=toes(),maxGather=0,opened=0,maxSlide=0;
      const horizontal=(a,b)=>Math.hypot(a.x-b.x,a.z-b.z);
      assert.ok(horizontal(start[trail],idle[trail])<.001*h,`${label} planted foot slid on entry: ${horizontal(start[trail],idle[trail])}`);
      for(let t=0;t<48;t++){
        const p=tick('walk',x,z),lift=p.map((v,i)=>(v.y-start[i].y)/h);
        const toe=toes(),width=(p[lead].z-p[trail].z)*z/h;
        opened=Math.max(opened,width);maxGather=Math.max(maxGather,opened-width);
        const slide=Math.min(...p.map((v,i)=>Math.max(horizontal(v,prev[i]),horizontal(toe[i],prevToe[i]))));
        maxSlide=Math.max(maxSlide,slide);
        assert.ok(slide<.001*h,`${label} t${t}: neither foot planted (${slide})`);
        const upright=at('Head').sub(at('Hips')).normalize().y;
        // The first five ticks still belong to each weapon's authored guard exit.
        if(t>=5)assert.ok(upright>.72,`${label} t${t} lost upright guard: ${upright}`);
        assert.ok(Math.hypot(s.root.position.x-f.x,s.root.position.z-f.z)<1e-7,label+' duplicate root travel');
        if(t===15){s.update();assert.ok(feet().every((v,i)=>v.distanceTo(p[i])<.001*h),label+' moved on repeat render');}
        prev=p;prevToe=toe;
        const high=lift[0]>lift[1]?0:1;
        if(lift[high]>.012 && high!==moving){
          if(moving<0)assert.equal(high,lead,label+' wrong first foot');
          moving=high;if(high===lead)leadSwings++;else followSwings++;
        }
        maxLead=Math.max(maxLead,((p[lead].z-p[trail].z)-(start[lead].z-start[trail].z))*z/h);
        assert.ok((p[lead].z-p[trail].z)*z>0,label+' crossed depth lanes');
        const across=at('LeftUpLeg').sub(at('RightUpLeg'));across.y=0;
        assert.ok(p[0].clone().sub(p[1]).dot(across)>0,label+' crossed anatomical lanes');
      }
      assert.ok(maxLead>.075 && maxGather>.075 && leadSwings>=2 && followSwings>=2,`${label} opening=${maxLead} swings ${leadSwings}/${followSwings}`);
      if(receipt)cases.push({id:def.id,face,x,z,openingHeightFraction:maxLead,gatherHeightFraction:maxGather,supportSlideMetres:maxSlide});
      // Hold against a rail mid-swing; then release and settle to idle.
      if(!x){
        let raised=feet();for(let j=0;j<18 && !raised.some((pt,i)=>pt.y-start[i].y>.019*h);j++)raised=tick('walk',0,z);
        assert.ok(raised.some((pt,i)=>pt.y-start[i].y>.019*h));
        for(let j=0;j<38;j++){game.pf++;f.sf++;s.update();}
        assert.ok(feet().every((pt,i)=>pt.y-start[i].y<.015*h),label+' foot suspended at rail');
      }
      for(let j=0;j<42;j++)tick('idle');
      const settled=feet();for(let j=0;j<8;j++)tick('idle');
      assert.ok(feet().every((pt,i)=>pt.distanceTo(settled[i])<.018*h),label+' failed to settle');
      // Reverse in WALK, then verify stock forward and backward walking.
      for(const [dx,dz] of [[x,z],[x,-z],[1,0],[-1,0]]){
        const first=feet();let last=first;
        for(let j=0;j<(dz?24:48);j++){
          last=tick('walk',dx,dz);
          if(dz)assert.ok((last[lead].z-last[trail].z)*z>0,label+' crossover on reversal');
        }
        for(let i=0;i<2;i++)assert.ok((dz?(last[i].z-first[i].z)*dz:(last[i].x-first[i].x)*dx*face)>.06*h,`${label} ${dx},${dz} ${sides[i]} delta ${last[i].clone().sub(first[i]).toArray()}`);
      }
      // Tap evade retains its own full-body heading with depth held.
      f.evadeDir=z;for(let j=0;j<=7;j++)tick('dodge',0,z);
      assert.ok(Math.abs(s.model.rotation.y-Math.PI/2)<.01,label+' tap evade overridden');
    }finally{s.dispose();}
  }if(process.env.SIDE_WALK_PUBLIC)assert.ok(denied>0);}finally{pack.dispose();}
});
