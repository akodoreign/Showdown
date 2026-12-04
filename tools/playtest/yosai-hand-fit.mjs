// Socketless A/B: same installed body, timeline and fitted playback; omit only
// the Yosai presentation layer in the comparison instance (no production flag).
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,next){
  if(s==='three')return {url:three,shortCircuit:true};
  if(c.parentURL?.endsWith('live-fighter.js?control') && s.endsWith('/yosai-hand-fit.js'))
    return {url:'data:text/javascript,export const yosaiHandFit=()=>null',shortCircuit:true};
  return next(s,c);
}});
const Base=globalThis.Request,fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},
  Request:class extends Base{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.KICK_PUBLIC==='1' && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{return new Response(readFileSync(url));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
});
const T=await import(three),live=await import('../../js/live-fighter.js'),baseline=await import('../../js/live-fighter.js?control');
const {Fighter}=await import('../../js/fighter.js'),{BY_ID}=await import('../../js/roster.js');
const sides=['Left','Right'],vec=()=>new T.Vector3();
async function pair(id,check){
  const def=BY_ID[id],pack=await live.loadFighters([def]);const actors=[];
  try{
    for(const api of [live,baseline]){
      const game={phase:'fight',pf:0,fightFrame:150,replyFrame:75,time:0,f:[],projectiles:[],audio:{voice(){}}},f=new Fighter(def,1,game);game.f.push(f);
      f.state='idle';const visual=api.createFighterVisual(f,new T.Scene(),pack.views[0]),model=visual.model;
      const body=model.getObjectByName('Body_Base');assert.ok(body.isSkinnedMesh);
      actors.push({f,game,visual,body,at:n=>model.getObjectByName(n).getWorldPosition(vec())});
    }
    await new Promise(setImmediate);await check(actors);
  }finally{for(const a of actors)a.visual.dispose();pack.dispose();}
}
const render=a=>{a.visual.update();a.visual.root.updateMatrixWorld(true);};
// Find a distal surface vertex bound entirely to the hand subtree.
function fingertip(body,side){
  const {position,skinIndex,skinWeight}=body.geometry.attributes,ids=new Set();
  body.skeleton.bones.forEach((b,i)=>{if(b.name.startsWith(side+'Hand'))ids.add(i);});
  let best=-1,far=-Infinity;
  for(let i=0;i<position.count;i++){
    let w=0;for(let k=0;k<4;k++)if(ids.has(skinIndex.getComponent(i,k)))w+=skinWeight.getComponent(i,k);
    if(w>.99999 && Math.abs(position.getX(i))>far){best=i;far=Math.abs(position.getX(i));}
  }
  assert.ok(best>=0);return best;
}
for(const id of ['yosai','akuro'])test(`${id}: actual skinned hands across states and repeat renders`,()=>pair(id,actors=>{
  const tips=sides.map(s=>fingertip(actors[0].body,s));
  for(const state of ['intro','idle','walk','crouch','attack','hitstun','blockstun','knockdown','getup','taunt','win']){
    for(const a of actors){a.game.phase=state==='win'?'ko':state==='intro'?'intro':'fight';
      if(state==='attack')a.f.startNormal('heavyKick');else Object.assign(a.f,{state,move:null});
      a.game.pf++;a.f.sf=12;a.f.mf=12;}
    for(let repeat=0;repeat<3;repeat++){
      actors.forEach(render);
      for(const [i,s] of sides.entries()){
        const spans=actors.map(a=>a.body.localToWorld(a.body.getVertexPosition(tips[i],vec())).distanceTo(a.at(s+'Hand')));
        const ratio=spans[0]/spans[1];assert.ok(Math.abs(ratio-(id==='yosai'?1.06:1))<1e-5,`${state} ${s} skin radius ratio ${ratio}`);
      }
    }
  }
}));
function hinge(a,s){
  const elbow=a.at(s+'ForeArm');
  return T.MathUtils.radToDeg(a.at(s+'Arm').sub(elbow).angleTo(a.at(s+'Hand').sub(elbow)));
}
function palmDistance(a,s){return a.at(s+'Hand').lerp(a.at(s+'HandMiddle1'),.72).distanceTo(a.at('Spine2'));}
function comparePose([a,b],opened,why){
  for(const bone of a.body.skeleton.bones){
    const ref=b.visual.model.getObjectByName(bone.name);
    assert.ok(bone.position.distanceTo(ref.position)<1e-8,`${why} ${bone.name} translated`);
    if(!opened || !/^(Left|Right)ForeArm$/.test(bone.name))
      assert.ok(1-Math.abs(bone.quaternion.dot(ref.quaternion))<1e-6,`${why} ${bone.name} rotated`);
    if(!/^(Left|Right)Hand$/.test(bone.name))assert.ok(bone.scale.distanceTo(ref.scale)<1e-8);
  }
  if(!opened)return;
  for(const s of sides){
    const before=hinge(b,s),after=hinge(a,s);
    assert.ok(Math.abs(after-Math.min(180,before+15))<.05,`${why} ${s} elbow ${before} -> ${after}`);
    assert.ok(palmDistance(a,s)>palmDistance(b,s),`${why} ${s} palm did not clear chest: ${palmDistance(b,s)} -> ${palmDistance(a,s)}`);
  }
}
for(const face of [1,-1])test(`Yosai ${face}: guard, kick capture, interrupts and exits`,()=>pair('yosai',actors=>{
  const set=(state,move)=>{for(const {f} of actors){f.facing=face;f.toNeutral();if(move)f.startNormal(move);else f.state=state;}};
  function sample(i,opened){
    const why=`${actors[0].f.move?.name??actors[0].f.state} ${i}`;
    for(const a of actors){a.f.mf=a.f.sf=i;a.game.pf++;render(a);}comparePose(actors,opened,why);
    actors.forEach(render);comparePose(actors,opened,why+' repeat');
  }
  for(const name of ['kick','crKick','sweep','heavyKick','light','trackingStrike']){
    set('idle');for(let i=0;i<20;i++)sample(i,true);
    set('attack',name);for(let i=0;i<actors[0].f.move.total;i++)sample(i,name==='heavyKick');
  }
  set('attack','heavyKick');sample(0,true);sample(5,true);
  for(const state of ['hitstun','crouch','walk','blockstun','knockdown','getup','taunt','intro','win']){set(state);sample(0,false);sample(4,false);}
  set('idle');for(const a of actors)a.game.phase=undefined;sample(2,false); // menu showcase
  for(const a of actors){a.game.phase='fight';a.f.hidden=true;}sample(2,false);
  for(const a of actors){a.f.hidden=false;a.f.y=.3;}set('attack','jKick');sample(2,false);
}));

