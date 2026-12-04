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
    assert.ok(url.href.startsWith(repo.href));if(process.env.TAUNT_PUBLIC && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    return existsSync(url)?new Response(readFileSync(url)):new Response(null,{status:404});}});
const {Fighter}=await import('../../js/fighter.js'),{ROSTER}=await import('../../js/roster.js');
const {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), dist=(a,b)=>Math.max(...a.map((point,i)=>point.distanceTo(b[i])));
const json=path=>JSON.parse(readFileSync(new URL(path,repo)));
const actors=ROSTER.filter(d=>!process.env.TAUNT_ACTOR || d.id===process.env.TAUNT_ACTOR);assert.ok(actors.length);
for(const def of actors)test(`${def.id}: cue variants reach the mounted rig in both facings`,async()=>{
  assert.ok(freemem()>8.5*2**30,'8 GiB RAM reserve');
  const assets=await loadFighters([def]);const game={phase:'ko',pf:120,fightFrame:999,projectiles:[]};
  const f=new Fighter(def,1,game);game.f=[f];game.koWinner=f;f.state='win';f.sf=120;
  const s=createFighterVisual(f,new T.Scene(),assets.views[0]);
  try{
    await new Promise(setImmediate);
    const mesh=s.model.getObjectByName('Body_Base');assert.ok(mesh.isSkinnedMesh);
    const marks=['LeftHandMiddle1','RightHandMiddle1','LeftForeArm','RightForeArm','Head'];
    const probes=[];
    for(const side of ['Left','Right']){
      const isHand=mesh.skeleton.bones.map(b=>b.name.startsWith(side+'Hand'));
      const weights=mesh.geometry.attributes.skinWeight,joints=mesh.geometry.attributes.skinIndex;
      for(let i=0;i<weights.count;i++){
        let w=0;for(let j=0;j<4;j++)if(isHand[joints.getComponent(i,j)])w+=weights.getComponent(i,j);
        if(w>.75){probes.push(i);break;}
      }
    }
    assert.equal(probes.length,2,'each hand has a weighted skin probe');
    const rigLengths=mesh.skeleton.bones.filter(b=>/ForeArm|^LeftLeg$|^RightLeg$/.test(b.name)).map(b=>[b,b.position.length()]);
    const prop=assets.views[0].equippedWeapon && s.model.getObjectByName('Held_'+assets.views[0].equippedWeapon.replace(/^./,c=>c.toUpperCase()));
    if(assets.views[0].equippedWeapon)assert.ok(prop,'installed primary mount');
    const poseMarks=()=>marks.map(n=>s.model.getObjectByName(n).getWorldPosition(v())).concat(
      probes.map(i=>mesh.getVertexPosition(i,v()).applyMatrix4(mesh.matrixWorld)));
    const sample=()=>{s.update();s.root.updateMatrixWorld(true);
      for(const [b,length] of rigLengths)assert.ok(Math.abs(b.position.length()-length)<1e-6,'limb stretched: '+b.name);
      if(prop)assert.equal(prop.visible,!f.disarmed,'primary visibility');
      const points=poseMarks();assert.ok(points.every(p=>Number.isFinite(p.lengthSq())));return points;
    };
    const {emoteTake}=await import('../../js/anim/taunt-emotes.js');
    const introCount=json(`assets/voice/en/${def.id}/voice.json`).intro;
    const contexts=[['intro',introCount],['win',def.quotes.length],['roundWin',1],['taunt',1]];
    const hasPack=!process.env.TAUNT_PUBLIC && existsSync(new URL('js/anim/local-motions-pack/manifest.json',repo));
    for(const [kind,count] of contexts)for(let index=0;index<count;index++){
      const take=emoteTake(def.id,kind,index);
      assert.equal(assets.views[0].emoteTakes.has(take.id),!!(hasPack && take.folder),`${def.id}: expected actor-specific record for ${kind}/${index}`);
    }
    for(const face of [1,-1]){
      f.facing=face;
      for(const [kind,count] of [['win',def.quotes.length],['intro',introCount]]){
        f.state=kind;game.phase=kind==='win'?'ko':'intro';f.emoteCue=null;
        for(let age=0;age<=16;age++){f.sf=64+age;game.pf=f.sf;sample();}
        f.sf=game.pf=120;const poses=[];
        for(let index=0;index<count;index++){
          f.emoteCue={kind,index,startFrame:80};const pose=sample();
          for(const prior of poses)assert.ok(dist(pose,prior)>.035,`${kind} ${index} indistinguishable: ${dist(pose,prior)} m`);
          assert.ok(dist(sample(),pose)<1e-4,`${kind}: hitstop advanced pose`);
          poses.push(pose);
        }
      }
      f.state='win';game.phase='ko';f.emoteCue=null;
      for(let t=0;t<=16;t++){f.sf=t;game.pf=110+t;sample();}
      f.sf=40;game.pf=150;const noCue=sample();
      f.emoteCue={kind:'roundWin',index:2,startFrame:40};assert.ok(dist(sample(),noCue)<1e-4,'cue must start at its own zero');
      f.emoteCue.startFrame=0;const round=sample();assert.ok(dist(round,noCue)>.035,'round signature not posed');
      assert.ok(dist(sample(),round)<1e-4,'frozen round win');
      if(def.id==='akuro'){
        // Nonfinal stomp age 63, on the actual chest-to-skull skin. The face
        // stays expressive; hand movement or a short bone alone is not a pass.
        f.sf=63;game.pf=173;sample();const p=mesh.geometry.attributes.position;
        const rest=v().fromBufferAttribute(p,11727).distanceTo(v().fromBufferAttribute(p,3802));
        const posed=mesh.getVertexPosition(11727,v()).distanceTo(mesh.getVertexPosition(3802,v()));
        assert.ok(posed/rest<1.68,`Akuro round-win neck folded onto chest: ${posed/rest}, facing ${face}`);
      }
      f.state='taunt';game.phase='fight';const combat=[];
      for(let t=0;t<60;t++){f.sf=t;game.pf=200+t;const pose=sample();if([0,12,30,45,58].includes(t))combat.push(pose);}
      assert.ok(dist(combat[1],combat[3])>.035 || dist(combat[1],combat[2])>.035,'combat performance has no movement');
      f.state='idle';f.sf=1;const idle=sample();f.emoteCue=null;
      assert.ok(dist(sample(),idle)<1e-4,'stale win cue leaked into idle');
      if(prop){f.disarmed=true;f.state='taunt';f.sf=30;sample();f.disarmed=false;}
    }
  }finally{s.dispose();assets.dispose();}
});

