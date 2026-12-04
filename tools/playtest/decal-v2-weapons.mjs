import {test} from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from '../../vendor/three.module.js';
import {registerHooks} from 'node:module';
import {readFile} from 'node:fs/promises';

const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const Req=Request, fetch0=fetch;
Object.assign(globalThis,{self:globalThis,location:repo,ProgressEvent:class{},
  Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  async fetch(req){const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return fetch0(req);assert(u.href.startsWith(repo.href));
    try{return new Response(await readFile(u));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
});

const api=()=>import('../../js/decal-v2-weapons.js').catch(error=>{
  assert.fail(`Weapon decal adapter not available: ${error.message}`);
});

test('selection isolates alternatives and never defaults to audition or alternate weapons',async()=>{
  const {selectWeaponDecals,weaponDecals}=await api();
  assert.equal(weaponDecals.length,48);
  assert.equal(new Set(weaponDecals.map(x=>x.id)).size,48);
  const path='rensei/weapons/rensei_katana.glb';
  assert.deepEqual(selectWeaponDecals(path,'sdw-01-quiet-service').map(x=>x.id),['sdw-01-quiet-service']);
  assert.deepEqual(selectWeaponDecals(path,'off'),[]);
  assert.ok(selectWeaponDecals(path).length);
  assert.equal(selectWeaponDecals(path).filter(x=>x.id.startsWith('sdw-01')).length,1);
  const audition=weaponDecals.find(x=>x.id==='sdw-04-naginata-satin');
  assert.deepEqual(selectWeaponDecals(audition.prop),[]);
  assert.deepEqual(selectWeaponDecals(audition.prop,audition.id),[]);
  assert.deepEqual(selectWeaponDecals(audition.prop,audition.id,{audition:true}),[audition]);
  assert.deepEqual(selectWeaponDecals('natsuko/weapons/natsuko_yari.glb',audition.id),[]);
});

test('an actor-local mounted look follows clones without changing source GLB inputs, visibility, or transforms',async()=>{
  const {selectWeaponDecals,mountWeaponDecals}=await api();
  const rows=selectWeaponDecals('rensei/weapons/rensei_katana.glb','sdw-01-quiet-service');
  const source=new THREE.Group(), geometry=new THREE.BoxGeometry();
  const m=new THREE.MeshStandardMaterial({name:'polished',metalness:.37});
  const blade=new THREE.Mesh(geometry,m);blade.name='forged_blade';source.add(blade);
  const root=source.clone(true);root.position.set(4,2,-3);root.visible=false;
  const before=root.matrix.clone();root.updateMatrix();before.copy(root.matrix);
  const tex=new THREE.Texture(), original=root.children[0].material;
  const release=mountWeaponDecals(root,rows.map(row=>({row,texture:tex})));
  const instance=root.children[0].material;
  assert.notEqual(instance,original);assert.equal(instance.metalness,.37);
  assert.equal(source.children[0].material,m);assert.equal(root.children[0].geometry,geometry);
  assert.equal(root.clone(true).children[0].material,instance);
  assert.equal(root.visible,false);root.updateMatrix();assert.ok(root.matrix.equals(before));
  const shader={uniforms:{},vertexShader:'#include <common>\n#include <begin_vertex>',fragmentShader:'#include <common>\n#include <map_fragment>'};
  instance.onBeforeCompile(shader);assert.match(shader.fragmentShader,/showdownWeapon/);
  assert.equal(shader.uniforms.showdownWeaponTex0.value,tex);
  release();release();assert.equal(root.children[0].material,m);
});

const uniforms=mesh=>{
  const sh={vertexShader:THREE.ShaderLib.standard.vertexShader,fragmentShader:THREE.ShaderLib.standard.fragmentShader,uniforms:{}};
  mesh.material.onBeforeCompile(sh); return sh.uniforms;
};
const testLook=(row,texture)=>({row,texture});

test('native held/drop/pickup and Tamotsu equipped/flight copies keep the per-actor look',async()=>{
  const {createWeaponDecalAdapter,weaponDecals}=await api();
  assert.equal(typeof createWeaponDecalAdapter,'function','native source adapter');
  const {BY_ID}=await import('../../js/roster.js');
  const {Match}=await import('../../js/game.js');
  const {loadFighters}=await import('../../js/live-fighter.js');
  const base=BY_ID.tamotsu, defs=[{...base,decals:'off',weaponDecals:'off'},{...base,decals:'off',weaponDecals:'off'}];
  const visuals=await loadFighters(defs);
  const ids=['sdw-02-crescent-shade','sdw-06-limb-glaze','sdw-06-arrowhead-light','sdw-06-quiver-lip'];
  const selected=ids.map(id=>weaponDecals.find(row=>row.id===id));
  const textures=ids.map(()=>new THREE.Texture());
  const adapter=createWeaponDecalAdapter(new Map(selected.map((row,i)=>[row.prop,[testLook(row,textures[i])]])));
  const original=visuals.views[0].tamotsuKit;
  const decorated=selected.map((row,i)=>adapter.sourceFor(row.prop,original[i]));
  assert.equal(adapter.sourceFor(selected[0].prop,original[0]),decorated[0]);
  visuals.views[0].tamotsuKit=decorated;
  const scene=new THREE.Scene(), noop=new Proxy({},{get:()=>()=>0});
  const match=new Match({p1:defs[0],p2:defs[1],arena:'kakita_garden',training:true,cpu:{}},{scene,camera:new THREE.PerspectiveCamera(),visuals,input:noop,audio:noop,hud:noop,fx:noop});
  try {
    const [visual,stock]=match.sprites, names=['Held_Scimitar','Ranged_Yumi','Nocked_Arrow','Back_Quiver'];
    const part=(v,i)=>v.model.getObjectByName(names[i]).getObjectByName(selected[i].meshes[0]);
    for (let i=0;i<4;i++) {
      assert.equal(uniforms(part(visual,i)).showdownWeaponTex0?.value,textures[i]);
      assert.equal(uniforms(part(stock,i)).showdownWeaponTex0,undefined);
      assert.equal(part(visual,i).geometry,part(stock,i).geometry);
    }
    const held=visual.model.getObjectByName(names[0]), blade=part(visual,0), bow=visual.model.getObjectByName(names[1]), nocked=visual.model.getObjectByName(names[2]);
    assert.equal(held.visible,true);assert.equal(bow.visible,false);assert.equal(nocked.visible,false);
    match.disarm(match.f[0]);match.render();
    const drop=match.f[0].weaponDrop;
    assert.equal(drop.mesh.getObjectByName(blade.name).material,blade.material);
    assert.equal(held.visible,false);
    match.f[0].toNeutral();match.f[0].x=drop.x;match.f[0].z=drop.z;match.f[0].update({x:0},match.f[1]);match.render();
    assert.equal(held.visible,true);assert.equal(drop.mesh.parent,null);
    const f=match.f[0];f.state='attack';f.move={name:'horsearcher',startup:99,total:130,def:{id:'horsearcher',proj:{kind:'arrow'}}};f.mf=1;
    visual.syncEquipment();assert.equal(bow.visible,true);assert.equal(nocked.visible,true);assert.equal(held.visible,false);
    const arrow=visual.projectile('arrow');
    assert.equal(arrow.getObjectByName(selected[2].meshes[0]).material,part(visual,2).material);
    scene.remove(arrow);
  } finally {match.dispose();adapter.dispose();visuals.dispose();}
});
