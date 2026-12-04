// Real Match, raw keyboard polling, command readers and fighters; no models, GPU or browser.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input, DEFAULT_KEYS } from '../../js/input.js';
import { ROSTER } from '../../js/roster.js';
import { attackMaterial } from '../../js/audio.js';
import { STAGE_HALF } from '../../js/fighter.js';
registerHooks({resolve(spec,ctx,next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual = () => ({})',shortCircuit:true};
  return spec === 'three' ? {url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true} : next(spec,ctx);
}});
const { Match } = await import('../../js/game.js');
Object.defineProperty(globalThis, 'localStorage', {value:{getItem:()=>null}});
globalThis.addEventListener = () => {};
const quiet = new Proxy({}, {get:() => () => {}});
function bout(def,side,facing) {
  const input=new Input(), events=[], popups=[]; input.pads=()=>[];
  const hud=new Proxy({popup:(...args)=>popups.push(args)}, {get:(o,k)=>o[k]??quiet[k]});
  const m=new Match({p1:def,p2:def,timer:0},{audio:quiet,fx:quiet,hud,scene:quiet,input,visuals:{views:[{},{}]},events:(type,data)=>events.push({type,...data})});
  m.render=()=>{};m.phase='fight';const a=m.f[side-1], b=m.f[2-side];
  a.x=0;b.x=.7*facing;a.toNeutral();b.toNeutral();m.faceEachOther();
  const forward=facing>0?'right':'left', back=facing>0?'left':'right';
  function keys(actor,...names){for(const v of Object.values(DEFAULT_KEYS[actor.side]))input.keys.delete(v[0]);for(const n of names)input.keys.add(DEFAULT_KEYS[actor.side][n][0]);}
  function tick(n=1){while(n--){input.poll();m.step();}}
  function catchPair(onCatch=[]){keys(a,forward,'C');tick();assert.equal(a.move.name,'throw');keys(a);tick(a.move.startup);keys(b,...onCatch);tick();assert.equal(b.state,'grasped');}
  return {m,a,b,events,popups,forward,back,keys,tick,catchPair};
}
function matrix(run){for(const def of ROSTER)for(const side of [1,2])for(const facing of [-1,1])run(def,side,facing);}

test('ordinary grasp: A wins the tie on decision ticks 1 through 10, not tick 11',()=>matrix((def,side,facing)=>{
  for(const delay of [0,9,10]){
    const {m,a,b,tick,keys,events,popups,catchPair}=bout(def,side,facing);catchPair();tick(delay);
    a.x=facing*STAGE_HALF;keys(a,'C');keys(b,'A');tick();const broke=delay<10;
    assert.equal(m.grasp,null);assert.equal(b.state,broke?'idle':'knockdown');assert.equal(b.hp===b.maxHp,broke);
    assert.equal(events.filter(e=>e.type==='throwBreak').length,Number(broke));assert.equal(popups.filter(([s,text])=>s===b.side && /throw break/i.test(text)).length,Number(broke));
    if(broke){assert.ok(a.free && b.free);assert.ok(Math.abs(a.x-b.x)>=.55);tick(9);assert.ok(a.free && b.free);assert.equal(events.filter(e=>e.type==='hit').length,0);}
  }
}));
test('catch-frame A held through timeout is stale; a new frozen edge survives only on its pair',()=>{
  matrix((d,s,f)=>{for(const fresh of [false,true]){
    const {m,a,b,tick,keys,events,popups,catchPair}=bout(d,s,f);catchPair(['A']);tick(8);assert.equal(b.state,'grasped');
    if(fresh){keys(b);tick();m.hitstop=5;keys(b,'A');tick();keys(b);tick(4);assert.equal(b.sf,9);tick();}
    else tick(37);
    assert.ok(a.free && b.free);assert.equal(b.hp,b.maxHp);assert.equal(events.filter(e=>e.type==='throwBreak').length,Number(fresh));assert.equal(popups.length,Number(fresh));
  }});
});

