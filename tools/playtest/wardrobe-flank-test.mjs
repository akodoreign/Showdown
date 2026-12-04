import test from 'node:test';
import assert from 'node:assert/strict';
let probe;try{probe=await import('./wardrobe-flank-surface.mjs')}catch(e){if(e.code!== 'ERR_MODULE_NOT_FOUND')throw e;}
test('outside air, cloth behind skin, alpha discard, close contact and true cover differ',()=>{
 assert.ok(probe,'finite depth classifier required');
 const f=probe.relation;
 assert.deepEqual([f(1,-Infinity,-Infinity),f(1,.9,.9),f(1,-Infinity,1.2),f(1,1.00001,1.00001),f(1,1.1,1.1)],['open','behind','alpha','contact','covered']);
});
test('foreground belt must not count as bare torso cloth; rear skin is not a hole',async()=>{
 const T=await import('../../vendor/three.module.js');
 const tri=(kind,d,slot)=>{const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute([-.6,-.6,.5,.6,-.6,.5,0,.6,.5],3));const mesh=new T.Mesh(g,new T.MeshBasicMaterial({side:T.DoubleSide}));mesh.userData.wardrobeSlot=slot;const pos=Float32Array.from(g.attributes.position.array);for(let i=2;i<pos.length;i+=3)pos[i]=d;return {g,mesh,kind,weights:new Float32Array(3).fill(1),pos,sign:1};};
 const frame={gate:{hipX:-1,low:-1,hi:1,lateral:.2},origin:new T.Vector3(),axis:new T.Vector3(0,0,1),scale:40,list:[tri('body',0),tri('core',-.5,'torso'),tri('outfit',.5,'belt')]};
 const s=probe.screen(T,frame,1);assert(s.counts.clothOnly.behind>0);assert.equal(s.counts.dressed.covered,s.counts.visible);assert.equal(s.largest,0);assert.equal(probe.layerKind('belt'),'outfit');assert.equal(probe.layerKind('side-waist-panel'),'core');
});

test('alpha-discarded triangle remains a geometry hit; an intervening hand occludes, not covers, the target',async()=>{
 const T=await import('../../vendor/three.module.js');
 function primitive(kind,z,nearHand=false){const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute([-.5,-.5,z,.5,-.5,z,0,.5,z],3));g.setAttribute('uv',new T.Float32BufferAttribute([.5,.5,.5,.5,.5,.5],2));const mat=new T.MeshBasicMaterial({side:T.DoubleSide});if(kind==='core'){mat.alphaTest=.5;mat.map=new T.Texture({width:1,height:1,alpha:new Uint8Array([0])});}const mesh=new T.Mesh(g,mat);return {kind,mesh,g,pos:g.attributes.position.array,sign:1,weights:new Float32Array(3).fill(nearHand?0:1)};}
 const frame={gate:{hipX:-1,low:-1,hi:1,lateral:.05},origin:new T.Vector3(),axis:new T.Vector3(0,0,1),scale:40,list:[primitive('body',0),primitive('core',.1)]};
 let s=probe.screen(T,frame,1);assert(s.counts.visible>100);assert.equal(s.counts.dressed.alpha,s.counts.visible);assert.equal(s.largest,s.counts.visible);frame.list.push(primitive('body',.2,true));s=probe.screen(T,frame,1);assert(s.counts.target>100);assert.equal(s.counts.visible,0);assert.equal(s.largest,0);assert.equal(s.counts.bodyOccluded,s.counts.target);
});
