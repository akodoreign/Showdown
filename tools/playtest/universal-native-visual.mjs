import assert from 'node:assert/strict';
import {after,test} from 'node:test';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {freemem} from 'node:os';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const witnesses=[];
const pins={},pin=(url,bytes)=>{if(process.env.STRIKE_RECEIPT && url.startsWith(repo.href))pins[decodeURIComponent(url.slice(repo.href.length))]=createHash('sha256').update(bytes).digest('hex');};
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c),
  load(url,ctx,next){const m=next(url,ctx);if(m.source!=null)pin(url,m.source);return m;}});
after(()=>{if(process.env.STRIKE_RECEIPT){
  const file=path.resolve(process.env.STRIKE_RECEIPT),rel=path.relative(fileURLToPath(repo),file);
  assert.ok(rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'evidence must be outside checkout');
  mkdirSync(path.dirname(file),{recursive:true});writeFileSync(file,JSON.stringify(pins,null,2));
  writeFileSync(file.replace(/(\.json)?$/,'.poses.json'),JSON.stringify(witnesses,null,2));
}});
const T=await import(three),Base=globalThis.Request,fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends Base{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},ProgressEvent:class{},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.STRIKE_PUBLIC && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{const src=readFileSync(url);pin(url.href,src);return new Response(src);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const noop=new Proxy({},{get:()=>()=>0}), V=()=>new T.Vector3();
function pos(s,name){return s.model.getObjectByName(name).getWorldPosition(V());}
function palm(s,side){return pos(s,side+'Hand').lerp(pos(s,side+'HandMiddle1'),.72);}
const {capture,writeSheet}=await import('./grasp-native-sheet.mjs');
const {Input,DEFAULT_KEYS}=await import('../../js/input.js');
Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null}});globalThis.addEventListener=()=>{};
const {ROSTER}=await import('../../js/roster.js');
const rnd=x=>+x.toFixed(5);
const full=process.env.STRIKE_ACTORS?.split(',')??ROSTER.map(d=>d.id);
const keepSheets=process.env.STRIKE_SHEETS;
// Finite centerline against the posed torso triangles. This is a crossing
// screen, not a proof of finger contact or whole-body surface clearance.
function coreProbe(s,gear){
  const skin=s.model.getObjectByName('Body_Base'),{position,skinIndex,skinWeight}=skin.geometry.attributes;
  const core=skin.skeleton.bones.map(b=>/^(Hips|Spine[0-2]?|Neck|Head)$/.test(b.name));
  const tagged=Array.from({length:position.count},(_,i)=>[0,1,2,3].reduce((a,k)=>a+(core[skinIndex.getComponent(i,k)]?skinWeight.getComponent(i,k):0),0)>.55);
  const faces=[],idx=skin.geometry.index;for(let i=0;i<(idx?.count??position.count);i+=3){const tri=[0,1,2].map(k=>idx?idx.getX(i+k):i+k);if(tri.every(j=>tagged[j]))faces.push(tri);}
  const shaft=gear.getObjectByName('shaft'),box=shaft.geometry.boundingBox??(shaft.geometry.computeBoundingBox(),shaft.geometry.boundingBox);
  const ends=[box.min.y,box.max.y];return ()=>{
    const [a,b]=ends.map(y=>shaft.localToWorld(V().set(0,y,0))),span=a.distanceTo(b),ray=new T.Ray(a,b.sub(a).normalize()),cache=new Map(),hit=V();
    const pt=j=>{if(!cache.has(j))cache.set(j,skin.getVertexPosition(j,V()).applyMatrix4(skin.matrixWorld));return cache.get(j);};
    return faces.some(([j,k,l])=>ray.intersectTriangle(pt(j),pt(k),pt(l),false,hit)&&hit.distanceTo(a)<span);
  };
}
for(const id of full)test(id+': mounted strikes, empty-hand variants and A break',async()=>{
  assert.ok(freemem()/2**30>8.5,'RAM reserve');
  const def=BY_ID[id],rival=ROSTER[(ROSTER.indexOf(def)+1)%ROSTER.length],pack=await loadFighters([def,rival]);
  const rows=[];
  try{for(const face of [1,-1]){
    const input=new Input();input.pads=()=>[];
    const messages=[],hud=new Proxy({popup:(...a)=>messages.push(a)},{get:(o,k)=>o[k]??noop[k]});
    const m=new Match({p1:def,p2:rival,training:true},{scene:new T.Scene(),camera:new T.PerspectiveCamera(32,16/9,.1,100),visuals:{views:pack.views,dispose(){}},input,fx:noop,audio:noop,hud});
    try{await new Promise(setImmediate);
      const [a,b]=m.f,[s,d]=m.sprites,view=pack.views[0],forward=face===1?'right':'left';
      const tick=(raw={},other={})=>{input.keys.clear();for(const [i,keys] of [raw,other].entries())for(const k in keys)if(keys[k])input.keys.add(DEFAULT_KEYS[i+1][k][0]);input.poll();m.step();for(const s of m.sprites)s.root.updateMatrixWorld(true);};
      assert.ok(s.model.getObjectByName('Body_Base').isSkinnedMesh);
      a.x=0;b.x=3.5*face;for(let i=0;i<140;i++)tick();assert.equal(a.facing,face);
      const gear=view.equippedWeapon && s.model.getObjectByName('Held_'+view.equippedWeapon[0].toUpperCase()+view.equippedWeapon.slice(1));
      if(view.equippedWeapon)assert.ok(gear,view.equippedWeapon);
      const shaftCrosses=id==='natsuko'&&coreProbe(s,gear);
      for(const disarm of (gear?[false,true]:[false]))for(const name of ['trackingStrike','risingMid']){
        a.disarmed=disarm;const armed=!!gear&&!disarm;for(let i=0;i<18;i++)tick();
        if(name==='risingMid')for(let i=0;i<12;i++)tick({down:true});
        const frames=[],snap=label=>{if(keepSheets)frames.push([label,capture(T,{sprites:[s],f:[a,a]})]);};snap('Entry');
        const entryDir=gear&&V().setFromMatrixColumn(gear.matrixWorld,1).normalize();
        tick(name==='risingMid'?{B:true}:{[forward]:true,HK:true});assert.equal(a.move?.name,name);
        const move=a.move,P=[],mark=Math.round(move.startup*.48),first=move.startup+1,last=move.startup+move.active;
        for(let elapsed=0;a.state==='attack' && elapsed<=move.total+2;elapsed++){
          assert.ok(a.grounded && a.y===0);if(gear)assert.equal(gear.visible,armed);
          const dir=gear&&V().setFromMatrixColumn(gear.matrixWorld,1).normalize(),grip=gear&&gear.getWorldPosition(V());
          const loc=n=>pos(s,n);P[a.mf]={dir,grip,foot:loc('RightFoot'),toe:loc('RightToeBase'),support:loc('LeftFoot'),hand:palm(s,'Right'),hips:loc('Hips'),head:loc('Head')};
          if(!a.mf && shaftCrosses && armed)assert.ok(dir.angleTo(entryDir)<.35,`${name}: shaft must enter from actual stance: ${dir.angleTo(entryDir)}`);
          if(shaftCrosses&&armed)assert.ok(!shaftCrosses(),`${name} mf${a.mf}: mounted shaft crosses posed core, axis ${dir.toArray()} grip ${grip.toArray()} hip ${P[a.mf].hips.toArray()}`);
          if(id==='natsuko'&&armed&&a.mf>=first&&a.mf<=last){
            // Fitted wrist-local barrel stations on the native palms (not wrist pivots).
            const station=(side,xyz)=>s.model.getObjectByName(side+'Hand').localToWorld(V().fromArray(xyz));
            const rear=station('Right',[-.024,-.11681,.03238]),guide=station('Left',[.019,-.110023,.037861]);
            for(const [label,point] of [['rear',rear],['guide',guide]]){
              const delta=point.clone().sub(grip),gap=delta.clone().addScaledVector(dir,-dir.dot(delta)).length();
              assert.ok(gap<.035,`${name} mf${a.mf} ${label} floats ${gap} m from shaft`);
            }
            assert.ok(guide.sub(rear).dot(dir)>.15,'guide must remain ahead of drive hand');
          }
          if([mark,first,last].includes(a.mf))snap('mf '+a.mf);tick();
        }
        assert.equal(a.state,'idle');for(let i=0;i<12;i++)tick();snap('Recovered');
        if(keepSheets)rows.push({title:`${name}, facing ${face}, ${armed?view.equippedWeapon:'fists'}`,frames});
        const load=P[mark],hit=P[first],end=P[last];const ck=(ok,msg)=>assert.ok(ok,`${id} ${face} ${name} ${armed?'armed':'empty'}: ${msg}`);
        witnesses.push({id,face,name,equipment:armed?view.equippedWeapon:disarm?'disarmed':'fists',coil:mark,first,last,
          loadHandY:rnd(load.hand.y),hitHandY:rnd(hit.hand.y),hitFootY:rnd(hit.foot.y),toeDepthPass:rnd(end.toe.z-load.toe.z),
          ...(armed&&{headings:[load,hit,end].map(row=>row.dir.toArray().map(rnd)),hitGripAboveHips:rnd(hit.grip.y-hit.hips.y)})});
        if(name==='trackingStrike' && armed){ck(hit.dir.x*face>.5,'weapon must cross opponent lane: '+hit.dir.toArray());
          ck(end.dir.z-load.dir.z<-.72,'broad horizontal turn: '+[load.dir.z,end.dir.z]);
          ck(Math.abs(hit.dir.y)<.42,'near-level contact: '+hit.dir.y);
          if(id==='natsuko')ck(Math.abs(hit.grip.y-hit.hips.y)<.25,'waist-high shaft');
        }else if(name==='trackingStrike'){
          ck(hit.foot.y-hit.support.y>.45,'clear mid kick');ck((hit.foot.x-hit.hips.x)*face>.29,'forward extension');
          ck(Math.abs(end.toe.z-load.toe.z)>.18,'turning leg pass');
        }else {ck(hit.hand.y-load.hand.y>.17,'compact upward hand path '+[load.hand.y,hit.hand.y]);
          ck(hit.support.y<.22 && hit.foot.y<.22,'grounded stance');
          if(!armed)ck((hit.hand.x-hit.head.x)*face>.28,'fist clears guard silhouette '+((hit.hand.x-hit.head.x)*face));
          if(armed)ck(end.dir.y-load.dir.y>.38,'weapon should lift '+[load.dir.y,end.dir.y]);}
      }
      a.disarmed=false;a.x=-.35*face;b.x=.35*face;for(let i=0;i<24;i++)tick();
      const relativeHand=(spr,side)=>palm(spr,side).sub(pos(spr,'Hips'));
      tick({[forward]:true,C:true});for(let i=0;i<18 && !m.grasp;i++)tick();assert.ok(m.grasp);for(let i=0;i<5;i++)tick();
      const frames=[],snap=label=>{if(keepSheets)frames.push([label,capture(T,m)]);};snap('Grasp');
      const actors=[s,d],arms=actors.map(s=>s.model.getObjectByName('LeftArm')),held=arms.map(b=>b.quaternion.clone()),joined=actors.map(s=>palm(s,'Left'));
      const yari=id==='natsuko'&&gear,heading=()=>V().setFromMatrixColumn(yari.matrixWorld,1).normalize(),bound=yari&&heading();
      assert.ok(joined[0].distanceTo(joined[1])<.10);tick({},{A:true});assert.equal(m.grasp,null);assert.deepEqual(messages.at(-1)?.slice(0,2),[2,'Throw Break!']);snap('Break / popup event');
      if(yari)witnesses.push({id,face,name:'break',firstTickShaftDegrees:rnd(T.MathUtils.radToDeg(bound.angleTo(heading())))});
      if(yari)assert.ok(bound.angleTo(heading())<.25,'no one-tick shaft flip on a throw break: '+bound.angleTo(heading()));
      assert.ok(arms.every((b,i)=>b.quaternion.angleTo(held[i])<.40),'no snap on exit');
      // Independent visuals enter idle on the same clock without ever holding
      // the other fighter. Compare against this phase, not an older breath.
      const control=actors.map((spr,i)=>createFighterVisual(spr.f,new T.Scene(),pack.views[i]));
      try{await new Promise(setImmediate);
        for(let i=1;i<=22;i++){tick();for(const c of control){c.update();c.root.updateMatrixWorld(true);}if([3,7,22].includes(i))snap('Exit +'+i);}
        assert.ok(actors.every((spr,i)=>spr.f.state==='idle' && palm(spr,'Left').distanceTo(joined[i])>.12),'both release the hold');
        const idleError=actors.flatMap((spr,i)=>['Left','Right'].map(side=>relativeHand(spr,side).distanceTo(relativeHand(control[i],side))));
        assert.ok(Math.max(...idleError)<.09,'both wrists must return to stock neutral: '+idleError);
        witnesses.push({id,face,name:'released wrists',errors:idleError.map(rnd)});
      }finally{control.forEach(c=>c.dispose());}
      if(keepSheets)rows.push({title:`A break, facing ${face} (HUD event observed; not rasterized)`,frames});
    }finally{m.dispose();}
  }if(keepSheets)writeSheet(keepSheets,id,rival.id,rows);
  }finally{pack.dispose();}
});
