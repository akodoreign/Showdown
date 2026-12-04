// Exercise the app shell with its real roster and outfit resolver. Replace only
// media/DOM boundaries: these checks don't need a GPU, browser, or server.
import test from 'node:test';
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
const root=new URL('../../',import.meta.url), game=new URL('js/main.js',root).href;
const file=p=>new URL(p,root).href;
const mocks={
  three:`export * from '${file('vendor/three.module.js')}'; export class WebGLRenderer {shadowMap={};setPixelRatio(){}setSize(){}}`,
  './audio.js':'export class Audio {playMusic(){}loadVoices(){}}',
  './fx.js':'export class FX {}',
  './arena.js':`export * from '${file('js/arena.js')}'; export class Arena {load(){}}`,
  './showcase.js':'export class Showcase {cache=new Map();stop(){}start(){}key(d){return d.id}has(){return false}clear(){}disposeCache(){}}',
  './ui.js':`export class UI {hud={show(){},hide(){}}; loading(){}clear(){}versus(){} select(_,cb){this.pick=cb}stage(cb){this.stagePick=cb}pause(a,b,items){return {el:{remove(){}},items}}results(w,l,q,items){return items}}`,
  './live-fighter.js':`export * from '${file('js/live-fighter.js')}'; export async function loadFighters(){return {views:[],dispose(){}}}`,
  './game.js':'export class Match {constructor(opts){this.opts=opts;this.f=[opts.p1,opts.p2].map(def=>({def}));}dispose(){}}',
};
registerHooks({resolve(s,c,n){
  if(c.parentURL?.startsWith(game) && Object.hasOwn(mocks,s))return {url:'data:text/javascript,'+encodeURIComponent(mocks[s]),shortCircuit:true};
  return s==='three'?{url:file('vendor/three.module.js'),shortCircuit:true}:n(s,c);
}});
const catalog='art/True3d/wardrobe/catalog.json', seen=[];
const looks={gendo:[{id:'jade',name:'Test Jade Coat'}], haruki:[{id:'mountain',name:'Test Mountain Coat'}]};
Object.assign(globalThis,{window:globalThis,addEventListener(){},innerWidth:960,innerHeight:540,devicePixelRatio:1,
  document:{getElementById(){return {}},querySelector(){return null}},localStorage:{getItem(){return null}},requestAnimationFrame(){},
  location:{pathname:'/game/test/',search:'?p1=gendo&p2=haruki&cpu=1,2&arena=kaiu_wall&rounds=3&difficulty=4&timer=41'},
  async fetch(p){seen.push(p);return Response.json(p===catalog?{version:1,fighters:looks}:JSON.parse(readFileSync(new URL(p,root))));}
});
// Skip only the VS card's real-time hold; leave the rest of the app path intact.
const timer=globalThis.setTimeout;globalThis.setTimeout=(cb,ms,...args)=>timer(cb,ms>=1500?0:ms,...args);
const {BY_ID}=await import('../../js/roster.js');
const wait=async fn=>{for(let i=0;i<100 && !fn();i++)await new Promise(r=>timer(r,10));assert(fn());};

test('stock and named direct matches preserve CPU-vs-CPU and explicit stage, rounds, timer and difficulty',async()=>{
  await import(game); const api=window.RokuganShowdown,app=api.app;
  await wait(()=>app.match);
  assert.deepEqual(app.match.f.map(f=>f.def.costume),['default','default']);assert(!seen.includes(catalog));
  location.search+='&p1Outfit=jade&p2Outfit=mountain';await import(game+'?named');
  const named=window.RokuganShowdown.app;await wait(()=>named.match);
  assert.deepEqual(named.match.f.map(f=>f.def.costume),['jade','mountain']);
  assert.deepEqual(named.match.opts.cpu,{1:true,2:true});assert.equal(named.lastOpts.arena.id,'kaiu_wall');
  assert.deepEqual(['rounds','difficulty','timer'].map(k=>named.match.opts[k]),[3,4,41]);
  assert.deepEqual((await window.RokuganShowdown.outfits('haruki')).map(o=>o.name),['Test Mountain Coat']);
});

test('normal Versus, Versus CPU and Training keep each chosen look through stage select and restart/rematch',async()=>{
  await import(game); const app=window.RokuganShowdown.app; await wait(()=>app.match); app.embed=null;
  for(const [players,training,cpu] of [[2,false,{}],[1,false,{2:true}],[1,true,{2:false}]]) {
    app.versusStart(players,training);
    app.ui.pick({...BY_ID.haruki,costume:'mountain',palette:3},{...BY_ID.gendo,costume:'jade',palette:1});
    await app.ui.stagePick('dragon_monastery');
    const before=structuredClone(app.match.opts);
    assert.deepEqual(app.match.opts.cpu,cpu);assert.equal(app.match.opts.training,training);
    assert.equal(app.lastOpts.arena.id,'dragon_monastery');
    assert.deepEqual(app.match.f.map(f=>[f.def.costume,f.def.palette]),[['mountain',3],['jade',1]]);
    if(training){app.pause();await app.paused.items.find(i=>i.label==='Restart').act();}
    else {app.afterMatch();await app.screen.find(i=>i.label==='Rematch').act();}
    assert.deepEqual(app.match.opts,before);
  }
});
