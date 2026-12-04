// Socketless character-select checks; no models or rendering context required.
import test from 'node:test';
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
const root=new URL('../../',import.meta.url);
registerHooks({resolve(s,c,n){return s==='three'?{url:new URL('vendor/three.module.js',root).href,shortCircuit:true}:n(s,c);}});
const live=await import('../../js/live-fighter.js');
const catalog='art/True3d/wardrobe/catalog.json';
const rows=JSON.parse(readFileSync(new URL(catalog,root))).fighters;
const trace=[];
globalThis.fetch=async url=>{trace.push(url); return Response.json(JSON.parse(readFileSync(new URL(url,root))));};

test('stock boot skips the catalog; opening wardrobe lists every installed row by its authored name',async()=>{
  await live.loadWardrobe();
  assert(!trace.includes(catalog));
  assert.equal(typeof live.loadOutfitCatalog,'function','the selector needs a lazy catalog, not a Gendo allowlist');
  await Promise.all([live.loadOutfitCatalog(),live.loadOutfitCatalog()]);
  for(const [fighter,looks] of Object.entries(rows)) {
    assert.deepEqual(live.outfitsFor(fighter).map(x=>[x.costume,x.name]),looks.map(x=>[x.id,x.name]));
    for(const {id} of looks) assert.equal(live.selectOutfit(fighter,id),id);
    assert.equal(live.selectOutfit(fighter,'not-in-catalog'),'default');
  }
  assert.equal(trace.filter(p=>p===catalog).length,1);
  assert(!trace.some(p=>p.endsWith('.glb')));
});

// DOM boundary only: record the actual controls produced by UI.select and drive
// its real menuFor / pointer handlers through to the fighter definitions.
class Element {
  children=[]; nodes=new Map(); isConnected=true; style={setProperty(){}}; classList={toggle(){}};
  set innerHTML(html){this.nodes.clear(); this.children=[]; this.html=html;}
  querySelector(sel){if(!this.nodes.has(sel))this.nodes.set(sel,new Element());return this.nodes.get(sel);}
  querySelectorAll(){return [];}
  appendChild(el){this.children.push(el); return el;}
  setAttribute(k,v){this[k]=v;}
}
globalThis.location={href:new URL('index.html',root).href,search:''};
const {UI}=await import('../../js/ui.js');
const {ROSTER}=await import('../../js/roster.js');
globalThis.document={createElement:tag=>Object.assign(new Element(),{tag})};
globalThis.requestAnimationFrame=()=>{};
function selection(players=2) {
  let inputs={}; const root=new Element(),ui=Object.create(UI.prototype);
  const selected=Promise.withResolvers();
  ui.screen=()=>root; ui.app={audio:{sfx(){}},input:{menuFor:p=>inputs[p]??{},menu:()=>inputs[1]??{}}};
  const screen=ui.select({players,cpuSide:players===1,title:'Choose'},(...picks)=>selected.resolve(picks));
  const step=(p,m)=>{inputs={[p]:m}; screen.nav();};
  const dropdown=p=>root.querySelector('.pv.p'+p).querySelector('.outfit-slot').children.find(e=>e.tag==='select');
  return {step,dropdown,result:selected.promise};
}

test('each player can choose a named look, change fighter independently, and confirm their own palette', async()=>{
  await live.loadWardrobe();
  const s=selection(); await new Promise(r=>setImmediate(r));
  assert.equal(s.dropdown(1)?.children[0]?.textContent,'Stock');
  const g=ROSTER.findIndex(f=>f.id==='gendo');
  for(let i=0;i<g;i++)s.step(1,{right:true});
  for(let i=4;i>g;i--)s.step(2,{left:true});
  const looks=rows.gendo;
  assert.deepEqual(s.dropdown(2).children.map(x=>x.textContent),['Stock',...looks.map(r=>r.name)]);
  const left=s.dropdown(1); left.value=looks[1].id; left.onchange();
  s.step(2,{costume:true});
  for(const p of [1,2]) {
    s.step(p,{left:true}); assert.equal(s.dropdown(p).value,'default');
    assert.equal(s.dropdown(3-p).value,looks[p===1?0:1].id);
    s.step(p,{right:true}); assert.equal(s.dropdown(p).value,looks[p===1?1:0].id);
  }
  s.step(1,{ok:true,palette:2}); assert(s.dropdown(1).disabled);
  s.step(2,{ok:true,palette:3});
  assert.deepEqual((await s.result).map(f=>[f.id,f.costume,f.palette]),[['gendo',looks[1].id,2],['gendo',looks[0].id,3]]);
});

test('arcade commits the single player without waiting for an unreachable CPU cursor',{timeout:1500},async()=>{
  await live.loadWardrobe();
  const s=selection(1);s.step(1,{ok:true});
  const [p1,p2]=await s.result; assert.equal(p1.id,ROSTER[0].id); assert.equal(p1.costume,'default'); assert.equal(p2,null);
});

test('unlocking during the confirmation cue cancels both picks before changing a fighter',async()=>{
  await live.loadWardrobe();
  const s=selection();s.step(1,{ok:true});s.step(2,{ok:true});s.step(2,{back:true});
  const early=await Promise.race([s.result.then(()=>true),new Promise(r=>setTimeout(()=>r(false),410))]);
  assert.equal(early,false);
  s.step(2,{right:true});s.step(2,{ok:true});const [left,right]=await s.result;
  assert.equal(left.id,ROSTER[0].id);assert.equal(right.id,ROSTER[5].id);
});
