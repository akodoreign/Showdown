// Real match clocks and Audio selection; substitute only I/O (no browser, models or sound device).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { readdirSync, readFileSync } from 'node:fs';
import { Audio } from '../../js/audio.js';
import { ROSTER } from '../../js/roster.js';
registerHooks({resolve(spec, ctx, next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual=()=>({})',shortCircuit:true};
  return spec === 'three' ? {url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true} : next(spec,ctx);
}});
const { Match } = await import('../../js/game.js');
globalThis.addEventListener = () => {};
Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null}});
const quiet = new Proxy({}, {get:() => () => {}});
const directory = (lang,id) => new URL(`../../assets/voice/${lang}/${id}/`, import.meta.url);
function takes(lang,id,line) {
  const dir = directory(lang,id), files = readdirSync(dir);
  const count = JSON.parse(readFileSync(new URL('voice.json',dir)))[line] ?? 0;
  const names = Array.from({length:count}, (_,i) => `${line}_${i}.ogg`);
  assert.deepEqual(files.filter(f => f.startsWith(line+'_') && f.endsWith('.ogg')).sort(),names);
  return names.map((name,i) => ({name,duration:i+1}));
}
function bout(p1,p2,audio,extra={}) {
  const m = new Match({p1,p2,timer:0,...extra},{audio,hud:quiet,fx:quiet,visuals:{views:[{},{}]}});
  m.readHumans = () => [{x:0},{x:0}]; m.render=()=>{};
  return m;
}
function soundtrack(lang) {
  const a = new Audio(); a.voiceLang=lang; a.sfx=()=>{};
  const played=[]; a.play=(buf)=>{played.push(buf.name);return {stop(){}};};
  return {a,played};
}
function tick(m,n) { while(n-->0)m.step(); }

test('muted or locked audio still selects each authored intro gesture on its speaker’s original clock',t=>{
  for (const lang of ['en','ja']) for (const def of ROSTER) {
    const count=takes(lang,def.id,'intro').length;
    for (let index=0;index<count;index++) for (const mode of ['off',lang]) {
      const rng=t.mock.method(Math,'random',()=> (index+.5)/count);
      try {
        const {a,played}=soundtrack(mode);
        const m=bout(def,def,a), [one,two]=m.f;
        assert.deepEqual(one.emoteCue,{kind:'intro',index,startFrame:one.sf},def.id);
        assert.ok(!two.emoteCue); assert.equal(m.replyFrame,16);
        tick(m,15); assert.ok(!two.emoteCue); const startFrame=two.sf;
        tick(m,1); assert.deepEqual(two.emoteCue,{kind:'intro',index,startFrame});
        assert.ok(!one.emoteCue); assert.equal(m.fightFrame,100);
        tick(m,83); assert.equal(m.phase,'intro'); tick(m,1);
        assert.equal(m.phase,'fight'); assert.ok(m.f.every(f=>!f.emoteCue)); assert.deepEqual(played,[]);
      } finally {rng.mock.restore();}
    }
  }
});

test('decoded intro uses the selected buffer once, and its duration drives reply / fight stamps',t=>{
  const [one,two]=ROSTER;
  for (const lang of ['en','ja']) {
    const {a,played}=soundtrack(lang); a.ctx={currentTime:0};
    for (const f of [one,two]) a.voices[`${lang}/${f.id}`]={intro:takes(lang,f.id,'intro')};
    // A reroll inside Audio would pick the opposite take.
    let inAudio=false, reply=false;
    const voice=a.voice.bind(a); a.voice=(...args)=>{inAudio=true;try{return voice(...args);}finally{inAudio=false;}};
    const rng=t.mock.method(Math,'random',()=>inAudio===reply ? .75 : .25);
    try {
      const m=bout(one,two,a); assert.equal(m.f[0].emoteCue.index,1);
      assert.deepEqual(played,['intro_1.ogg']); assert.equal(m.replyFrame,129);
      reply=true; tick(m,128); assert.equal(played.length,1); tick(m,1);
      assert.equal(m.f[1].emoteCue.index,0); assert.deepEqual(played,['intro_1.ogg','intro_0.ogg']);
      assert.equal(m.fightFrame,224); const stamps=[]; m.hud={announce:()=>stamps.push(m.pf)};
      tick(m,95); assert.equal(m.phase,'fight'); assert.deepEqual(stamps,[194]);
    } finally {rng.mock.restore();}
  }
});

