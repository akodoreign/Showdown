import assert from 'node:assert/strict';
import {test} from 'node:test';
import {AI} from '../../js/ai.js';
import {Fighter} from '../../js/fighter.js';
import {BY_ID} from '../../js/roster.js';

for (const [id,kind] of [['akuro','roll'],['gendo','dodge']]) {
  for (const facing of [1,-1]) test(`${id}: CPU ${kind} against an incoming projectile, facing ${facing}`,()=>{
    const m={projectiles:[],opts:{timer:0}};
    const me=new Fighter(BY_ID[id],1,m), op=new Fighter(BY_ID.shizue,2,m);
    m.f=[me,op]; me.facing=facing; me.x=0; op.x=4*facing; me.z=op.z=.5;
    me.state=op.state='idle'; me.y=op.y=0;
    m.projectiles.push({owner:op,size:.2,z:me.z,x:2*facing,vx:-facing*.12});
    const ai=new AI(m,0,4); ai.roll=()=>true;
    const result=ai.think();
    assert.equal(result.evade,true);
    if(kind==='roll'){assert.equal(result.x,1);assert.equal(result.depth??0,0);}
    else {assert.equal(result.x,0);assert.equal(result.depth,-1);}
    // A second shot on the next tick cannot repeatedly trigger the skill.
    m.projectiles[0]={...m.projectiles[0]};assert.notEqual(ai.think().evade,true);
  });
}