test('toward+HK tracks a live lateral dodge, once, with equipped swing or turning kick',()=>matrix((d,s,f)=>{
  for(const disarmed of [false,true])for(const near of [false,true]){
    const {a,b,m,tick,keys,forward,events}=bout(d,s,f);a.disarmed=disarmed;
    const cuts=[],slashes=[];m.fx=new Proxy({impact:(x,y,dir,o)=>cuts.push(o.cut),slash:()=>slashes.push(1)}, {get:(o,k)=>o[k]??quiet[k]});
    keys(a,forward,'HK');tick();const move=a.move,foot=disarmed || d.weapon==='fists';
    assert.equal(move.name,'trackingStrike');assert.equal(move.guard,'mid');assert.equal(!!move.kick,foot);assert.equal(attackMaterial(a,move)==='body',foot);
    b.z=near?.38:-.38;keys(a);tick(move.startup-4);keys(b,near?'depthNear':'depthAway','evade');tick();keys(b);tick(3);
    assert.equal(b.state,'dodge');assert.ok(b.invuln>0);assert.ok(Math.abs(b.z-a.z)>.50);assert.equal(b.hp,b.maxHp);
    tick(2);assert.equal(b.state,'hitstun');assert.deepEqual(cuts,[!foot]);assert.equal(slashes.length,Number(!foot));
    tick(m.hitstop+move.active+1);assert.equal(events.filter(e=>e.move==='trackingStrike').length,1);
  }
}));

test('tracking respects forward, vertical and depth reach, guard, roll, independent immunity and getup',()=>matrix((d,s,f)=>{
  for(const mode of ['far','behind','above','deep','edge','stand guard','low guard','roll','special immunity','stacked immunity','getup','other move']){
    const {a,b,tick,keys,forward}=bout(d,s,f);keys(a,...(mode==='other move'?[]:[forward]),'HK');tick();keys(a);
    tick(a.move.startup-4);
    if(mode==='roll')keys(b,forward,'evade');
    if(['other move','stacked immunity'].includes(mode))keys(b,'evade');
    tick();keys(b);tick(3);
    if(mode==='far')b.x=f*2;if(mode==='behind')b.x=-f*.8;if(mode==='deep')b.z=1.15;
    if(mode==='edge'){b.x=f*(a.move.reach[1]+.22);b.z=.99;}
    if(mode==='above'){b.state='jump';b.y=2.2;b.vy=.01;}
    if(mode==='getup')b.state='getup';if(mode.endsWith('immunity'))b.invuln=2;
    if(mode.endsWith('guard'))keys(b,forward,...(mode==='low guard'?['down']:[]));
    if(mode==='roll')b.x=.7*f;
    tick();assert.equal(b.hp,b.maxHp,mode);assert.equal(b.state==='blockstun',mode.endsWith('guard'),mode);
  }
}));

test('release crouch+B on release or five following unfrozen ticks; otherwise standing/crouching medium',()=>matrix((d,s,f)=>{
  for(const delay of [0,1,5,6,'hold','never crouched']){
    const {a,b,m,tick,keys,events}=bout(d,s,f);
    if(delay!=='never crouched'){keys(a,'down');tick();assert.equal(a.state,'crouch');}
    keys(a);if(typeof delay==='number' && delay){tick();m.hitstop=9;tick(9);tick(delay-1);}
    keys(a,'B',...(delay==='hold'?['down']:[]));tick();const name=delay==='hold'?'crMedium':typeof delay==='number' && delay<=5?'risingMid':'medium';
    assert.equal(a.move.name,name);if(name!=='risingMid')continue;
    assert.equal(a.move.guard,'mid');const move=a.move;keys(a);tick(move.startup);assert.equal(b.hp,b.maxHp);tick();assert.equal(b.state,'hitstun');
    tick(m.hitstop+move.active);assert.equal(events.filter(e=>e.move===name).length,1);
  }
}));