test('a failed decode does not renumber the other intro or victory take',async t=>{
  const {a,played}=soundtrack('en'); a.ctx={currentTime:0};
  t.mock.method(globalThis,'fetch',async()=>({json:async()=>({intro:2,win:2,attack:2})}));
  a.loadBuf=async url=>url.endsWith('_0.ogg') ? null : {name:url.split('/').pop(),duration:1};
  await a.loadVoices('natsuko');
  for(const line of ['intro','win']) {
    assert.equal(a.voice('natsuko',line,1,1,0),undefined);
    assert.equal(a.voice('natsuko',line,1,1,1),1); a.ctx.currentTime++;
  }
  assert.equal(a.voice('natsuko','attack'),1);
  assert.deepEqual(played,['intro_1.ogg','win_1.ogg','attack_1.ogg']);
});

test('every intermediate KO or timeout win cues the winner at 110; a draw cues neither',()=>{
  const [one,two]=ROSTER, {a,played}=soundtrack('off'), m=bout(one,two,a,{rounds:3});
  const wipes=[],shown=[]; m.hud={...quiet,announce(){},popup(){},flash(){},wipe:()=>wipes.push(m.pf),victory:(...args)=>shown.push(args)};
  for (const [round,side] of [1,2,0,2,1].entries()) {
    tick(m,100); assert.equal(m.phase,'fight');
    const winner=m.f[side-1], loser=m.f[2-side], index=winner?.wins;
    if (side===1) {loser.hp=0; m.ko(winner,loser);}
    else {if(loser) loser.hp--; m.timeUp();}
    while(m.pf<109)m.step(); assert.ok(m.f.every(f=>!f.emoteCue));
    tick(m,1);
    if (winner) {
      assert.equal(winner.state,'win'); assert.deepEqual(winner.emoteCue,{kind:'roundWin',index,startFrame:0});
      assert.ok(!loser.emoteCue);
    } else assert.ok(m.f.every(f=>!f.emoteCue));
    const cue=winner?.emoteCue; tick(m,109); assert.equal(m.pf,219);
    assert.equal(winner?.emoteCue,cue); assert.equal(m.round,round+1); tick(m,1);
    assert.equal(m.phase,'intro'); assert.equal(m.round,round+2); assert.ok(m.f.every(f=>!f.emoteCue));
  }
  assert.deepEqual(wipes,[188,188,188,188,188]); assert.deepEqual(shown,[]); assert.deepEqual(played,[]);
});

test('all displayed victory quotes own their cue at 140 through the original result clock, even without sound',t=>{
  for(const def of ROSTER) for (const [index,quote] of def.quotes.entries()) {
    const rng=t.mock.method(Math,'random',()=> (index+.5)/def.quotes.length);
    try {
      const {a}=soundtrack('off'), m=bout(ROSTER[0],def,a,{rounds:1});
      const [loser,winner]=m.f, shown=[]; tick(m,100); loser.hp--; m.timeUp();
      m.hud={popup(){},victory:(...args)=>shown.push(args)};
      tick(m,110); assert.equal(winner.state,'win'); assert.ok(!winner.emoteCue);
      tick(m,29); assert.deepEqual(shown,[]); tick(m,1);
      assert.deepEqual(shown,[[def,quote,true]]); assert.equal(m.quote,quote);
      assert.deepEqual(winner.emoteCue,{kind:'win',index,startFrame:winner.sf}); assert.equal(winner.sf,30);
      assert.ok(!loser.emoteCue); const cue=winner.emoteCue; tick(m,179);
      assert.equal(m.over,false); assert.equal(winner.emoteCue,cue); tick(m,1);
      assert.equal(m.over,true); assert.equal(m.winner,winner); assert.equal(m.quote,quote);
      assert.ok(m.f.every(f=>!f.emoteCue));
    } finally {rng.mock.restore();}
  }
});

test('final audio follows the displayed line in the installed language, or stays silent if unrecorded',t=>{
  for (const lang of ['en','ja']) for (const def of ROSTER) {
    const recorded=takes(lang,def.id,'win');
    // gen_voices.py: EN speaks the first two quotes (none for the Silent Blade);
    // JA has one take: Rensei's “One cut” is his second quote, not his first.
    const slots=lang==='en' ? def.id==='yasurugi'?[]:[0,1] : [def.id==='rensei'?1:0];
    assert.equal(recorded.length,slots.length,`${lang}/${def.id}`);
    for(const [index,quote] of def.quotes.entries()) {
      const rng=t.mock.method(Math,'random',()=> (index+.5)/def.quotes.length);
      try {
        const {a,played}=soundtrack(lang); a.ctx={currentTime:0}; a.voices[`${lang}/${def.id}`]={win:recorded};
        const m=bout(def,ROSTER[0],a,{rounds:1}); tick(m,100); m.f[1].hp--; m.timeUp(); tick(m,140);
        assert.equal(m.quote,quote); assert.equal(m.f[0].emoteCue.index,index);
        const take=slots.indexOf(index);
        assert.deepEqual(played,take<0?[]:[`win_${take}.ogg`],`${lang}/${def.id}: ${quote}`);
      } finally {rng.mock.restore();}
    }
  }
});





