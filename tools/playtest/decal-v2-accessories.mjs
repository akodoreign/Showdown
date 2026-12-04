import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {test} from 'node:test';
import {registerHooks} from 'node:module';
const root=new URL('../../',import.meta.url);
const moduleUrl=new URL('js/decal-v2-accessories.js',root);
registerHooks({resolve(s,c,n){return s==='three'?{url:new URL('vendor/three.module.js',root).href,shortCircuit:true}:n(s,c);}});
test('accessory variants are exact, look-bound and explicitly disabled by off',async()=>{
  assert(existsSync(moduleUrl),'Accessory selector has not been implemented');
  const {selectAccessoryDecals}=await import(moduleUrl);
  const {looks}=JSON.parse(readFileSync(new URL('art/True3d/decal-v2/accessories/fits.json',root)));
  const look='natsuko/01-indigo-lamellar';
  assert.deepEqual(selectAccessoryDecals(looks,look,'SDV2-M01').map(r=>r.id),['SDV2-M01']);
  assert.deepEqual(selectAccessoryDecals(looks,look,'off'),[]);
  assert.deepEqual(selectAccessoryDecals(looks,'natsuko/02-reedbank-recon','SDV2-M01'),[]);
  assert.deepEqual(selectAccessoryDecals(looks,look,'sdv2-m01'),[]);
  const defaults=selectAccessoryDecals(looks,look);
  assert(defaults.length>0);
  assert.equal(defaults.length,new Set(defaults.map(r=>r.site)).size);
});
test('mount clones only exact accessory primitives and supports local undo',async()=>{
  const T=await import(new URL('vendor/three.module.js',root));
  const {mountAccessoryDecals}=await import(moduleUrl);
  assert.equal(typeof mountAccessoryDecals,'function','surface mount has not been implemented');
  const {looks}=JSON.parse(readFileSync(new URL('art/True3d/decal-v2/accessories/fits.json',root)));
  const row=looks['natsuko/01-indigo-lamellar'].find(r=>r.id==='SDV2-M01');
  const material=new T.MeshStandardMaterial(); material.map=new T.Texture();
  material.onBeforeCompile=function(shader){shader.uniforms.stockHook={value:1};};
  material.onBeforeRender=function(){this.userData.drawHook=true;};
  const holder=new T.Group(), source=new T.Group();
  const exact=new T.Mesh(new T.PlaneGeometry(),material), other=exact.clone();
  const authored=new T.Mesh(exact.geometry.clone(),material);authored.name=row.meshes[0];source.add(authored);
  exact.geometry=exact.geometry.clone();exact.geometry.translate(.2,.3,.4);
  exact.userData={wardrobeSlot:row.slot,sourceMesh:row.meshes[0]};
  other.userData={wardrobeSlot:'wrong',sourceMesh:row.meshes[0]};holder.add(exact,other);
  const atlas=new T.Texture(),fitTexture=new T.Texture();
  const release=mountAccessoryDecals(holder,[{...row,atlas,fitTexture}],1,source);
  assert.notEqual(exact.material,material);
  assert.equal(exact.material.map,material.map);
  assert.equal(other.material,material);
  assert.deepEqual(exact.geometry.getAttribute('sdAccBindPosition')?.array,authored.geometry.attributes.position.array);
  assert.notDeepEqual(exact.geometry.attributes.position.array,authored.geometry.attributes.position.array);
  const sh={vertexShader:T.ShaderLib.standard.vertexShader,fragmentShader:T.ShaderLib.standard.fragmentShader,uniforms:{}};
  exact.material.onBeforeCompile(sh);
  assert.match(sh.fragmentShader,/diffuseColor.rgb = mix/);
  assert.equal(sh.uniforms.stockHook.value,1);
  exact.material.onBeforeRender();assert.equal(exact.material.userData.drawHook,true);
  assert.equal(material.userData.drawHook,undefined);
  release.setVisible(false);
  assert.equal(sh.uniforms.sdAccVisible.value,0);
  release(); assert.equal(exact.material,material);assert.equal(exact.userData.accessoryDecalV2,undefined);
});
test('all 32 ID layers have pinned independent source art and fitted target packages',async()=>{
  const {selectAccessoryDecals}=await import(moduleUrl);
  const art=new URL('art/True3d/decal-v2/accessories/',root);
  const {looks}=JSON.parse(readFileSync(new URL('fits.json',art)));
  const catalog=JSON.parse(readFileSync(new URL('art/True3d/wardrobe/catalog.json',root)));
  const ids=new Set();const seen=new Map();
  const sha=file=>{if(!seen.has(file.href))seen.set(file.href,createHash('sha256').update(readFileSync(file)).digest('hex'));return seen.get(file.href);};
  for(const [look,rows] of Object.entries(looks)){
    const [fighter,outfit]=look.split('/');
    const cat=catalog.fighters[fighter].find(row=>row.id===outfit);
    for(const row of rows){
      assert(cat.slots.includes(row.slot));
      assert.equal(cat.sha256,row.glb);assert.equal(sha(new URL(cat.file,root)),row.glb);
      assert.equal(sha(new URL(row.fitFile,art)),row.fitSha256);
      assert(!ids.has(row.id));ids.add(row.id);
      assert.deepEqual(selectAccessoryDecals(looks,look,row.id),[row]);
      assert(row.surveyCoverage>0);
    }
  }
  assert.deepEqual([...ids].sort(),[...'FLMW'].flatMap(f=>Array.from({length:8},(_,i)=>`SDV2-${f}0${i+1}`)));
});