test('a real blocked sweep yields a rising mid punish; a B held before release never converts',()=>matrix((d,s,f)=>{
  for(const stale of [false,true]){
    const {a,b,m,tick,keys,back,events}=bout(d,s,f);keys(a,back,'down');keys(b,'down','HK');tick();
    const sweep=b.move;keys(b);tick(sweep.startup+1);assert.equal(a.state,'blockstun');assert.ok(a.crouchGuard);tick(m.hitstop+a.stun-2);
    if(stale){keys(a,'down','B');tick();keys(a,'B');tick(2);assert.notEqual(a.move?.name,'risingMid');continue;}
    keys(a,'B');tick();keys(a);tick(2);assert.equal(a.move?.name,'risingMid');
    tick(a.move.startup+1);assert.ok(events.some(e=>e.move==='risingMid'),`${d.id} P${s} gap=${Math.abs(a.x-b.x)} reach=${a.move.reach[1]} state=${b.state} mf=${b.mf}`);assert.equal(b.state,'hitstun');assert.equal(a.hp,a.maxHp);
  }
}));

test('freeze preserves release/press ordering, including pre-release taps; rising mid is blockable high or low',()=>matrix((d,s,f)=>{
  for(const before of [false,true])for(const low of [false,true]){
    const {a,b,m,tick,keys,forward}=bout(d,s,f);keys(a,'down');tick();m.hitstop=5;
    keys(a,...(before?['down','B']:['B']));tick();keys(a);tick(4);tick();assert.equal(a.move.name,before?'medium':'risingMid');
    tick(a.move.startup);keys(b,forward,...(low?['down']:[]));tick();assert.equal(b.state,'blockstun');assert.equal(b.hp,b.maxHp);
  }
}));

test('an escape clears attached motion/cancel inputs; A is still fresh when chorded with another face button',()=>{
  const d=ROSTER.find(d=>d.specials.some(sp=>sp.input==='236' && sp.btn==='S'));
  for(const side of [1,2])for(const f of [-1,1]){
    const {m,a,b,tick,keys,forward,back,catchPair}=bout(d,side,f);catchPair();
    keys(a,'down');keys(b,'down');tick();keys(a,'down',forward);keys(b,'down',back);tick();
    keys(a,forward);keys(b,back,'A','C');tick();assert.equal(b.state,'idle');assert.equal(m.grasp,null);
    keys(a);keys(b);tick();keys(a,'B');keys(b,'B');tick();assert.equal(a.move.name,'medium');assert.equal(b.move.name,'medium');
  }
});

test('only an attached defender can break; clock, command grabs and thrown spear are not break events',()=>{
  for(const s of [1,2])for(const f of [-1,1]){
    const clock=bout(ROSTER[0],s,f);clock.catchPair();clock.m.hitstop=2;clock.keys(clock.b,'A');clock.tick(2);
    clock.m.opts.timer=1;clock.m.clock=1;clock.m.pf=59;clock.tick();assert.equal(clock.m.grasp,null);assert.ok(!clock.events.some(e=>e.type==='throwBreak'));assert.ok(!clock.popups.some(([,v])=>/throw break/i.test(v)));
    for(const d of ROSTER)for(const sp of d.specials.filter(x=>x.type==='grab'||x.id==='spearthrow')){
      const {a,b,m,tick,keys,events,popups}=bout(d,s,f);m.sprites[s-1].projectile=()=>({scale:{x:1},position:{set(){}},userData:{}});
      a.startSpecial(sp,1,false);tick(sp.startup-1);keys(b,'A');tick();
      assert.ok(b.hp<b.maxHp);assert.equal(m.grasp,null);assert.ok(!events.some(e=>e.type==='throwBreak'));assert.ok(!popups.some(([,v])=>/throw break/i.test(v)));
    }
  }
});

