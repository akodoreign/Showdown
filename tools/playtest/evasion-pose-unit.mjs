import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
// Run normally for the installed native records; EVASION_PUBLIC=1 forces manifest 404.
// EVASION_ACTORS=comma,separated limits the default full-roster CPU sweep.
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
      f.state=state;f.evadeDir=dir;const N=rules[state].duration??rules[state].frames;const up=[],depth=[],heading=[],grips=[],feet=[];
      const slug=state==='roll'?'downloads--running-dive-roll-b46b9a1f49':`pro-longbow--standing-dodge-${dir>0?'right':'left'}`;
      const row=manifest.find(e=>e.folder===slug);let authored;
      if(manifest.length)assert.ok(row,`missing installed donor: ${slug}`);
      if(row){assert.ok(motionAvailable(row,id));const record=await nativeRecord(row,id);
        authored=T.AnimationClip.parse(record.clip).tracks.find(t=>t.name==='Hips.quaternion').createInterpolant();}
      for(let i=0;i<N;i++){
        f.sf=i;game.pf++;f.runEvade();f.x+=f.vx;f.z+=f.vz;
        visual.update();root.updateMatrixWorld(true);const hips=at('Hips'), axis=at('Head').sub(hips).normalize();
        up.push(axis.y);depth.push(at('LeftFoot').z-at('RightFoot').z);
        heading.push(Math.atan2(axis.x*facing,axis.y));
        feet.push(['LeftFoot','RightFoot'].map(n=>at(n).z));
        if(['natsuko','sachiko'].includes(id)){
          const palm=s=>at(s+'Hand').lerp(at(s+'HandMiddle1'),id==='natsuko'?.76:.72);
          grips.push(palm('Left').distanceTo(palm('Right')));
        }
        measureGear(state,i,dir,facing);
        assert.ok(Math.hypot(root.position.x-f.x,root.position.z-f.z)<1e-7,'doubled root travel');
        const low=lowestSurface(body,all,v());assert.ok(Math.abs(low-f.y)<.001,`${id} ${state} ${i} body floor ${low}`);
        if(authored&&i===5){const phase=state==='roll'?.94*T.MathUtils.smoothstep(i,0,rules.roll.travelFrames+2):i/(N-1);
          const t=state==='roll'?T.MathUtils.lerp(.05,1.55,dir>0?phase:1-phase):row.duration*phase;
          assert.ok(model.getObjectByName('Hips').quaternion.angleTo(new T.Quaternion().fromArray(authored.evaluate(t)).normalize())<.002,'wrong native clip or section');}
        if(i===Math.floor(N/2)){const head=at('Head');visual.update();assert.ok(at('Head').distanceTo(head)<1e-6,'fixed-tick pose drift');}
      }
      const arc=heading.slice(1).reduce((sum,a,i)=>sum+Math.atan2(Math.sin(a-heading[i]),Math.cos(a-heading[i])),0);
      if(process.env.EVASION_TRACE && facing===1)console.log(id,state,dir,'turn radians',arc.toFixed(2),'grip m',grips.length?[Math.min(...grips),Math.max(...grips)]:null);
      if(grips.length)assert.ok(Math.max(...grips.slice(2,-2))<(id==='sachiko'?.31:.42),'support palm left the grip');
      if(state==='roll'){assert.ok(Math.min(...up)<-.50,`roll never inverted: ${Math.min(...up)}`);assert.ok(dir*arc>Math.PI*1.7,`wrong signed revolution: ${arc}`);
        assert.ok(up[rules.roll.travelFrames+2]>.40,'roll still inverted after travel ended');}
      else {
        assert.ok(Math.max(...depth)-Math.min(...depth)>.08,'dodge must articulate the stepping legs');
        const lead=dir*(feet[0][0]-feet[0][1])>0?0:1,trail=1-lead;
        assert.ok(Math.abs(feet[3][trail]-feet[0][trail])<.035,`push foot slipped: ${feet[3][trail]-feet[0][trail]}`);
        assert.ok(Math.abs(feet[12][lead]-feet[9][lead])<.035,'landing foot slid through recovery');
      }
    }
    // Wall-bound dodge, interruption and unarmed roll: appearance must return
    // to its normal owner, without reviving a dropped prop or moving the model.
    f.z=1.65;f.state='idle';game.pf++;visual.update();
    const ankle=at('LeftFoot');f.evadeDir=1;f.state='dodge';
    for(let i=0;i<4;i++){f.sf=i;game.pf++;f.runEvade();visual.update();assert.equal(root.position.z,1.65);}
    assert.ok(Math.abs(at('LeftFoot').z-ankle.z)<.05,'travel predicted through wall');
    f.state='roll';f.disarmed=true;f.evadeDir=-1;f.sf=9;game.pf++;visual.update();
    for(const [prop] of equipped)if(prop.name.startsWith('Held_'))assert.equal(prop.visible,false,'disarm ignored');
    f.state='idle';f.sf=0;game.pf++;visual.update();
    assert.ok(at('Head').sub(at('Hips')).normalize().y>.75,'roll leaked into idle');
    assert.ok(!worst || worst.low>=-.006,JSON.stringify(worst));
  }finally{visual.dispose();source.dispose();}
});
