import assert from 'node:assert/strict';
import {test} from 'node:test';
import {AI} from '../../js/ai.js';
import {Fighter} from '../../js/fighter.js';
import {BY_ID} from '../../js/roster.js';

// Match.step passes think() straight to Fighter.update; btn is a press edge, x is facing-relative.
function setup(id='akuro', facing=1, difficulty=3) {
  const m={projectiles:[],opts:{timer:0}}, i=facing===1?0:1;
  m.f=[new Fighter(BY_ID[i===0?id:'shizue'],1,m),new Fighter(BY_ID[i===1?id:'shizue'],2,m)];
  const me=m.f[i], op=m.f[1-i]; me.toNeutral(); op.toNeutral();
  me.x=0; op.x=.64*facing;
  return {ai:new AI(m,i,difficulty),me,op};
}
function seeded(t) {
  let s=123456789;
  t.mock.method(Math,'random',()=>((s=(Math.imul(s,1664525)+1013904223)>>>0)/4294967296));
}
const directionalC=i=>i.btn==='C' && Math.abs(i.x)===1 && !i.motion && !i.down && !i.superReq;

test('no grasp against unavailable targets, across lanes, or at weapon-only range',t=>{
  seeded(t);
  for(const change of [({me})=>{me.y=.3;}, ({op})=>{op.y=.3;}, ({op})=>{op.x=1.1;},
    ({op})=>{op.z=.6;}, ({op})=>{op.invuln=2;}, ({op})=>{op.state='down';},
    ({op})=>{op.state='blockstun';}, ({op})=>{op.state='roll';}]) {
    const ctx=setup(); change(ctx); ctx.ai.roll=()=>true;
    ctx.ai.noteBlock(ctx.op); ctx.ai.noteBlock(ctx.op);
    assert.ok(!directionalC(ctx.ai.think()));
  }
});

test('a missed or interrupted grasp does not schedule a throw or immediately retry',t=>{
  seeded(t);
  const {ai,me,op}=setup(); ai.roll=()=>true;
  assert.ok(directionalC(ai.think()));
  me.state='hitstun';
  for(me.sf=0;me.sf<18;me.sf++) assert.equal(ai.think().btn,null);
  me.toNeutral(); ai.noteBlock(op); ai.noteBlock(op);
  for(let t=0;t<60;t++) assert.ok(!directionalC(ai.think()));
});

test('a guarded opponent just outside catch range draws a committed walk-in, not a distant throw', t=>{
  seeded(t);const {ai,me,op}=setup('natsuko');op.x=1.22;ai.noteBlock(op);ai.noteBlock(op);ai.roll=()=>true;
  let intent=ai.think();assert.equal(intent.x,1);assert.equal(intent.btn,null);
  op.x=.82;intent=ai.think();assert.ok(directionalC(intent));
});

test('Katsuo still selects his motion grab separately from universal grasp',t=>{
  seeded(t);
  const choices=new Set();
  for(let trial=0;trial<512;trial++) {
    const {ai,me}=setup('katsuo'); const i=ai.think();
    if(directionalC(i)) choices.add('grasp');
    if(i.motion===me.def.specials.find(s=>s.type==='grab').input && ['A','B','C'].includes(i.btn) && i.x===0) choices.add('special');
  }
  assert.deepEqual(choices,new Set(['grasp','special']));
});

test('point-blank grasp is an occasional neutral mixup, more likely after two guarded attacks',t=>{
  seeded(t);
  function count(guarded) {
    let starts=0;
    for(let i=0;i<512;i++) {
      const {ai,op}=setup('akuro',i%2?1:-1);
      if(guarded) {ai.noteBlock(op); ai.noteBlock(op);}
      if(directionalC(ai.think())) starts++;
    }
    return starts;
  }
  const neutral=count(false), turtle=count(true);
  assert.ok(neutral>0 && neutral<80, `neutral: ${neutral}/512`);
  assert.ok(turtle>neutral*2 && turtle<256, `guarded: ${turtle}/512`);
});

for(const facing of [1,-1]) for(const corner of ['own','opponent']) {
  test(`CPU releases C, then presses it once to throw into the ${corner} corner, facing ${facing}`,t=>{
    seeded(t);
    const {ai,me,op}=setup('akuro',facing);
    me.x=(corner==='own'?-5:5)*facing; op.x=me.x+.64*facing;
    ai.noteBlock(op); ai.noteBlock(op);
    let opener;
    for(let tick=0;tick<300;tick++) {opener=ai.think(); if(directionalC(opener)) break;}
    assert.ok(directionalC(opener));
    me.state='graspHold';
    const presses=[];
    for(me.sf=0;me.sf<40;me.sf++) {
      const i=ai.think();
      if(i.btn!==null) {
        assert.ok(directionalC(i)); assert.equal(i.x,corner==='own'?-1:1); presses.push(me.sf);
      }
    }
    assert.equal(presses.length,1);
    assert.ok(presses[0]>=3 && presses[0]<18, `throw frame: ${presses[0]}`);
  });
}