test('neutral, away, diagonally down, air, and double tap retain their controls; real motions precede rising B',()=>matrix((d,s,f)=>{
  for(const mode of ['neutral','away','down','airHK','airB','dash','special','frozen']){
    const {a,m,tick,keys,forward,back}=bout(d,s,f);
    if(mode==='special'){
      const sp=d.specials.find(sp=>sp.input==='236'&&sp.btn==='S');if(!sp)continue;
      keys(a,'down');tick();keys(a,forward,'down');tick();keys(a,forward,'B');tick();assert.equal(a.move.def,sp);continue;
    }
    if(mode==='dash'){keys(a,forward);tick();keys(a);tick();keys(a,forward,'HK');tick();assert.equal(a.state,'dash');continue;}
    if(mode.startsWith('air')){keys(a,'down');tick();keys(a,'up');tick();assert.equal(a.state,'jump');}
    if(mode==='frozen')m.hitstop=2;
    const dir=mode==='neutral'?[]:mode==='away'?[back]:mode==='down'?['down',forward]:[forward];
    keys(a,...dir,mode==='airB'?'B':'HK');tick();if(mode==='frozen'){keys(a,'down');tick(2);}
    assert.equal(a.move.name,({down:'sweep',airHK:'jKick',airB:'jLight',frozen:'trackingStrike'})[mode]??'heavyKick');
  }
}));

test('uncontested early Heavy still tosses on every break-eligible tick; interruption never announces a break',()=>{
  for(const s of [1,2])for(const f of [-1,1]){
    for(let n=1;n<=10;n++){
      const {a,b,tick,keys,events,catchPair}=bout(ROSTER[0],s,f);catchPair();tick(n-1);keys(a,'C');tick();
      assert.equal(b.state,'knockdown');assert.equal(events.filter(e=>e.type==='hit' && e.move==='throw').length,1);assert.ok(!events.some(e=>e.type==='throwBreak'));
    }
    const {a,b,m,tick,keys,events,popups,catchPair}=bout(ROSTER[0],s,f);catchPair();
    m.pillars.push({owner:b,x:a.x,z:a.z,t:1,sp:{id:'delayed',dmg:25}});tick();assert.ok(m.hitstop);keys(b,'A');tick(m.hitstop+1);
    assert.equal(m.grasp,null);assert.equal(a.state,'knockdown');assert.notEqual(b.state,'grasped');assert.ok(!events.some(e=>e.type==='throwBreak'));assert.ok(!popups.some(([,v])=>/throw break/i.test(v)));
  }
});

test('Training data agrees with all active/whiff/recovery ticks of each new normal',ctx=>{
  const first={trackingStrike:[],risingMid:[]};
  matrix((d,s,f)=>{for(const name of Object.keys(first)){
    const {a,b,m,tick,keys,forward}=bout(d,s,f);b.x=f*4;m.opts.training=true;m.train={hist:[],t:0,combo:0,comboDmg:0};
    if(name==='risingMid'){keys(a,'down');tick();keys(a,'B');}else keys(a,forward,'HK');tick();
    const move=a.move;assert.equal(move.name,name);first[name].push(move.startup+1);keys(a);
    if(s===1){assert.equal(m.train.info.name,name);assert.equal(m.train.info.startup,move.startup+1);assert.equal(m.train.info.active,move.active);assert.equal(m.train.info.recovery,move.recovery);}
    for(let n=0;n<move.total;n++){
      assert.equal(a.mf,n);assert.equal(a.isActive(),n>move.startup && n<=move.startup+move.active);assert.ok(!a.free);tick();
    }
    assert.ok(a.free);assert.equal(b.hp,b.maxHp);
  }});
  for(const [name,values] of Object.entries(first))ctx.diagnostic(`${name}: first contact mf ${Math.min(...values)}–${Math.max(...values)} across ${values.length} roster/slot/facing combinations`);
});

test('holding down through a freeze on low-guard recovery does not erase the earned crouch release',()=>{
  const {a,b,m,keys,back,tick}=bout(ROSTER[0],1,1);keys(a,back,'down');keys(b,'down','HK');tick();
  keys(b);tick(b.move.startup+1);assert.equal(a.state,'blockstun');tick(m.hitstop+a.stun);assert.equal(a.state,'idle');
  m.hitstop=3;tick(2);keys(a,'B');tick(2);assert.equal(a.move.name,'risingMid');
});
