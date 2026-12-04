// Raw Heavy + direction -> installed Match.step/render; no browser, GPU or gameplay overrides.
import assert from 'node:assert/strict';
import {after,test} from 'node:test';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {freemem} from 'node:os';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const pins={},pin=(url,bytes)=>{if(process.env.GRASP_RECEIPT && url.startsWith(repo.href))pins[decodeURIComponent(url.slice(repo.href.length))]=createHash('sha256').update(bytes).digest('hex');};
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c),
  load(url,ctx,next){const m=next(url,ctx);if(m.source!=null)pin(url,m.source);return m;}});
after(()=>{if(process.env.GRASP_RECEIPT){
  const file=path.resolve(process.env.GRASP_RECEIPT),rel=path.relative(fileURLToPath(repo),file);
  assert.ok(rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'evidence must be outside checkout');
  mkdirSync(path.dirname(file),{recursive:true});writeFileSync(file,JSON.stringify(pins,null,2));
}});
const T=await import(three),Base=globalThis.Request,fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends Base{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},ProgressEvent:class{},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.GRASP_PUBLIC && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{const src=readFileSync(url);pin(url.href,src);return new Response(src);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const noop=new Proxy({},{get:()=>()=>0}), V=()=>new T.Vector3();
function pos(s,name){return s.model.getObjectByName(name).getWorldPosition(V());}
function palm(s,side){return pos(s,side+'Hand').lerp(pos(s,side+'HandMiddle1'),.72);}
const {capture,writeSheet}=await import('./grasp-native-sheet.mjs');
const {ROSTER}=await import('../../js/roster.js');
const all=process.env.GRASP_ACTORS?.split(',')??ROSTER.map(a=>a.id);
for(const id of all)test(`${id}: catch, struggle, forward/back release in both facings`,async t=>{
  assert.ok(freemem()/2**30>8.5,'RAM reserve');
  const defs=[BY_ID[id],ROSTER[(ROSTER.findIndex(f=>f.id===id)+1)%ROSTER.length]],visuals=await loadFighters(defs);
  const rows=[];
  try{for(const face of [1,-1])for(const direction of [1,-1,0]){
    const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return !!this.cur[p][k]&&!this.prev[p][k];},rumble(){}};
    const m=new Match({p1:defs[0],p2:defs[1],training:true,arena:'kakita_garden'},{scene:new T.Scene(),camera:new T.PerspectiveCamera(32,16/9,.1,100),visuals:{views:visuals.views,dispose(){}},input,fx:noop,audio:noop,hud:noop});
    try{
      await new Promise(setImmediate); const [a,b]=m.f,[s,d]=m.sprites;
      for(const spr of m.sprites)assert.ok(spr.model.getObjectByName('Body_Base').isSkinnedMesh);
      const frames=[],snap=label=>{if(process.env.GRASP_SHEETS)frames.push([label,capture(T,m)]);};
      function tick(raw={}){input.prev=input.cur;input.cur={1:raw,2:{}};m.step();for(const spr of m.sprites){spr.root.updateMatrixWorld(true);for(const bone of spr.model.getObjectByName('Body_Base').skeleton.bones)assert.ok(bone.matrixWorld.elements.every(Number.isFinite));}}
      a.x=-.35*face;b.x=.35*face;a.facing=face;b.facing=-face;
      if(process.env.GRASP_DISARM)a.disarmed=b.disarmed=true;
      for(let n=0;n<140;n++)tick();assert.equal(a.state,'idle');
      const neutral=[palm(s,'Left'),palm(d,'Left')];
      snap('Neutral');
      const raw=dir=>({[dir>0?'right':'left']:true,C:true});
      tick(raw(face));assert.equal(a.move?.name,'throw');
      for(let i=0;i<20 && a.state==='attack' && a.mf<a.move.startup;i++)tick();
      const catchPalm=palm(s,'Left');snap('Catch / mf '+a.mf);for(let i=0;i<6 && a.state!=='graspHold';i++)tick();
      assert.equal(a.state,'graspHold');assert.equal(b.state,'grasped');
      const gaps=[],holds=[];
      for(let i=0;i<35 && a.sf<22;i++){
        tick();assert.equal(a.state,'graspHold');assert.equal(b.state,'grasped');
        if(a.sf>=5){gaps.push(palm(s,'Left').distanceTo(palm(d,'Left')));holds.push(palm(d,'Left'));}
      }
      assert.equal(a.sf,22);const frozen=m.sprites.map(spr=>palm(spr,'Left'));
      m.render();m.sprites.forEach((spr,i)=>assert.ok(palm(spr,'Left').distanceTo(frozen[i])<1e-4,'re-render must not advance hold/struggle'));
      snap('Held / sf '+a.sf);
      if(process.env.GRASP_DISARM || !visuals.views[0].equippedWeapon){
        if(process.env.GRASP_DISARM)assert.ok(a.disarmed && b.disarmed);
        const middle=palm(s,'Left').distanceTo(palm(s,'Right'));
        assert.ok(middle>.07 && middle<.36,`empty support hand should brace beside the bind: ${middle}`);
      }
      if(id==='natsuko' && !a.disarmed){
        const yari=s.model.getObjectByName('Held_Yari');assert.ok(yari.visible);
        const up=V().setFromMatrixColumn(yari.matrixWorld,1).normalize();
        assert.ok(up.y>.72 && up.x*face<.24,`free hand grapples; spear tip must stay out of the bind: ${up.toArray()}`);
        let floor=Infinity;yari.traverseVisible(mesh=>{if(mesh.isMesh)for(let i=0;i<mesh.geometry.attributes.position.count;i++)floor=Math.min(floor,mesh.getVertexPosition(i,V()).applyMatrix4(mesh.matrixWorld).y);});
        assert.ok(floor>-.005,`held spear through floor: ${floor}`);
      }
      const moved=neutral.map((p,i)=>p.distanceTo(palm([s,d][i],'Left'))),gap=Math.max(...gaps),struggle=Math.max(...holds.map(p=>p.distanceTo(holds[0])));
      assert.ok(gap<.095,`hold gap ${gap}`);assert.ok(moved.every(v=>v>.12),`hold not neutral: ${moved}`);
      assert.ok(struggle>.035,'braced defender must visibly struggle');assert.ok(catchPalm.distanceTo(neutral[0])>.12,'catch is not neutral');
      if(!direction){
        const arms=m.sprites.map(spr=>spr.model.getObjectByName('LeftArm'));let last;
        for(let i=0;i<100 && a.state==='graspHold';i++){last=arms.map(b=>b.quaternion.clone());tick();}
        assert.equal(a.state,'idle');assert.equal(b.state,'idle');
        assert.ok(arms.every((bone,i)=>bone.quaternion.angleTo(last[i])<.40),'timeout must ease out of both poses');
        for(let i=0;i<10;i++)tick();continue;
      }
      tick(raw(face*direction));assert.equal(a.state,'attack');assert.equal(b.state,'knockdown');assert.equal(a.facing,face*direction);
      const launchX=b.x,releaseFrame=a.mf;
      for(let i=0;i<30 && a.mf<releaseFrame+6;i++)tick();
      snap('Toss / mf '+a.mf);
      const drive=(palm(s,'Left').x-a.x)*a.facing;
      assert.ok(drive>.47,`release should follow the actual toss heading: ${drive}`);
      assert.ok((b.x-launchX)*a.facing>.30,'defender must visibly separate');
      for(let i=0;i<6;i++)tick();
      snap('Separation / mf '+a.mf);
      const gapAfter=palm(s,'Left').distanceTo(palm(d,'Left'));assert.ok(gapAfter>gap+.15,`released hands remain together: ${gapAfter}`);
      const recovery=[];for(let i=0;i<55 && a.state==='attack';i++){recovery.push(palm(s,'Left'));tick();}
      assert.equal(a.state,'idle');assert.ok(recovery.length>=8,'missing recovery frames');
      assert.ok(recovery[0].distanceTo(recovery.at(-1))>.06,'hand must withdraw during recovery');
      snap('Recovery exit / '+a.state);rows.push({title:`Starting face ${face}; ${direction>0?'forward':'back'} toss`,frames});
      t.diagnostic(JSON.stringify({face,direction,gap,moved,struggle,catch:catchPalm.distanceTo(neutral[0]),drive,gapAfter}));
    }finally{m.dispose();}
  }if(process.env.GRASP_SHEETS)writeSheet(process.env.GRASP_SHEETS,id,defs[1].id,rows);
  }finally{visuals.dispose();}
});