// Distance to deformed chest triangles, not just the center of the spine.
function chestSurface(body){
  const {skinIndex,skinWeight,position}=body.geometry.attributes;
  const core=new Set(body.skeleton.bones.flatMap((b,i)=>/^Spine[12]?$/.test(b.name)?[i]:[]));
  const points=new Map(),tris=[],index=body.geometry.index;
  for(let i=0;i<position.count;i++){
    let w=0;for(let k=0;k<4;k++)if(core.has(skinIndex.getComponent(i,k)))w+=skinWeight.getComponent(i,k);
    if(w>.5)points.set(i,vec());
  }
  for(let i=0;i<index.count;i+=3){
    const vs=[0,1,2].map(k=>points.get(index.getX(i+k)));
    if(vs.every(Boolean))tris.push(new T.Triangle(...vs));
  }
  assert.ok(tris.length>100);
  return (a,s)=>{
    const palm=a.body.worldToLocal(a.at(s+'Hand').lerp(a.at(s+'HandMiddle1'),.72));
    for(const [i,v] of points)a.body.getVertexPosition(i,v);
    const pt=vec(),normal=vec();let d=Infinity,signed=0;
    for(const tri of tris){tri.closestPointToPoint(palm,pt);const dist=pt.distanceTo(palm);if(dist>=d)continue;
      d=dist;signed=d*Math.sign(tri.getNormal(normal).dot(pt.sub(palm).negate()));}
    return signed;
  };
}
test('Yosai: both palms move away from the posed chest surface',async t=>pair('yosai',actors=>{
  const measure=actors.map(a=>chestSurface(a.body)),range={};
  function check(label){
    for(const s of sides){
      const d=actors.map((a,i)=>measure[i](a,s)),gain=d[0]-d[1];
      assert.ok(d[0]>0 && gain>.005,`${label} ${s}: chest distances ${d}`);
      const r=range[label]??=[Infinity,-Infinity];r[0]=Math.min(r[0],gain);r[1]=Math.max(r[1],gain);
    }
  }
  for(let i=0;i<150;i++){
    for(const a of actors){a.game.pf++;a.f.sf=i;render(a);}if(i>=15 && i%10===0)check('stance');
  }
  for(const {f} of actors)f.startNormal('heavyKick');
  for(let i=0;i<actors[0].f.move.total;i++){
    for(const a of actors){a.game.pf++;a.f.mf=a.f.sf=i;render(a);}
    if(actors[0].f.isActive()){
      check('roundhouse');const before=sides.map(s=>actors[0].at(s+'Hand'));
      render(actors[0]);for(const [j,s] of sides.entries())assert.ok(before[j].distanceTo(actors[0].at(s+'Hand'))<1e-7,'hitstop wrist drift');
    }
  }
  assert.ok(range.roundhouse);t.diagnostic('Palm-to-chest gains in metres: '+JSON.stringify(range));
}));


