import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
const repo = new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const realFetch=globalThis.fetch, OriginalRequest=globalThis.Request;
const noPack=process.env.EVASION_PUBLIC==='1';
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},
  Request:class extends OriginalRequest {constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>new Proxy({},{get:(_,k)=>/Gradient$/.test(k)?()=>({addColorStop(){}}):()=>{}})})},
  async fetch(request){const url=new URL(request?.url??request,repo); if(url.protocol==='blob:')return realFetch(request);
    assert.ok(url.href.startsWith(repo.href));if(noPack&&url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{return new Response(readFileSync(url));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
});
const T=await import(three), {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const {BY_ID}=await import('../../js/roster.js'), {Fighter}=await import('../../js/fighter.js');
const {lowestSurface}=await import('../../js/anim/impact-recovery.js');
const {motionAvailable,localMotions,nativeRecord}=await import('../../js/anim/local-motions.js');
const v=()=>new T.Vector3();
const {EVADE:rules}=await import('../../js/evasion.js');
for(const id of (process.env.EVASION_ACTORS?.split(',')??Object.keys(BY_ID)))test(`${id} native body evasion (${noPack?'public':'installed'})`,async()=>{
  const game={phase:'fight',pf:0,projectiles:[],f:[]}, f=new Fighter(BY_ID[id],1,game);game.f.push(f);
  f.state='idle';const source=await loadFighters([f.def]), visual=createFighterVisual(f,new T.Scene(),source.views[0]);
  try{await new Promise(setImmediate);const {model,root}=visual,body=model.getObjectByName('Body_Base');assert.ok(body.isSkinnedMesh);
    const at=n=>model.getObjectByName(n).getWorldPosition(v());
    const equipped=[];model.traverse(n=>{if(/^(Held_|Hip_Saya)/.test(n.name))n.traverse(m=>{if(m.isMesh)equipped.push([n,m]);});});
    const all=Array.from({length:body.geometry.attributes.position.count},(_,i)=>i);
    const manifest=await localMotions();
    let worst=null;
    function measureGear(state,i,dir,facing){
      for(const [prop,m] of equipped){if(!prop.visible)continue;
        const a=m.geometry.attributes.position,e=m.matrixWorld.elements;
        let low=Infinity;for(let k=0;k<a.count;k++)low=Math.min(low,e[1]*a.getX(k)+e[5]*a.getY(k)+e[9]*a.getZ(k)+e[13]);
        if(!worst||worst.low>low)worst={low,prop:prop.name,state,i,dir,facing};
      }
    }
    for(const facing of [1,-1])for(const state of ['roll','dodge'])for(const dir of [1,-1]){
      Object.assign(f,{state:'idle',sf:0,facing,x:.3,z:-.2});game.pf++;visual.update();
      f.state=state;f.evadeDir=dir;const N=rules[state].duration??rules[state].frames;const up=[],depth=[],heading=[],grips=[];
      const slug=state==='roll'?'downloads--running-dive-roll-b46b9a1f49':`pro-longbow--standing-dodge-${dir>0?'right':'left'}`;
      const row=manifest.find(e=>e.folder===slug);let authored;
      if(row){assert.ok(motionAvailable(row,id));const record=await nativeRecord(row,id);
        authored=T.AnimationClip.parse(record.clip).tracks.find(t=>t.name==='Hips.quaternion').createInterpolant();}
      for(let i=0;i<N;i++){
        f.sf=i;game.pf++;f.runEvade();f.x+=f.vx;f.z+=f.vz;
        visual.update();root.updateMatrixWorld(true);const hips=at('Hips'), axis=at('Head').sub(hips).normalize();
        up.push(axis.y);depth.push(at('LeftFoot').z-at('RightFoot').z);
        heading.push(Math.atan2(axis.x*facing,axis.y));
        if(process.env.EVASION_FEET && facing===1 && dir===1)console.log('EVDIAG',state,i,...['LeftFoot','RightFoot'].flatMap(n=>[at(n).y.toFixed(2),at(n).z.toFixed(2)]),axis.y.toFixed(2));
        if(['natsuko','sachiko'].includes(id)){
          const palm=s=>at(s+'Hand').lerp(at(s+'HandMiddle1'),id==='natsuko'?.76:.72);
          grips.push(palm('Left').distanceTo(palm('Right')));
        }
        if(i>0 && i<N-1){measureGear(state,i,dir,facing);
          assert.ok(Math.hypot(root.position.x-f.x,root.position.z-f.z)<1e-7,'doubled root travel');
          if(i%2===0){const low=lowestSurface(body,all,v());assert.ok(Math.abs(low-f.y)<.018,`${id} ${state} ${i} body floor ${low}`);}
        }
        if(authored&&i===5){const phase=i/(N-1),t=state==='roll'?T.MathUtils.lerp(.18,1.55,dir>0?phase:1-phase):row.duration*phase;
          assert.ok(model.getObjectByName('Hips').quaternion.angleTo(new T.Quaternion().fromArray(authored.evaluate(t)).normalize())<.002,'wrong native clip or section');}
        if(i===Math.floor(N/2)){const head=at('Head');visual.update();assert.ok(at('Head').distanceTo(head)<1e-6,'fixed-tick pose drift');}
      }
      const arc=heading.slice(1).reduce((sum,a,i)=>sum+Math.atan2(Math.sin(a-heading[i]),Math.cos(a-heading[i])),0);
      if(process.env.EVASION_TRACE && facing===1)console.log('EVDIAG',id,state,dir,'arc',arc.toFixed(2),'grip range',Math.min(...grips).toFixed(2),Math.max(...grips).toFixed(2));
      if(grips.length)assert.ok(Math.max(...grips.slice(2,-2))<(id==='sachiko'?.31:.42),'support palm left the grip');
      if(state==='roll'){assert.ok(Math.min(...up)<-.50,`roll never inverted: ${Math.min(...up)}`);assert.ok(dir*arc>Math.PI*1.7,`wrong signed revolution: ${arc}`);}
      else assert.ok(Math.max(...depth)-Math.min(...depth)>.08,'dodge must articulate the stepping legs');
    }
    assert.ok(!worst || worst.low>=-.006,JSON.stringify(worst));
  }finally{visual.dispose();source.dispose();}
});
