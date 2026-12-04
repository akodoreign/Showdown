import test from 'node:test';
import assert from 'node:assert/strict';
import {Input} from '../../js/input.js';
const store=new Map();
globalThis.localStorage={getItem:k=>store.get(k)??null,setItem:(k,v)=>store.set(k,v)};
globalThis.addEventListener=()=>{};
test('fresh pad uses four face attacks and the right bumper for Heavy; Classic restores original bindings',()=>{
  store.clear(); const input=new Input();
  assert.deepEqual([input.padmap.A,input.padmap.B,input.padmap.D,input.padmap.HK,input.padmap.C],[[2],[3],[0,4],[1],[5]]);
  assert.equal(input.padPreset,'modern'); input.setPadPreset('classic');
  assert.deepEqual(input.padmap.HK,[10]); assert.deepEqual(input.padmap.C,[1,5]);
  assert.equal(new Input().padPreset,'classic');
});
test('legacy partial custom map survives selecting presets and reload, including an occupied L3',()=>{
  store.clear(); const raw=JSON.stringify({evade:[6,10],B:[3,17]}); store.set('rs_pad',raw);
  let i=new Input(); assert.deepEqual(i.padmap.HK,[]); assert.deepEqual(i.padmap.C,[1,5]); const custom=structuredClone(i.padmap);
  i.setPadPreset('modern'); assert.deepEqual(i.padmap.HK,[1]); i.setPadPreset('classic');
  i=new Input(); i.setPadPreset('custom'); assert.deepEqual(i.padmap,custom); assert.equal(store.get('rs_pad'),raw);
  assert.deepEqual(new Input().padmap,custom);
});
test('editing Modern saves a custom layout, without changing either factory preset',()=>{
  store.clear(); const i=new Input(); assert.ok(i.bindHeavyKick('pad',4)); const custom=structuredClone(i.padmap);
  assert.deepEqual(custom.D,[0,1]); assert.equal(new Input().padPreset,'custom');
  i.setPadPreset('modern'); assert.deepEqual(i.padmap.D,[0,4]); assert.deepEqual(i.padmap.HK,[1]);
  i.setPadPreset('custom'); assert.deepEqual(i.padmap,custom);
});
