import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const req=Request, fetch0=fetch;
let deny = false;
Object.assign(globalThis,{self:globalThis,location:repo,ProgressEvent:class{},Request:class extends req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return fetch0(req);assert(u.href.startsWith(repo.href));try{if(deny && u.pathname.endsWith('/decal-v2/filaments.png'))return new Response(null,{status:404});return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const T=await import(three), live=await import('../../js/live-fighter.js'), {Match}=await import('../../js/game.js'), {BY_ID}=await import('../../js/roster.js');
const quiet=new Proxy({},{get:()=>()=>0}),input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(){return false},rumble(){}};
const testMatch=async (fighter, left, right, check)=>{
  const def=BY_ID[fighter], defs=[{...def,decals:left},{...def,decals:right}];
  const visuals=await live.loadFighters(defs);
  const m=new Match({p1:defs[0],p2:defs[1],training:true,rounds:1,timer:0,cpu:{}},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:quiet,audio:quiet,hud:quiet});
  try{await check(m,visuals);} finally{m.dispose();visuals.dispose();}
};
const hair = sprite => sprite.model.getObjectByName('PortraitHair');
const marked = sprite => { const a=[];hair(sprite).traverse(o=>{if(o.isMesh && o.userData.surfaceDecalV2)a.push(o);});return a; };
const id='hair-v2-filaments-pony';
test('selects an individual surface fit on only the addressed fighter instance', async()=>{
  await testMatch('natsuko',id,'off',(m,vs)=>{
    const [p1,p2]=m.sprites, items=marked(p1);
    assert(items.length>0,'Natsuko filaments must bind to a fitted hair mesh');
    assert.deepEqual(marked(p2),[]);
    let anyFrame=false;
    for(let frame=0;frame<24;frame++){
      m.step();m.render();anyFrame||=m.sprites[0].f.facing!==m.sprites[1].f.facing;
      for(const mesh of items){
        assert.equal(mesh.userData.surfaceDecalV2.id,id);
        assert.equal(hair(p1).parent.name,'Head');
        const base=hair(p2).getObjectByName(mesh.name);
        assert.notEqual(mesh.material,base.material);
        assert.equal(mesh.material.map.image,base.material.map.image);
        assert.equal(mesh.material.alphaTest,base.material.alphaTest);
        assert.equal(mesh.material.roughness,base.material.roughness);
        assert.deepEqual(mesh.geometry.attributes.uv.array,base.geometry.attributes.uv.array);
        const sh={vertexShader:T.ShaderLib.standard.vertexShader,fragmentShader:T.ShaderLib.standard.fragmentShader,uniforms:{}};
        mesh.material.onBeforeCompile(sh);
        assert.match(sh.vertexShader,/attribute vec3 sdBindPosition/);
        assert.match(sh.fragmentShader,/reflectedLight\.directSpecular/);
        assert(sh.uniforms.sdAtlas.value.isTexture);
      }
    }
    assert(anyFrame,'opposite facings');
  });
});
test('unknown option and unavailable original art both gracefully keep stock',async()=>{
  deny=true;
  try{await testMatch('natsuko',id,'hair-v2-unknown',m=>{assert.deepEqual(marked(m.sprites[0]),[]);assert.deepEqual(marked(m.sprites[1]),[]);});}
  finally{deny=false;}
});
test('different visual variants follow both actors through stock neutral, walk, and attack',async()=>{
  const other='hair-v2-bundles-pony';
  await testMatch('natsuko',other,id,m=>{
    m.input={cur:{1:{},2:{}},pressed(p,key){return this.cur[p][key];},rumble(){}};
    for(let tick=0;tick<100;tick++)m.step();
    assert.equal(m.phase,'fight');
    const [a,b]=m.sprites, aMesh=marked(a)[0], bMesh=marked(b)[0];
    assert.equal(aMesh.userData.surfaceDecalV2.id,other);
    assert.equal(bMesh.userData.surfaceDecalV2.id,id);
    assert.notEqual(aMesh.material,bMesh.material);
    const scenes=[a,b];
    const expected=scenes.map(v=>{
      const h=hair(v);return h.parent.worldToLocal(h.localToWorld(new T.Vector3(.04,1.2,.02)));
    });
    const states=new Set();
    for(let tick=0;tick<75;tick++){
      if(tick<9){m.input.cur[1]={left:true};m.input.cur[2]={right:true};}
      else if(tick===13){m.input.cur[1]={C:true};m.input.cur[2]={C:true};}
      else{m.input.cur[1]={};m.input.cur[2]={};}
      m.step();
      for(const [idx,v] of scenes.entries()){
        states.add(`${idx+1}:${v.f.state}`);
        const h=hair(v), pt=h.parent.worldToLocal(h.localToWorld(new T.Vector3(.04,1.2,.02)));
        assert(pt.distanceTo(expected[idx])<1e-6,'bind projection moved relative to mounted hair');
        const selected=marked(v)[0];
        assert.equal(selected.userData.surfaceDecalV2.id,idx===0?other:id);
      }
    }
    for(const slot of [1,2])for(const state of ['idle','walk','attack'])assert(states.has(`${slot}:${state}`),[...states].join(','));
  });
});
