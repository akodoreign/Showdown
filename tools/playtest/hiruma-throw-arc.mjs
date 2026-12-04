// Socketless replay of the installed Match, skinned fighter and authored prop.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {createHash} from 'node:crypto';
import {test} from 'node:test';

const root=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',root).href;
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);}});
const T=await import(three), originalFetch=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:root.href},ProgressEvent:class {},
  Request:class extends Request{constructor(u,o){super(typeof u==='string'?new URL(u,root):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>new Proxy({},{get:(_,k)=>/Gradient$/.test(k)?()=>({addColorStop(){}}):()=>{}})})},
  async fetch(request){const u=new URL(request.url??request,root);if(u.protocol==='blob:')return originalFetch(request);
    assert.ok(u.href.startsWith(root.href));try{return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js');
const {loadFighters}=await import('../../js/live-fighter.js'),{FX}=await import('../../js/fx.js');
const visuals=await loadFighters([BY_ID.natsuko,BY_ID.gendo]), noop=new Proxy({},{get:()=>()=>0});
for(const face of [1,-1])for(const gap of [1.02,2.84])test(`Hiruma Day 57 whole-body throw, facing ${face}, gap ${gap} m`,async()=>{
  const scene=new T.Scene(), input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return this.cur[p][k]&&!this.prev[p][k];},rumble(){}};
  const fx=new Proxy({scene,unitPlane:new T.PlaneGeometry(1,1),projectileMesh:FX.prototype.projectileMesh,dressProjectile:FX.prototype.dressProjectile},{get:(o,k)=>o[k]??noop[k]});
  const m=new Match({p1:BY_ID.natsuko,p2:BY_ID.gendo,arena:'kakita_garden',training:true,cpu:{}},{scene,visuals,input,fx,camera:new T.PerspectiveCamera(),audio:noop,hud:noop});
  const [a,b]=m.f, model=m.sprites[0].model, get=n=>model.getObjectByName(n), at=n=>get(n).getWorldPosition(new T.Vector3());
  const held=get('Held_Yari'),wrap=held.getObjectByName('primary_wrap');wrap.geometry.computeBoundingBox();
  const skin=get('Body_Base'),g=skin.geometry,ix=g.index.array,core=[];
  for(let i=0;i<ix.length;i+=3){
    const name=skin.skeleton.bones[g.attributes.skinIndex.getX(ix[i])].name;
    if(/Head|Neck|Spine|Hips/.test(name))core.push([ix[i],ix[i+1],ix[i+2],name]);
  }
  function clearShaft(mf){
    const bounds=new T.Box3().setFromObject(held,true);
    assert.ok(bounds.min.y>=-.01,`mf${mf}: visible spear below floor (${bounds.min.y})`);
    const tip=get('steel_leaf');tip.geometry.computeBoundingBox();
    const start=held.localToWorld(new T.Vector3(0,-.86,0)),stop=tip.localToWorld(new T.Vector3(0,tip.geometry.boundingBox.max.y,0));
    const r=new T.Ray(start,stop.clone().sub(start).normalize()),hit=new T.Vector3(), verts=new Map();
    const vertex=i=>{if(!verts.has(i))verts.set(i,skin.getVertexPosition(i,new T.Vector3()).applyMatrix4(skin.matrixWorld));return verts.get(i);};
    for(const [i,j,k,name] of core)assert.ok(!r.intersectTriangle(vertex(i),vertex(j),vertex(k),false,hit)||hit.distanceToSquared(start)>stop.distanceToSquared(start),
      `mf${mf}: shaft centerline enters ${name} skin`);
  }
  const fw=face===1?'right':'left',tick=(raw={})=>{input.prev=input.cur;input.cur={1:raw,2:{}};m.step();};
  try{
    await new Promise(setImmediate);m.startRound();a.x=-face*gap/2;b.x=face*gap/2;a.facing=face;b.facing=-face;
    for(let i=0;i<130;i++)tick();tick({down:true});tick({down:true,[fw]:true});tick({[fw]:true,A:true});
    // Day 57 is a silhouette sequence, not just a reversal of the holding wrist.
    // Model-independent lane measurements, sampled from the installed skeleton.
    function silhouette(){
      const diff=(a,b)=>at(a).sub(at(b)), free=diff('LeftHand','LeftArm'),
        head=diff('Head','Hips'), high=diff('RightHand','Head'), feet=diff('RightFoot','LeftFoot');
      return {reach:free.x*face,rise:free.y,lean:head.x*face,height:high.y,split:feet.x*face,
        backHeight:at('LeftFoot').y,frontToe:at('RightToeBase').y,down:diff('RightHand','RightArm').y};
    }
    const beforeHP=b.hp, poses=[];
    const rows=[], rotations=[], chain=[];
    get('RightForeArm').traverse(b=>{if(b.isBone)chain.push(b);});
    for(let mf=0;mf<14;mf++,tick()){
      assert.equal(a.move?.name,'spearthrow');assert.equal(a.mf,mf);assert.equal(a.facing,face);assert.ok(held.visible);
      model.parent.updateMatrixWorld(true);
      rotations.push(chain.flatMap(b=>b.quaternion.toArray().map(x=>Math.round(x*1e7))));
      const shoulder=at('RightArm'),wrist=at('RightHand'),elbow=at('RightForeArm');
      const grip=wrap.worldToLocal(get('RightHand').localToWorld(new T.Vector3(-.024,-.11681,.03238)));
      const bounds=wrap.geometry.boundingBox;
      assert.ok(grip.y>=bounds.min.y && grip.y<=bounds.max.y && Math.hypot(grip.x,grip.z)<.001,`mf${mf} outside finite primary wrap: ${grip.toArray()}`);
      clearShaft(mf);const direction=held.localToWorld(new T.Vector3(0,1,0)).sub(held.getWorldPosition(new T.Vector3())).normalize();
      if(mf)assert.ok(direction.angleTo(poses[mf-1].direction)<1.1,`mf${mf}: shaft flips during draw`);
      poses.push({...silhouette(),direction});
      rows.push({wrist:face*(wrist.x-shoulder.x),elbow:face*(elbow.x-shoulder.x)});
    }
    assert.equal(a.mf,14);
    if(gap>2)assert.ok(!held.visible && m.projectiles.some(p=>p.owner===a&&p.returnWeapon));
    else assert.ok(held.visible && !m.projectiles.length && beforeHP-b.hp===95,'same-tick impact must recapture without losing the pose');
    // Before the cue, the wrist only advanced: +129, +184, +381 mm at
    // mf0/6/13 relative to the right shoulder on both facings.
    const mark=rows.reduce((best,p,i)=>p.wrist<rows[best].wrist?i:best,0);
    // Recorded before the shoulder cue. Includes the original lower-arm twist,
    // wrist and every digit, for every rendered startup frame in either facing.
    assert.equal(createHash('sha256').update(JSON.stringify(rotations)).digest('hex'),
      '434836b0b0c0280d63fb3016b55563f717f911e614e8b1b0e939e8f2551035b8');
    console.log(`facing ${face}; shoulder-relative wrist/elbow (mm) by mf: `+rows.map(p=>[p.wrist,p.elbow].map(x=>Math.round(x*1000)).join('/')).join(' '));
    assert.ok(mark>=3 && mark<=10 && rows[mark].wrist<-.04 && rows[0].wrist-rows[mark].wrist>.12,'missing early rearward holding-arm silhouette');
    assert.ok(rows[13].wrist-rows[mark].wrist>.24 && rows[13].wrist>.12,'missing forward drive before stock release');
    for(const series of [rows.slice(0,mark+1).reverse(),rows.slice(mark)])
      assert.ok(series.filter((p,i)=>i>0 && p.wrist-series[i-1].wrist>.012).length>=2,'motion must span frames on both sides of the reversal');
    const p=poses[6];
    assert.ok(p.reach>.35 && p.rise>.07 && p.lean<-.045,`anticipation: open free arm and lean back: ${JSON.stringify(p)}`);
    assert.ok(p.split>.36 && Math.abs(p.frontToe)<.07,'anticipation does not open into a supported stance');
    assert.ok(poses.slice(9,14).filter(p=>p.height>-.06).length>=2,'holding wrist never rises to the head');
    // Hitstop repeats move frames; compare authored poses by move time, not wall time.
    const post={};for(let i=0;i<80 && a.move?.name==='spearthrow';i++,tick()){post[a.mf]=silhouette();if(held.visible)clearShaft(a.mf);}
    for(const mf of [17,18,19]){const h=post[mf];assert.ok(h.lean>.25 && h.split>.44 && h.backHeight>.10 && h.down<-.18,
      `mf${mf}: missing low follow-through over the front foot with trailing leg: ${JSON.stringify(h)}`);}
    assert.ok(post[32].lean<post[18].lean-.15 && post[32].backHeight<post[18].backHeight-.045,'no recovery from the follow-through');
  }finally{m.dispose();}
});