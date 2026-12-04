// Actual input -> ordinary heavy connects -> Match.render on each installed victim.
// Visual-only neck response must not move the torso, hands or weapon sockets.
import assert from 'node:assert/strict';import {test} from 'node:test';
import {registerHooks} from 'node:module';import {readFileSync} from 'node:fs';import {freemem} from 'node:os';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:(s,c,n)=>s==='three'?{url:three,shortCircuit:true}:n(s,c)});
const T=await import(three),Req=Request,fetch0=fetch;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return fetch0(req);assert.ok(u.href.startsWith(repo.href));if(process.env.HEAD_PUBLIC&&u.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});try{return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{ROSTER,BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const {restoreOpponentGaze,applyOpponentGaze}=await import('../../js/anim/opponent-gaze.js');
const q=()=>new T.Quaternion(),quiet=new Proxy({},{get:()=>()=>0});
for(const def of ROSTER)test(`${def.id}: actual standing hit recoils, holds in hitstop, and recovers in either slot`,async()=>{
  assert.ok(freemem()>8.4*2**30);const hitter=BY_ID.natsuko,assets=await loadFighters([def,hitter]);
  try{for(const slot of [0,1]){const defs=slot?[hitter,def]:[def,hitter],views=slot?[...assets.views].reverse():assets.views;
    const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
    const m=new Match({p1:defs[0],p2:defs[1],timer:0},{input,visuals:{views,dispose(){}},scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:quiet,hud:quiet,fx:quiet});
    try{await new Promise(setImmediate);const a=m.f[slot],att=m.f[1-slot],sprite=m.sprites[slot];m.phase='fight';m.pf=101;m.f.forEach((f,i)=>{f.toNeutral();f.x=i?.37:-.37;f.z=0;});
      const neck=sprite.model.getObjectByName('Neck');let peak=0,holds=0,last=0,prevAt=-1,prevDelta;
      for(let n=0;n<85;n++){input.prev=input.cur;input.cur={1:{},2:{}};if(n===10)input.cur[att.side]={C:true};m.step();
        if(a.state!=='hitstun')continue;assert.ok(a.visualHeadHit?.heavy);assert.equal(a.visualHitRole,'side-reaction');
        const shown=neck.quaternion.clone();restoreOpponentGaze(m);const delta=shown.multiply(neck.quaternion.clone().invert()).normalize();applyOpponentGaze(m);
        const angle=delta.angleTo(q());if(a.sf===prevAt){holds++;assert.ok(delta.angleTo(prevDelta)<1e-6,'recoil drifted in hitstop');}
        prevAt=a.sf;prevDelta=delta;last=angle;peak=Math.max(peak,angle);
      }
      assert.ok(a.hp<a.maxHp&&holds>=4);assert.ok(peak>.08&&peak<.29,`head recoil ${peak}`);assert.ok(last<.002,'did not return to stock');
    }finally{m.dispose();}}
  }finally{assets.dispose();}
});