test('every declared take has an eligible shipped motion; signatures are unique across the roster',async()=>{
  const {emoteTake}=await import('../../js/anim/taunt-emotes.js');
  assert.equal(typeof emoteTake,'function','cue router should resolve all four contexts');
  const bank=json('js/anim/humanoid-motions.json'),{legacyMotionAvailable,motionAvailable}=await import('../../js/anim/local-motions.js');
  const privatePath='js/anim/local-motions-pack/manifest.json';
  const native=process.env.TAUNT_PUBLIC || !existsSync(new URL(privatePath,repo))?null:json(privatePath);
  assert.ok(!emoteTake('yasurugi','win',1,true).folder,'do not mime sheathing a missing blade');
  const signatures={roundWin:new Set(),taunt:new Set()};
  for(const {id,quotes} of ROSTER){
    const ids=new Set(), nativeFolders=new Set();
    for(const [kind,count] of [['intro',json(`assets/voice/en/${id}/voice.json`).intro],['win',quotes.length],['roundWin',1],['taunt',1]]){
      for(let i=0;i<count;i++){
        const take=emoteTake(id,kind,i);assert.ok(take,`${id}/${kind}/${i}`);
        const entry=bank.find(e=>e.id===take.id);assert.ok(entry && legacyMotionAvailable(entry,id));
        assert.ok(!ids.has(take.id),`${id}: repeated ${entry.name}`);ids.add(take.id);
        if(kind in signatures){assert.ok(!signatures[kind].has(take.id),`${kind}: repeated signature ${entry.name}`);signatures[kind].add(take.id);}
        if(take.folder){assert.ok(!nativeFolders.has(take.folder));nativeFolders.add(take.folder);
          if(native)assert.ok(native.some(e=>e.folder===take.folder && motionAvailable(e,id)),`${id}: ineligible ${take.folder}`);}
      }
      if(kind==='intro' || kind==='win')assert.equal(emoteTake(id,kind,count),undefined,`${id}: nonexistent line`);
    }
    assert.ok(nativeFolders.size,`${id}: no native emotes selected`);
  }
});

