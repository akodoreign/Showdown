import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const actualFetch=fetch, ActualRequest=Request;
Object.assign(globalThis,{self:globalThis,location:repo,ProgressEvent:class{},Request:class extends ActualRequest{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return actualFetch(req);assert(u.href.startsWith(repo.href));try{return new Response(readFileSync(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const T=await import(three), {BY_ID}=await import('../../js/roster.js'),{Match}=await import('../../js/game.js'),{loadFighters,loadOutfitCatalog}=await import('../../js/live-fighter.js');
await loadOutfitCatalog();
const quiet=new Proxy({},{get:()=>()=>0});
const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(){return false},rumble(){}};
const testMatch=async(fighter,costume,fn)=>{
  const defs=[1,2].map(()=>({...BY_ID[fighter],costume,decals:'off'}));
  const visuals=await loadFighters(defs), scene=new T.Scene();scene.userData.fighterNoon=true;
  const m=new Match({p1:defs[0],p2:defs[1],training:true,rounds:1,timer:0,cpu:{}},{scene,camera:new T.PerspectiveCamera(),visuals,input,fx:quiet,audio:quiet,hud:quiet});
  try{await fn(m,visuals,defs);}finally{m.dispose();visuals.dispose();}
};
let use;
try{use=await import('../../js/decal-v2-outfits.js');}catch(e){if(e.code!=='ERR_MODULE_NOT_FOUND')throw e;}
test('TX01 attaches only to the pinned garment of the selected real outfitted actor',async()=>{
  assert(use,'missing outfit decal runtime');
  await testMatch('rensei','01-snow-diamond-kimono',async(m,visuals,defs)=>{
    const state=use.createOutfitDecalCache(), view=visuals.views[0];
    const fit=await use.loadOutfitDecal(state,{...defs[0],outfitDecal:'TX01'},view.wardrobe);
    try{
      assert.equal(fit?.id,'TX01');
      let [a,b]=m.sprites.map(s=>s.model.getObjectByName('Wardrobe'));
      assert(a&&b);
      const stock=a.children.map(o=>[o,o.material,o.geometry.attributes.uv]);
      const mount=use.mountOutfitDecal(a,fit,view.bindScale);
      assert(mount?.meshes.length>0,'outfit decal must bind a real garment primitive');
      for(const o of mount.meshes){
        const [,material,uv]=stock.find(([one])=>one===o);
        assert.equal(o.userData.wardrobeSlot,'sleeve_left');
        assert.notEqual(o.material,material);
        assert.equal(o.material.map,material.map);
        assert.equal(o.material.alphaTest,material.alphaTest);
        assert.equal(o.geometry.attributes.uv,uv);
        assert.equal(b.getObjectByName(o.name).userData.outfitDecalV2,undefined);
        const s={vertexShader:T.ShaderLib.standard.vertexShader,fragmentShader:T.ShaderLib.standard.fragmentShader,uniforms:{}};
        o.material.onBeforeCompile(s);
        assert.match(s.vertexShader,/sdOutfitBind/);
        assert.match(s.fragmentShader,/diffuseColor\.rgb = mix\(/);
        assert.match(s.fragmentShader,/!gl_FrontFacing/, 'Do not paint the reverse of a double-sided garment');
        mount.setVisible(false);assert.equal(s.uniforms.sdOutfitStrength.value,0);
        mount.setVisible(true);assert(s.uniforms.sdOutfitStrength.value>0);
      }
      assert.equal(await use.loadOutfitDecal(state,{...defs[0],outfitDecal:'off'},view.wardrobe),null);
      assert.equal(await use.loadOutfitDecal(state,{...defs[0],outfitDecal:'TX02'},view.wardrobe),null);
      assert.equal(await use.loadOutfitDecal(state,{...defs[0],outfitDecal:'TX01'},null),null);
      mount.dispose();for(const [o,mat] of stock)assert.equal(o.material,mat);
    } finally{state.dispose();}
  });
});
