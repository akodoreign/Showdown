// Socketless CPU smoke: real checkout GLTFLoader, Match and two separately animated actors.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {createHash} from 'node:crypto';
import {freemem} from 'node:os';
const root=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',root).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const T=await import(three), BaseRequest=globalThis.Request, blobFetch=globalThis.fetch;
const requests=[], sha=b=>createHash('sha256').update(b).digest('hex');
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',root).href},
  Request:class extends BaseRequest{constructor(u,i){super(typeof u==='string'?new URL(u,root):u,i);}},
  ProgressEvent:class{},createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  async fetch(req){const u=new URL(req?.url??req,root);if(u.protocol==='blob:')return blobFetch(req);
    assert(freemem()>8.3*2**30,'RAM floor');assert(u.href.startsWith(root.href));
    try {const b=readFileSync(u);requests.push([u.href.slice(root.href.length),sha(b)]);return new Response(b);}
    catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
});
const {loadFighters,loadWardrobe,loadOutfitCatalog,outfitsFor,selectOutfit}=await import('../../js/live-fighter.js');
const {BY_ID}=await import('../../js/roster.js'),{Match}=await import('../../js/game.js');
const ids=['01-pine-black-haori','02-ink-magistrate','03-mountain-ledger','04-lantern-archive'];
const wardrobeRequests=()=>requests.filter(([p])=>p.includes('/wardrobe/'));
test('stock is untouched; all four Gendo outfit IDs are selectable',async()=>{
  await loadWardrobe();const v=await loadFighters([BY_ID.gendo,BY_ID.yasurugi]);v.dispose();
  assert.deepEqual(wardrobeRequests(),[]);await loadOutfitCatalog();assert.deepEqual(outfitsFor('gendo').map(x=>x.costume),ids);
  for(const id of ids){assert.equal(selectOutfit('gendo',id),id);assert.equal(selectOutfit('yasurugi',id),'default');}
  assert.equal(selectOutfit('gendo','unknown'),'default');assert.deepEqual(outfitsFor('yasurugi').map(x=>x.costume),
    (JSON.parse(readFileSync(new URL('art/True3d/wardrobe/catalog.json',root))).fighters.yasurugi??[]).map(x=>x.id));
});