test('Match.step/render: speaker handoff, raw combat chord, round signature and displayed quote',async t=>{
  t.mock.method(Math,'random',()=>.85); // second intro, third displayed quote
  assert.ok(freemem()>8.5*2**30,'RAM reserve');
  const {Match}=await import('../../js/game.js'),def=ROSTER.find(d=>d.id==='rensei');
  const assets=await loadFighters([def]),input={cur:{1:{},2:{}},prev:{1:{},2:{}},
    pressed(p,k){return !!this.cur[p][k] && !this.prev[p][k];},rumble(){}};
  const quiet=new Proxy({},{get:()=>()=>0});
  const m=new Match({p1:def,p2:def,timer:0},{input,scene:new T.Scene(),camera:new T.PerspectiveCamera(32,16/9,.1,100),
    visuals:{views:[assets.views[0],assets.views[0]],dispose:assets.dispose},audio:quiet,hud:quiet,fx:quiet});
  const [f,opponent]=m.f,[s]=m.sprites;
  const marks=()=>['LeftHand','RightHand','Head'].map(n=>s.model.getObjectByName(n).getWorldPosition(v()));
  const tick=(raw={})=>{input.prev=input.cur;input.cur={1:raw,2:{}};m.step();};
  const advance=(condition,limit=400)=>{for(let i=0;!condition()&&i<limit;i++)tick();assert.ok(condition());};
  const gestureDistance=()=>{const cue=f.emoteCue,actual=marks();f.emoteCue=null;m.render();const base=marks();
    f.emoteCue=cue;m.render();assert.ok(dist(actual,marks())<1e-4,'same sim tick');return dist(actual,base);};
  try{
    await new Promise(setImmediate);advance(()=>m.pf===8);assert.ok(gestureDistance()>.035,'speaking intro');
    advance(()=>m.pf===m.replyFrame-1);assert.ok(gestureDistance()<.025,'ease out before second speaker takes over');
    tick();assert.equal(opponent.emoteCue.kind,'intro');assert.ok(!f.emoteCue);
    advance(()=>m.phase==='fight');tick({A:true,B:true});assert.equal(f.state,'taunt');
    const start=marks();advance(()=>f.sf===30);assert.ok(dist(start,marks())>.05,'chord played on the mounted rig');
    m.hitstop=3;const held=marks();tick();tick();tick();assert.ok(dist(held,marks())<1e-4,'hitstop must hold the gesture');
    advance(()=>f.state==='idle');assert.equal(f.rage,15);
    for(const kind of ['roundWin','win']){
      opponent.hp=1;m.timeUp();advance(()=>f.emoteCue?.kind===kind);
      if(kind==='win'){assert.equal(f.emoteCue.index,2);assert.equal(m.quote,def.quotes[2]);}
      advance(()=>f.sf-f.emoteCue.startFrame===35);assert.ok(gestureDistance()>.035,kind+' not applied on the winning rig');
      if(kind==='roundWin')advance(()=>m.round===2 && m.phase==='fight');
    }
  }finally{m.dispose();}
});


