// CPU-only. See wardrobe-roster.md for scope, inputs, receipts and image limitations.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {root,catalogPath,indexPath,ram,scope,sha} from './wardrobe-roster-spec.mjs';
import {coverage} from './wardrobe-roster-surface.mjs';
const candidate=process.env.WARDROBE_TEST_CATALOG;
const bytes=readFileSync(candidate || new URL(catalogPath,root));
const spec=scope(bytes),self=fileURLToPath(import.meta.url);
function external(p){const rel=path.relative(fileURLToPath(root),path.resolve(p));assert(rel==='..'||rel.startsWith('..'+path.sep)||path.isAbsolute(rel),'Evidence belongs outside checkout');return p;}
const receipt=process.env.WARDROBE_TEST_RECEIPT,sheets=process.env.WARDROBE_TEST_SHEETS;
if(receipt)external(receipt);if(sheets)external(sheets);
if(process.argv.length===2){
  const results=[],pins={};
  for(const fighter of spec.fighters){ram();const p=spawnSync(process.execPath,[self,'--worker',fighter,spec.catalogSha,spec.indexSha],{encoding:'utf8',stdio:['ignore','pipe','inherit'],maxBuffer:16*1024*1024});
    if(p.error)throw p.error;assert.equal(p.status,0,`${fighter}: worker failed (${p.signal||p.status})`);
    const r=JSON.parse(p.stdout);assert.equal(r.fighter,fighter);
    for(const [file,h] of Object.entries(r.pins)){if(pins[file])assert.equal(h,pins[file],'Input changed during run: '+file);pins[file]=h;}
    results.push(...r.cases);console.log(`${fighter}: cold stock + ${r.cases.length} dressed side cases passed`);
  }
  const keys=results.map(r=>`${r.fighter}/${r.outfit}/P${r.side}`).sort();
  assert.deepEqual(keys,spec.fighters.flatMap(f=>spec.catalog.fighters[f].flatMap(r=>[1,2].map(s=>`${f}/${r.id}/P${s}`))).sort());
  if(!process.env.WARDROBE_TEST_FIGHTER)assert.equal(keys.length,120);
  for(const [name,h] of Object.entries(pins)){ram();assert.equal(sha(readFileSync(candidate&&name===catalogPath?candidate:new URL(name,root))),h,'Input changed before receipt: '+name);}
  assert.equal(sha(readFileSync(indexPath)),spec.indexSha,'Index changed before receipt');
  const report={gate:'cpu-match',mode:spec.mode,catalogSha:spec.catalogSha,indexSha:spec.indexSha,candidate:!!candidate,cases:results,pins};
  if(receipt)writeFileSync(receipt,JSON.stringify(report,null,2)+'\n');
  console.log(`PASS ${spec.mode}: ${keys.length} distinct outfit/side cases; catalog ${spec.catalogSha}`);
}else{
  const [flag,fighter,hash,indexHash]=process.argv.slice(2);assert.equal(flag,'--worker');assert.equal(process.argv.length,6);
  assert(spec.fighters.includes(fighter));assert.equal(spec.catalogSha,hash);assert.equal(spec.indexSha,indexHash);
  await worker(fighter);
}
async function worker(id){
  const three=new URL('vendor/three.module.js',root).href,trace=[],pins={},provenance=new Map();
  function auditSources(row,glb){
    const g=JSON.parse(glb.subarray(20,20+glb.readUInt32LE(12))),sources={};
    for(const mesh of g.meshes){const meta=mesh.extras??{};
      if(!meta.sourcePNG && id==='gendo')continue; // Four legacy GLBs cite original mesh packages instead.
      const p=meta.sourcePNG;assert(typeof p==='string'&&p.startsWith(`${id}/${row.id}/`)&&p.endsWith('.png')&&!/[\\:]/.test(p)&&!p.split('/').some(x=>!x||x==='.'||x==='..'),`Foreign or missing canonical sprite: ${p}`);
      const h=sha(readFileSync(path.join(path.dirname(indexPath),p)));assert.equal(h,meta.sourceSHA256,'Canonical sprite hash: '+p);sources[p]=h;
    }
    if(id==='gendo')assert(Object.keys(row.sources??{}).length>0);else assert(Object.keys(sources).length>0);
    provenance.set(row.file,sources);
  }
  function pin(p,b){const h=sha(b);if(pins[p])assert.equal(pins[p],h,'changed: '+p);pins[p]=h;}
  registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){const r=n(u,c);if(u.startsWith(root.href)&&r.source!=null)pin(u.slice(root.href.length),r.source);return r;}});
  const T=await import(three),Request0=Request,fetchBlob=fetch;
  Object.assign(globalThis,{self:globalThis, location:{href:new URL('index.html',root).href},ProgressEvent:class{},
    Request:class extends Request0{constructor(u,i){super(typeof u==='string'?new URL(u,root):u,i);}},
    createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
    async fetch(req){const u=new URL(req?.url??req,root);if(u.protocol==='blob:')return fetchBlob(req);
      assert(u.href.startsWith(root.href),'Request outside checkout: '+u.href);const p=u.href.slice(root.href.length);trace.push(p);ram();
      try{const b=candidate&&p===catalogPath?bytes:readFileSync(u);pin(p,b);
        if(p.startsWith('art/True3d/wardrobe/')&&p.endsWith('.glb')&&!provenance.has(p)){
          const row=spec.catalog.fighters[id].find(r=>r.file===p);assert(row,'Unrequested outfit: '+p);assert.equal(pins[p],row.sha256,'Package changed since catalog entry: '+p);auditSources(row,b);
        }
        return new Response(b);}
      catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
  });
  const live=await import('../../js/live-fighter.js'),{BY_ID}=await import('../../js/roster.js'),{Match}=await import('../../js/game.js');
  assert.deepEqual(Object.keys(BY_ID).sort(),spec.canonical.slice().sort());
  await live.loadWardrobe();const def=BY_ID[id],native=JSON.parse(readFileSync(new URL('art/True3d/roster-receipt.json',root))).fighters.find(r=>r.id===id);
  assert(native?.bindPose);const bodyPath='art/True3d/'+native.file,rows=spec.catalog.fighters[id],cases=[];
  const noop=new Proxy({},{get:()=>()=>0});const preview=p=>p.startsWith('art/True3d/wardrobe/');
  async function bout(row,side){
    ram();const defs=[1,2].map(s=>({...def,costume:s===side?live.selectOutfit(id,row.id):'default'}));
    if(row)assert.equal(defs[side-1].costume,row.id);const start=trace.length;
    const visuals=await live.loadFighters(defs),input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return !!this.cur[p][k]&&!this.prev[p][k];},rumble(){}};
    // Match chooses the opening take with Math.random during construction and at replyFrame.
    // Keep the first take for both A/B runs; retain entropy for Three's generated object IDs.
    const random=Math.random;Math.random=()=>random()*.499;
    let m;try{
      m=new Match({p1:defs[0],p2:defs[1],training:true,rounds:1,timer:0,cpu:{}},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:noop,audio:noop,hud:noop});
      assert.equal(pins[bodyPath],native.glb_sha256);assert(trace.slice(start).includes(bodyPath));
      assert.deepEqual(trace.slice(start).filter(p=>preview(p)&&p.endsWith('.glb')),row?[row.file]:[]);
      const checks=[],bodies=[];let holder,source;
      for(const [i,actor] of m.sprites.entries()){
        assert.equal(actor.f,m.f[i]);const body=actor.model.getObjectByName('Body_Base');assert(body?.isSkinnedMesh);bodies.push(body);
        const bones=[],names=[],holders=[];actor.model.traverse(o=>{if(o.isBone)bones.push(o);if(o.name==='Body_Base')names.push(o);if(o.name==='Wardrobe')holders.push(o);});
        assert.deepEqual(names,[body]);assert.equal(bones.length,62);assert.equal(body.skeleton.bones.length,62);assert.equal(new Set(bones.map(b=>b.name)).size,62);
        assert(bones.every(b=>body.skeleton.bones.includes(b)));assert.deepEqual(body.skeleton.bones.map(b=>b.name),visuals.views[i].body.getObjectByName('Body_Base').skeleton.bones.map(b=>b.name));
        assert.equal(holders.length,i+1===side?1:0);if(i+1!==side)continue;
        holder=holders[0];assert.equal(holder.parent,body.parent);assert.equal(holder.userData.outfit,row.id);
        const {wardrobe,bindScale}=visuals.views[i];source=wardrobe.source;assert.deepEqual(wardrobe.row,row);assert(!source.parent);assert(!source.getObjectByName('Body_Base'));
        const donors=[];source.traverse(o=>{if(o.isMesh)donors.push(o);});const used=new Set(),counts={};
        for(const piece of holder.children){const slot=piece.userData.wardrobeSlot;counts[slot]=(counts[slot]||0)+1;
          const src=source.getObjectByName(piece.userData.sourceMesh);assert(src?.isSkinnedMesh&&!used.has(src));used.add(src);
          assert(piece.isSkinnedMesh&&piece.skeleton===body.skeleton);assert.notEqual(src.geometry,piece.geometry);assert.equal(piece.material,src.material);
          const a=src.geometry.attributes,n=a.position.count;assert(n>=3);assert((piece.geometry.index?.count??n)>=3);
          assert(piece.material?.isMaterial&&piece.material.visible&&piece.material.opacity>0&&piece.material.colorWrite);if(piece.material.map)assert(a.uv&&piece.material.map.source.data);
          const remap=src.skeleton.bones.map(b=>body.skeleton.bones.findIndex(t=>t.name===b.name));
          for(const j of new Set([0,Math.floor(n/2),n-1])){const base=new T.Vector3().fromBufferAttribute(a.position,j).multiplyScalar(bindScale);
            assert(base.distanceTo(new T.Vector3().fromBufferAttribute(piece.geometry.attributes.position,j))<2e-6);
            checks.push(()=>{const p=new T.Vector3(),rest=base.clone();
              // Only the registered shoulder fall has solver offsets before shared skinning.
              // Full pins must still be bit-identical to the original fitted vertex.
              const pin=piece.geometry.getAttribute('Shoulder_Pin');
              if(piece.morphTargetInfluences?.length){assert(pin && !piece.userData.shoulderFit.heldReason && piece.geometry.morphTargetsRelative);
                for(const [i,w] of piece.morphTargetInfluences.entries()){
                  assert(Number.isFinite(w)&&w>=0&&w<=1);const off=new T.Vector3().fromBufferAttribute(piece.geometry.morphAttributes.position[i],j);
                  if(pin.getX(j)===1)assert.equal(off.lengthSq(),0);rest.addScaledVector(off,w);
                }}
              for(let k=0;k<4;k++){
              const ix=remap[a.skinIndex.getComponent(j,k)];p.addScaledVector(rest.clone().applyMatrix4(body.bindMatrix).applyMatrix4(body.skeleton.boneInverses[ix]).applyMatrix4(body.skeleton.bones[ix].matrixWorld),a.skinWeight.getComponent(j,k));}
              p.applyMatrix4(body.bindMatrixInverse).applyMatrix4(body.matrixWorld);
              const actual=piece.getVertexPosition(j,new T.Vector3()).applyMatrix4(piece.matrixWorld);assert(actual.distanceTo(p)<2e-5,`${id}/${row.id} P${side} ${piece.name} vertex ${j} skin mismatch`);return actual;});
          }
        }
        assert.equal(used.size,donors.length);assert.deepEqual(counts,row.primitives);assert.equal(pins[row.file],row.sha256);
      }
      assert.notEqual(bodies[0].skeleton,bodies[1].skeleton);assert(bodies[0].skeleton.bones.every(b=>!bodies[1].skeleton.bones.includes(b)));
      const state=[],frames=[],samples=[],pixels={};
      function tick(raw={},n=1){for(let j=0;j<n;j++){input.prev=input.cur;input.cur={1:raw,2:raw};m.step();}ram();}
      function witness(label,expectedState){const snapshot=[];for(const [i,s] of m.sprites.entries()){
        const f=m.f[i];assert.equal(f.state,expectedState,label);assert.equal(f.facing,i?-1:1);s.root.updateMatrixWorld(true);
        const gear=[];s.model.traverse(o=>{if(/^(Held_|Hip_|Stowed_|Back_)/.test(o.name))gear.push([o.name,o.parent?.name,o.visible,...o.matrixWorld.elements]);});
        const pose=bodies[i].skeleton.bones.flatMap(b=>b.matrixWorld.elements);assert(pose.every(Number.isFinite));
        snapshot.push({state:f.state,mf:f.mf,move:f.move?.name??null,hp:f.hp,x:f.x,y:f.y,z:f.z,gear,pose});
      }state.push(snapshot);
      if(row){const visible=new Set();m.scene.traverseVisible(o=>visible.add(o));assert(visible.has(bodies[side-1]));assert(holder.children.every(p=>visible.has(p)),label+' hidden primitive');
        samples.push(checks.map(check=>check()));if(['idle','crouch','heavy','kick'].includes(label)){
          const {upper,lower,png}=coverage(T,m.sprites[side-1],visuals.views[side-1].height,!!sheets);
          pixels[label]={upper,lower};assert(upper>0&&lower>0,`${id}/${row.id} P${side} ${label}: frontmost upper=${upper} lower=${lower}`);
          if(png)frames.push([label,png]);
        }
      }}
      tick({},135);Math.random=random;witness('idle','idle');tick({down:true},8);witness('crouch','crouch');tick({},10);
      for(const [button,move] of [['C','heavy'],['D','kick']]){tick({[button]:true});assert(m.f.every(f=>f.move?.name===move),`${id}: ${button} did not start ${move}`);
        tick({},m.f[0].move.startup);witness(move,'attack');tick({},m.f[0].move.total+8);witness(move+' recovery','idle');}
      if(row){assert(samples[1].some((p,j)=>p.distanceTo(samples[0][j])>.02),'static garment in crouch');
        for(const j of [2,4])assert(samples[j].some((p,k)=>p.distanceTo(samples[0][k])>.015),'static strike pose');}
      return {state,frames,pixels};
    }finally{Math.random=random;if(m)m.dispose();else visuals.dispose();}
  }
  const baseline=(await bout(null,0)).state;assert.deepEqual(trace.filter(preview),[],'Stock requested preview catalog/assets');
  await live.loadOutfitCatalog();assert.equal(pins[catalogPath],spec.catalogSha);
  assert.deepEqual(live.outfitsFor(id).map(x=>[x.costume,x.name]),rows.map(r=>[r.id,r.name]));assert.equal(live.selectOutfit(id,'not-a-canonical-outfit'),'default');
  for(const row of rows){let html='';for(const side of [1,2]){
    const {state,frames,pixels}=await bout(row,side);
    for(const [j,s] of state.entries())for(const [i,{pose,gear,...game}] of s.entries()){
      const {pose:ref,gear:stockGear,...stock}=baseline[j][i];assert.deepEqual(game,stock,`${id}/${row.id} P${side} phase ${j}: gameplay`);
      assert(pose.every((v,k)=>Math.abs(v-ref[k])<2e-5),`${id}/${row.id} P${side} phase ${j}: native bone changed`);
      assert.equal(gear.length,stockGear.length);for(const [k,g] of gear.entries()){assert.deepEqual(g.slice(0,3),stockGear[k].slice(0,3));assert(g.slice(3).every((v,l)=>Math.abs(v-stockGear[k][l+3])<2e-5),`${id}/${row.id} dressed=P${side} actor=P${i+1} phase=${j} ${g[0]} maxMatrixDelta=${Math.max(...g.slice(3).map((v,l)=>Math.abs(v-stockGear[k][l+3])))}`);}
    }
    cases.push({fighter:id,outfit:row.id,side,frontmostPixels:pixels,sha256:row.sha256,canonicalSpriteCount:Object.keys(provenance.get(row.file)).length,primitives:Object.values(row.primitives).reduce((a,b)=>a+b,0)});
    if(sheets)html+=`<h2>P${side}</h2>`+frames.map(([label,png])=>`<figure><figcaption>${label}</figcaption><img src="data:image/png;base64,${png.toString('base64')}"></figure>`).join('');
  }if(sheets){mkdirSync(sheets,{recursive:true});writeFileSync(path.join(sheets,`${id}-${row.id}.html`),`<!doctype html><meta charset=utf-8><style>body{background:#171b23;color:white;font:16px system-ui}figure{display:inline-block;margin:4px}</style><h1>${id} / ${row.id}</h1><p>CPU posed triangles, depth tested: upper garment teal, lower amber, other wardrobe purple, body gray, equipment silver. Not texture or WebGL evidence. Catalog ${spec.catalogSha}.</p>${html}`);}}
  console.log(JSON.stringify({fighter:id,cases,pins}));
}