const counts=[[9,16],[11,39],[13,18],[13,18]];
test('Katsuo wears a faint spectral outline that rises on magic, not on ordinary attacks',async()=>{
  const defs=[{...BY_ID.katsuo,costume:'04-new-bell-procession'},BY_ID.katsuo];
  const views=await loadFighters(defs),quiet=new Proxy({},{get:()=>()=>0});
  const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},timer:0,rounds:1},
    {scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals:views,input:{cur:{1:{},2:{}},prev:{},pressed(){return false;},rumble(){}},fx:quiet,hud:quiet,audio:quiet});
  try{
    for(const [i,a] of m.sprites.entries()){
      const line=a.model.getObjectByName('Aura_InkShoulder_L');assert(line,'missing spectral contour');const mat=line.material;
      assert(mat.transparent&&!mat.depthWrite&&mat.opacity>0&&mat.opacity<.35);const base=mat.opacity;
      const f=m.f[i];for(const sp of f.def.specials){f.startSpecial(sp,0,false);f.mf=f.move.startup;a.update();assert(mat.opacity>base*2&&mat.opacity<1);const same=mat.opacity;a.update();assert.equal(mat.opacity,same);assert(!f.move.armor);}
      f.toNeutral();a.update();assert.equal(mat.opacity,base);
    }
  }finally{m.dispose();}
});
test('Indigo Lamellar replaces the stock shoulder accessory on its actor only',async()=>{
  await loadOutfitCatalog();
  const defs=[{...BY_ID.natsuko,costume:'01-indigo-lamellar'},BY_ID.natsuko];
  const views=await loadFighters(defs),quiet=new Proxy({},{get:()=>()=>0});
  const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},timer:0,rounds:1},
    {scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals:views,input:{cur:{1:{},2:{}},prev:{},pressed(){return false;},rumble(){}},fx:quiet,hud:quiet,audio:quiet});
  try {
    const attached=v=>v.model.getObjectByName('RightArm').children.filter(c=>!c.isBone);
    const stock=attached(m.sprites[1]);assert(stock.length>0,'stock right shoulder missing');
    assert(!attached(m.sprites[0]).some(c=>stock.some(s=>s.name===c.name)),'stock shoulder doubled under outfit');
    const holder=m.sprites[0].model.getObjectByName('Wardrobe');
    for(const slot of ['shoulder_guard_left','shoulder_guard_right','torso'])assert(holder.children.some(c=>c.visible&&c.userData.wardrobeSlot===slot));
  }finally{m.dispose();}
});
const native='3ae027c8b0c08cdf625f41f989c0d4918e6366da11bd89228c5e4934827e5204';
const noop=new Proxy({},{get:()=>()=>0});
for(const [left,right] of [[0,1],[1,0],[2,3],[3,2],[0,0]]){
  test(`mirror: ${ids[left]} / ${ids[right]}`,async()=>{
    await loadOutfitCatalog(); requests.length=0;
    // This stock wardrobe baseline explicitly excludes actor-owned cosmetic layers.
    const defs=[left,right].map(i=>({...BY_ID.gendo,costume:selectOutfit('gendo',ids[i]),decals:'off'}));
    const views=await loadFighters(defs), input={cur:{1:{},2:{}},prev:{},pressed(){return false;},rumble(){}};
    const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},timer:0,rounds:1},
      {scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals:views,input,fx:noop,hud:noop,audio:noop});
    try {
      const outfits=[left,right];const rigs=[],samples=[];
      for(const [side,actor] of m.sprites.entries()){
        const i=outfits[side],model=actor.model,h=model.getObjectByName('Wardrobe'),body=model.getObjectByName('Body_Base');
        assert(h,`missing wardrobe on P${side+1}`);assert.equal(h.parent,body.parent);
        const bones=[],bodies=[];model.traverse(o=>{if(o.isBone)bones.push(o);if(o.name==='Body_Base')bodies.push(o);});
        assert.equal(bones.length,62);assert.deepEqual(bodies,[body]);rigs.push(body.skeleton);
        assert(model.getObjectByName('Held_Bo')&&model.getObjectByName('Held_Jitte'));
        assert.equal(h.children.length,counts[i][1]);assert.equal(new Set(h.children.map(x=>x.userData.wardrobeSlot)).size,counts[i][0]);
        assert.equal(h.userData.outfit,ids[i]);const source=views.views[side].wardrobe.source,scale=views.views[side].bindScale;
        for(const child of h.children){
          const src=source.getObjectByName(child.userData.sourceMesh);assert.equal(child.skeleton,body.skeleton);
          assert.equal(src.material,child.material);assert.notEqual(src.geometry,child.geometry);
          const a=src.geometry.attributes,p=a.position,idx=Math.floor(p.count/2);
          const base=new T.Vector3().fromBufferAttribute(p,idx).multiplyScalar(scale);
          assert(base.distanceTo(new T.Vector3().fromBufferAttribute(child.geometry.attributes.position,idx))<1e-6);
          samples.push(()=>{const expected=new T.Vector3();
            for(let j=0;j<4;j++){const b=src.skeleton.bones[a.skinIndex.getComponent(idx,j)],n=body.skeleton.bones.findIndex(x=>x.name===b.name);
              expected.addScaledVector(base.clone().applyMatrix4(body.bindMatrix).applyMatrix4(body.skeleton.boneInverses[n]).applyMatrix4(body.skeleton.bones[n].matrixWorld),a.skinWeight.getComponent(idx,j));}
            expected.applyMatrix4(body.bindMatrixInverse).applyMatrix4(body.matrixWorld);
            const observed=child.getVertexPosition(idx,new T.Vector3()).applyMatrix4(child.matrixWorld);
            assert(observed.distanceTo(expected)<2e-5,child.name+' posed world-space mismatch');return observed;});
        }
      }
      assert.notEqual(rigs[0],rigs[1]);assert.notEqual(rigs[0].bones[0],rigs[1].bones[0]);
      const before=[];for(const actor of m.sprites)actor.root.updateMatrixWorld(true);
      for(const sample of samples)before.push(sample());
      for(let tick=0;tick<155;tick++){input.cur={1:{down:tick>=145},2:{}};m.step();}
      for(const actor of m.sprites)actor.root.updateMatrixWorld(true);
      assert.equal(m.f[0].state,'crouch');assert.equal(m.f[1].state,'idle');
      assert(samples.map((fn,i)=>fn().distanceTo(before[i])).some(d=>d>.03));
      const catalog=JSON.parse(readFileSync(new URL('art/True3d/wardrobe/catalog.json',root)));
      assert.equal(catalog.version,1);assert(Object.hasOwn(catalog.fighters,'gendo'));
      assert.deepEqual(catalog.fighters.gendo.map(x=>x.id),ids);
      const glbs=wardrobeRequests().filter(([p])=>p.endsWith('.glb'));assert.equal(glbs.length,new Set(outfits).size);
      for(const i of outfits){const row=catalog.fighters.gendo[i];assert(glbs.some(([p,h])=>p===row.file&&h===row.sha256));}
      assert(requests.some(([p,h])=>p==='art/True3d/gendo/gendo_base.glb'&&h===native));
    }finally{m.dispose();}
  });
}

