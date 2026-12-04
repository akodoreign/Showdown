import assert from 'node:assert/strict';
import {test} from 'node:test';
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:safeResolve});
function safeResolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}
const Req=Request, fetch0=fetch, read=p=>readFileSync(new URL(p,repo));
const denied=new Set(), requested=new Set();
Object.assign(globalThis,{self:globalThis,location:new URL(repo),ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return fetch0(req);assert(u.href.startsWith(repo.href));const path=decodeURIComponent(u.href.slice(repo.href.length));requested.add(path);if(denied.has(path))return new Response(null,{status:404});try{return new Response(read(path));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const T=await import(three), {loadFighters,loadOutfitCatalog}=await import('../../js/live-fighter.js'), {Match}=await import('../../js/game.js'), {BY_ID}=await import('../../js/roster.js'), {weaponDecals}=await import('../../js/decal-v2-weapons.js');
await loadOutfitCatalog();
const root='art/True3d/decal-v2/', json=p=>JSON.parse(read(root+p));
const select=(fighter,costume,decals)=>({...BY_ID[fighter],costume,decals});
const quiet=new Proxy({},{get:()=>()=>0}), input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(){return false},rumble(){}};
const ids=model=>{const result=new Set();model.traverse(o=>{const d=o.userData;for(const id of [d.outfitDecalV2,d.characterDecalV2?.id,d.surfaceDecalV2?.id,...(d.accessoryDecalV2??[])])if(id)result.add(id);if(o.isMesh && o.material?.isMeshStandardMaterial){const shader={uniforms:{},vertexShader:T.ShaderLib.standard.vertexShader,fragmentShader:T.ShaderLib.standard.fragmentShader};o.material.onBeforeCompile(shader);for (const [key,u] of Object.entries(shader.uniforms))if(key.startsWith('showdownWeaponTex')&&u.value.userData.showdownWeaponId)result.add(u.value.userData.showdownWeaponId);}});return [...result].sort();};
async function bout(left,right,check){const visuals=await loadFighters([left,right]);const scene=new T.Scene();scene.userData.fighterNoon=true;let m;try{m=new Match({p1:left,p2:right,training:true,rounds:1,timer:0,cpu:{}},{scene,camera:new T.PerspectiveCamera(),visuals,input,fx:quiet,audio:quiet,hud:quiet});await check(m,visuals);}finally{if(m)m.dispose();else visuals.dispose();}}

test('wardrobe exact ID is mounted only on the addressed actor; generic off restores stock',async()=>{
 const options=json('outfits/placements.json').options;const id='LY06',[fighter,costume]=options[id].outfit.split('/');
 await bout(select(fighter,costume,id),select(fighter,costume,'off'),m=>{
  assert.deepEqual(ids(m.sprites[0].model),[id]);assert.deepEqual(ids(m.sprites[1].model),[]);
 });
});

test('real installed matcher binds all exact IDs to their own playable look, without enabling other options',async()=>{
 const sets=[['outfits',Object.entries(json('outfits/placements.json').options).map(([id,r])=>[id,...r.outfit.split('/')])],['accessories',Object.entries(json('accessories/fits.json').looks).flatMap(([k,rows])=>rows.map(r=>[r.id,...k.split('/')]))],...['character/placements.json','hair.json'].map(p=>[p,Object.entries(json(p).actors).flatMap(([actor,r])=>Object.keys(r.options).map(id=>[id,actor,'default']))])];
 const actual=[];
 for(const [name,rows] of sets){assert.equal(rows.length,32,name);for(const [id,fighter,costume] of rows){
  await bout(select(fighter,costume,id),select(fighter,costume,'off'),m=>{assert.deepEqual(ids(m.sprites[0].model),[id],`${fighter}/${costume}`);assert.deepEqual(ids(m.sprites[1].model),[]);});actual.push(id);
 }}
 for(const row of weaponDecals){if(row.audition||row.id==='sdw-02-last-light')continue;const fighter=row.prop.split('/')[0];
  await bout(select(fighter,'default',row.id),select(fighter,'default','off'),(m,vs)=>{
   const sources=[vs.views[0].shuriken,...(vs.views[0].tamotsuKit??[])].filter(Boolean);const stock=[vs.views[1].shuriken,...(vs.views[1].tamotsuKit??[])].filter(Boolean);
   assert.deepEqual([...new Set([m.sprites[0].model,...sources].flatMap(ids))],[row.id]);assert.deepEqual([m.sprites[1].model,...stock].flatMap(ids),[]);
  });actual.push(row.id);
 }
 assert.equal(new Set(actual).size,171);
 console.log('Installed exact options:',actual.join(' '));
});

test('wrong outfit, missing PNG, disabled source and separate weapon audition options leave native play stock',async()=>{
 requested.clear();denied.add(root+'weapons/sdw-01-quiet-tide.png');
 try{await bout(select('rensei','default','sdw-01-quiet-tide'),select('natsuko','default','sdw-04-naginata-satin'),m=>{
  assert.deepEqual(m.sprites.flatMap(v=>ids(v.model)),[]);assert(requested.has(root+'weapons/sdw-01-quiet-tide.png'));assert(![...requested].some(p=>/naginata|rensei_tanto/.test(p)));});
 }finally{denied.clear();}
 await bout(select('rensei','default','sdw-02-last-light'),select('shizue','default','AR01'),m=>{assert.deepEqual(m.sprites.flatMap(v=>ids(v.model)),[]);assert.equal(m.sprites[0].projectile,undefined);});
});

test('ordinary defaults limit each axis; player-specific URL choices suppress other defaults',async()=>{
 await bout(select('natsuko','default',undefined),select('natsuko','default','off'),m=>{assert.deepEqual(ids(m.sprites[0].model),['hair-v2-bundles-pony','sdw-04-yari-fold']);assert.deepEqual(ids(m.sprites[1].model),[]);});
 globalThis.location.search='?p1Decal=hair-v2-gloss-pony&p2Decal=sdw-04-yari-fold';
 try{await bout(select('natsuko','default',undefined),select('natsuko','default',undefined),m=>{assert.deepEqual(ids(m.sprites[0].model),['hair-v2-gloss-pony']);assert.deepEqual(ids(m.sprites[1].model),['sdw-04-yari-fold']);});}
 finally{globalThis.location.search='';}
});

test('installed weapon looks survive disarm, pickup and native shot copies only on the selected actor',async()=>{
 const choices=['sdw-02-crescent-shade','sdw-06-limb-glaze','sdw-06-arrowhead-light','sdw-06-quiver-lip'];
 await bout({...BY_ID.tamotsu,weaponDecals:choices},select('tamotsu','default','off'),m=>{
  const [v,stock]=m.sprites, f=m.f[0];
  const names=['Held_Scimitar','Ranged_Yumi','Nocked_Arrow','Back_Quiver'];
  const parts=names.map(name=>v.model.getObjectByName(name));
  parts.forEach((o,i)=>assert.deepEqual(ids(o),[choices[i]]));
  assert.deepEqual(ids(stock.model),[]);
  m.disarm(f);m.render();const drop=f.weaponDrop;
  assert.deepEqual(ids(drop.mesh),[choices[0]]);assert.equal(parts[0].visible,false);
  f.toNeutral();f.x=drop.x;f.z=drop.z;f.update({x:0},m.f[1]);m.render();
  assert.equal(parts[0].visible,true);assert.equal(drop.mesh.parent,null);
  f.state='attack';f.move={name:'horsearcher',startup:99,total:130,def:{id:'horsearcher',proj:{kind:'arrow'}}};f.mf=1;
  v.syncEquipment();assert(parts[1].visible&&parts[2].visible&&!parts[0].visible);
  const shot=v.projectile('arrow');assert.deepEqual(ids(shot),[choices[2]]);
  assert.deepEqual(ids(stock.projectile('arrow')),[]);
 });
});
