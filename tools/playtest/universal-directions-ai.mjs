import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AI } from '../../js/ai.js';
import { Fighter } from '../../js/fighter.js';
import { BY_ID, ROSTER } from '../../js/roster.js';
import { Input } from '../../js/input.js';
import { registerHooks } from 'node:module';

function setup(d = 2, side = 1) {
  const m = { projectiles: [], opts: {timer: 0}, audio: {voice(){}} };
  m.f = ['akuro','shizue'].map((id,i) => new Fighter(BY_ID[id],i+1,m));
  const ai = new AI(m,side-1,d), {me,op} = ai;
  me.toNeutral(); op.toNeutral(); me.x=0; op.x=.8*me.facing;
  return {ai,me,op,m};
}

function seed(t,n=7301) {
  return t.mock.method(Math,'random',() => (n=(Math.imul(n,1664525)+12345)>>>0)/2**32);
}

test('throw break is one difficulty-dependent reaction per hold, not A mashing', t => {
  seed(t); const results=[];
  for (const d of [1,2,3,4]) {
    const {ai,me,m,op}=setup(d), frames=[];
    const decisions=t.mock.method(ai,'roll');
    for (let hold=0; hold<240; hold++) {
      me.state='hitstun'; ai.think(); me.state='grasped'; m.grasp={att:op,def:me};
      const before=decisions.mock.callCount();
      const presses=[];
      for (me.sf=0;me.sf<16;me.sf++) {
        const it=ai.think(); if (it.btn) {assert.equal(it.btn,'A');presses.push(me.sf);}
      }
      assert.ok(presses.length<=1); frames.push(...presses);
      assert.equal(decisions.mock.callCount()-before,1,'no retry even after a failed roll');
    }
    assert.ok(frames.length>0 && frames.length<240, `d${d}: ${frames.length} breaks`);
    assert.ok(frames.every(f=>f>0 && f<10));
    results.push({count:frames.length,time:frames.reduce((n,f)=>n+f,0)/frames.length});
  }
  for(let i=1;i<4;i++) {assert.ok(results[i].count>results[i-1].count);assert.ok(results[i].time<results[i-1].time);}
});

const tracking = it => it.btn==='HK' && it.x===1 && !it.down && !it.motion;
test('read a sidestep across the ordinary alignment threshold in either facing', t => {
  seed(t);
  for (const side of [1,2]) {
    const {ai,op}=setup(2,side); ai.roll=()=>true; op.state='dodge'; op.sf=6; op.z=.43;
    assert.ok(tracking(ai.think()));
    for (let i=0;i<20;i++) assert.ok(!tracking(ai.think()),'one swing, not a forward HK every tick');
  }
});
test('repeated lateral steps earn a tracking read, not mere misalignment or distant movement', t => {
  seed(t);
  for (const [x,z,moving,expect] of [[.8,.4,true,true],[.8,.4,false,false],[3,.4,true,false],[.8,1.4,true,false]]) {
    const {ai,op}=setup(); ai.roll=()=>true; op.state='walk'; op.x=x; op.z=z; let swung=false;
    for (let tick=0;tick<8;tick++) {op.vz=moving ? .025 : 0;op.z+=op.vz;swung ||= tracking(ai.think());}
    assert.equal(swung,expect,`${x}, ${z}, moving=${moving}`);
  }
});

