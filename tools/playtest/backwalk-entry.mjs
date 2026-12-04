import assert from 'node:assert/strict';
import {test} from 'node:test';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c)});
const T=await import(three),RequestBase=globalThis.Request,fetchBlob=globalThis.fetch;
let denied=0;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends RequestBase{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},
  ProgressEvent:class{},createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.BACKWALK_PUBLIC && url.pathname.includes('/local-motions-pack/')){denied++;return new Response(null,{status:404});}
    try{const bytes=readFileSync(url);return new Response(bytes);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Fighter}=await import('../../js/fighter.js'),{ROSTER}=await import('../../js/roster.js');
const {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
// Exercise idle -> WALK before any arena displacement, then the first real step.
// Rear/front are measured from the actual prior guard, not anatomical constants.
test('a zero-travel Back entry keeps guard placements until the rear opens',async()=>{
  const def=ROSTER.find(f=>f.id==='rensei'),pack=await loadFighters([def]);
  try{for(const facing of [1,-1]){
    const game={phase:'fight',pf:0,time:0},f=new Fighter(def,facing===1?1:2,game);game.f=[f];
    f.state='idle';const s=createFighterVisual(f,new T.Scene(),pack.views[0]);
    try{await new Promise(setImmediate);
      const feet=()=>['Left','Right'].map(side=>s.model.getObjectByName(side+'Foot').getWorldPosition(new T.Vector3()));
      const tick=()=>{game.pf++;game.time++;f.sf++;s.update();return feet();};
      for(let i=0;i<20;i++)tick();
      const before=feet(),rear=before[0].x*facing<before[1].x*facing?0:1,front=1-rear;
      f.state='walk';f.intent={x:-1,depth:0};
      for(let i=0;i<12;i++){
        const held=tick();assert.ok(held.every((p,k)=>Math.abs(p.x-before[k].x)<.002),'blocked entry moved a foot');
      }
      for(let i=0;i<3;i++){
        f.vx=-facing*.78*def.stats.walk/60;f.x+=f.vx;
        const step=tick();assert.ok(Math.abs(step[front].x-before[front].x)<.002,'front slid before rear plant');
      }
      assert.ok((feet()[rear].x-before[rear].x)*facing<-.015,'rear failed to open');
    }finally{s.dispose();}
  }if(process.env.BACKWALK_PUBLIC)assert.ok(denied>0,'forced pack denial');}finally{pack.dispose();}
});
