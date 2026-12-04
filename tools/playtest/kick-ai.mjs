import assert from 'node:assert/strict';
import {test} from 'node:test';
import {AI} from '../../js/ai.js';
import {Fighter} from '../../js/fighter.js';
import {BY_ID} from '../../js/roster.js';

function punish(crouch, remaining, distance) {
  const m={projectiles:[],opts:{timer:0}}, me=new Fighter(BY_ID.akuro,1,m), op=new Fighter(BY_ID.sachiko,2,m);
  m.f=[me,op]; me.toNeutral(); op.state='attack'; op.mf=12;
  op.move={name:'whiff',startup:5,active:3,total:op.mf+remaining,crouch,dmg:25};
  me.x=0;op.x=distance*me.scale;me.z=op.z=0;
  const ai=new AI(m,0,4); ai.roll=()=>true;
  return ai.think();
}
test('CPU can punish a long standing whiff with sweep and a crouching whiff with heavy kick',()=>{
  for(const low of [false,true]){
    const i=punish(low,35,.7);assert.equal(i.btn,'HK');assert.equal(i.down,!low);
  }
});
test('CPU does not choose a slow kick for a short window or out of kick range',()=>{
  assert.notEqual(punish(false,10,.7).btn,'HK');assert.notEqual(punish(false,35,2.5).btn,'HK');
});