const standingB = it => it.btn==='B' && !it.down && !it.motion && !it.superReq;
test('a sidestep near the corner of the strike arc is out of reach on the diagonal', t => {
  seed(t); const {ai,me,op}=setup(); ai.roll=()=>true; op.state='dodge'; op.sf=6;
  op.z=.84;op.x=1.14*me.scale; assert.ok(!tracking(ai.think()));
});
test('take a safe close crouch release with fresh B, including from low blockstun', t => {
  seed(t);
  for (const fromBlock of [false,true]) {
    const {ai,me,op}=setup(); ai.roll=()=>true;
    if (fromBlock) {
      me.state='blockstun'; me.crouchGuard=true; me.stun=1;
      const guard=ai.think(); assert.ok(guard.down && !guard.btn); me.update(guard,op);
    } else me.update({x:-1,down:true},op);
    const it=ai.think();
    assert.ok(standingB(it),`from low blockstun: ${fromBlock}`);
    me.update(it,op);assert.equal(me.move.name,'risingMid');
  }
});
test('a guarded low with recovery left can be punished before the guard timer expires', t => {
  seed(t); const {ai,me,op}=setup(); ai.roll=()=>true;
  op.state='attack'; op.move={name:'sweep',heavy:true,dmg:72,guard:'low',startup:16,active:4,recovery:28,total:48,reach:[0,1.2]}; op.mf=25;
  me.state='blockstun'; me.crouchGuard=true; me.stun=1; ai.guardLow=true; ai.guardT=22;
  me.update(ai.think(),op);
  const it=ai.think();
  assert.ok(standingB(it),'safe rising mid competes with the queued heavy punish');
  me.update(it,op);assert.equal(me.move.name,'risingMid');
});
test('keep low guard against a live low; no rising mid out of foot range', t => {
  seed(t);
  const {ai,me,op}=setup(); ai.roll=()=>true; me.update({x:-1,down:true},op);
  op.state='attack';op.move={name:'low',dmg:30,guard:'low',startup:20,active:3,total:40,reach:[0,1.5]}; op.mf=16;
  const guard=ai.think(); assert.ok(guard.down && guard.x===-1 && !guard.btn);
  op.toNeutral();op.x=4; for(let tick=0;tick<6;tick++) assert.ok(!standingB(ai.think()));
});

test('unscripted normal CPU bouts resolve throw breaks and land both new strikes', async t => {
  const hook=registerHooks({resolve(spec,ctx,next) {
    if (spec==='./live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual=()=>({})',shortCircuit:true};
    return spec==='three' ? {url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true} : next(spec,ctx);
  }});
  t.after(()=>hook.deregister());
  const { Match }=await import('../../js/game.js');
  Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null},configurable:true});
  globalThis.addEventListener=()=>{};
  const quiet=new Proxy({}, {get:()=>()=>{}}), mesh=()=>({scale:{x:1},rotation:{z:0},position:{set(){}},userData:{}});
  const fx=new Proxy({norm:{emit(){}},projectileMesh:mesh,dropWeapon:mesh},{get:(o,k)=>o[k]??quiet[k]});
  const scores=[];
  for(let i=0;i<ROSTER.length;i++) {
    const random=seed(t,7301+i*127), score={holds:0,throwBreak:0,throw:0,trackingStrike:0,risingMid:0};
    const m=new Match({p1:ROSTER[i],p2:ROSTER[(i+7)%ROSTER.length],cpu:{1:true,2:true},timer:60,difficulty:2},
      {input:new Input(),visuals:{views:[{},{}]},audio:quiet,hud:quiet,scene:quiet,fx,events:(name,e)=>{
        if(name==='throwBreak') score.throwBreak++;
        if(name==='hit' && e.dmg>0 && ['throw','trackingStrike','risingMid'].includes(e.move)) score[e.move]++;
      }});
    m.render=()=>{};
    for(let j=0;j<3800 && m.phase!=='ko' && !m.over;j++) {
      const previous=m.grasp; m.step(); if(m.grasp && m.grasp!==previous) score.holds++;
    }
    scores.push(score); random.mock.restore();
  }
  const stats=Object.fromEntries(Object.keys(scores[0]).map(k=>[k,{total:scores.reduce((n,s)=>n+s[k],0),bouts:scores.filter(s=>s[k]>0).length}]));
  t.diagnostic(JSON.stringify({bouts:scores.length,...stats}));
  for(const k of ['throwBreak','throw','trackingStrike','risingMid']) assert.ok(stats[k].bouts>=2,`resolved ${k} across matchups`);
  assert.ok(stats.throwBreak.total<stats.holds.total,'holds are not automatically escaped');
});
