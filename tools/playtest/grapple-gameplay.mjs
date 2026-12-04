// Real Match, raw keyboard polling, command readers and fighters; no models, GPU or browser.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input, DEFAULT_KEYS } from '../../js/input.js';
import { ROSTER } from '../../js/roster.js';
import { STAGE_HALF } from '../../js/fighter.js';
registerHooks({resolve(spec,ctx,next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual = () => ({})',shortCircuit:true};
  return spec === 'three' ? {url:new URL('../../vendor/three.module.js',import.meta.url).href,shortCircuit:true} : next(spec,ctx);
}});
const { Match } = await import('../../js/game.js');
Object.defineProperty(globalThis, 'localStorage', {value:{getItem:()=>null}});
globalThis.addEventListener = () => {};
const quiet = new Proxy({}, {get:() => () => {}});
function bout(def=ROSTER[0],side=1,facing=1) {
  const input = new Input(), log=[]; input.pads=()=>[];
  const m = new Match({p1:def,p2:def,timer:0},{audio:quiet,fx:quiet,hud:quiet,scene:quiet,input,visuals:{views:[{},{}]},events:(type,data)=>log.push({type,...data})});
  m.render=()=>{}; m.phase='fight'; const a=m.f[side-1], b=m.f[2-side];
  a.x=0; b.x=.7*facing; a.toNeutral(); b.toNeutral(); m.faceEachOther();
  const key=(p,name)=>DEFAULT_KEYS[p][name][0];
  function tick(n=1) {while(n--){input.poll();m.step();}}
  function keys(...names) {input.keys.clear();for(const k of names)input.keys.add(key(side,k));}
  function attempt() {keys(facing===1?'right':'left','C');tick();assert.equal(a.move?.name,'throw');}
  function catchFirst() {attempt();tick(a.move.startup+1);assert.equal(a.state,'graspHold');assert.equal(b.state,'grasped');}
  return {a,b,m,log,tick,keys,input,key,attempt,catchFirst};
}

test('close direction + Heavy catches without damage; held Heavy never releases; both bodies stay attached',()=>{
  for(const def of ROSTER)for(const side of [1,2])for(const facing of [-1,1]){
    const {a,b,log,input,tick,key,catchFirst}=bout(def,side,facing);
    catchFirst(); const pair=[a.x,b.x,a.z,b.z];
    assert.ok((b.x-a.x)*facing>0 && Math.abs(b.x-a.x)<.8); assert.equal(a.z,b.z);
    for(const k of ['up','depthNear','C'])input.keys.add(key(b.side,k));
    tick(10); assert.deepEqual([a.state,b.state],['graspHold','grasped']);
    assert.deepEqual([a.x,b.x,a.z,b.z],pair); assert.equal(a.facing,facing);assert.equal(b.facing,-facing);
    assert.equal(b.hp,b.maxHp); assert.ok(!log.some(e=>e.type==='hit'));
  }
});

test('fresh Heavy chooses forward, back or default forward; one hit, flight and recovery',()=>{
  for(const def of ROSTER)for(const side of [1,2])for(const facing of [-1,1])for(const x of [-1,0,1]){
    const {a,b,log,tick,keys,catchFirst,m}=bout(def,side,facing);
    catchFirst(); keys(); tick(6); const dmg=m.damageOf(a,b,a.move);
    // A guaranteed catch is not a second random hit roll; armor cannot cancel its toss.
    b.buffs.evade={t:10,mag:1}; b.buffs.armor={t:10,mag:.5};
    keys('C',...(x?[x*facing>0?'right':'left']:[]));tick();
    const dir=(x||1)*facing;
    assert.equal(b.state,'knockdown');assert.equal(b.hp,b.maxHp-dmg);
    assert.ok(b.vy>0 && b.vx*dir>0 && (b.x-a.x)*dir>0); assert.equal(a.facing,dir);
    const start=b.x;keys();tick(m.hitstop+4);assert.ok(b.y>0 && (b.x-start)*dir>.10);
    tick(110);assert.ok(a.free && b.free);assert.equal(log.filter(e=>e.type==='hit' && e.move==='throw').length,1);
  }
});

test('contacts on each active tick only: four for natural fists, two for armed and disarmed',()=>{
  for(const def of ROSTER)for(const disarmed of [false,true])for(const side of [1,2])for(const facing of [-1,1]){
    const n=def.weapon==='fists'?4:2;
    for(let offset=0; offset<=n+1; offset++){
      const {a,b,tick,attempt}=bout(def,side,facing);a.disarmed=disarmed;
      attempt();b.z=1;tick(a.move.startup-1+offset);b.z=0;
      tick();assert.equal(a.state==='graspHold',offset>=1 && offset<=n,`${def.id} disarmed=${disarmed} active offset ${offset}`);
      assert.equal(a.move.active,n);assert.equal(b.hp,b.maxHp);assert.equal(a.disarmed,disarmed);
    }
  }
});

test('45 unfrozen decision ticks; no release from a stale press, timeout or victim input',()=>{
  for(const deliberate of [false,true]) {
    const {a,b,m,tick,attempt,keys,input,key,log}=bout();
    attempt();keys();tick(a.move.startup);keys('C');tick(); // pressed on the catch itself
    assert.equal(a.state,'graspHold');keys();m.hitstop=4;tick(4);assert.equal(a.sf,0);
    tick(44); assert.equal(a.state,'graspHold');assert.equal(a.sf,44);
    keys(deliberate?'C':'A');input.keys.add(key(b.side,'C'));tick();
    assert.equal(a.state,deliberate?'attack':'idle');assert.equal(b.state,deliberate?'knockdown':'idle');
    keys();tick(2);assert.equal(log.filter(e=>e.type==='hit').length,Number(deliberate));
    if(!deliberate){assert.ok(a.free && b.free);assert.equal(b.hp,b.maxHp);}
  }
});

test('a fresh Heavy tapped during a held hitstop keeps its direction; pre-catch freeze input does not',()=>{
  const {a,b,m,tick,attempt,keys}=bout(); attempt();keys();tick(a.move.startup);
  m.hitstop=2;keys('C','left');tick();keys();tick();tick();tick();assert.equal(a.state,'graspHold');
  m.hitstop=3;keys('C','left');tick();keys();tick(2);assert.equal(a.state,'graspHold');tick();
  assert.equal(b.state,'knockdown');assert.ok(b.vx<0);
});

test('timer, reset and delayed opponent attacks break the pair before hitstop, in either slot',()=>{
  for(const side of [1,2])for(const action of ['time','reset','pillar-on-attacker','pillar-on-victim','lethal']){
    const {a,b,m,tick,keys,catchFirst}=bout(ROSTER[0],side); catchFirst();keys();
    if(action==='time'){m.opts.timer=1;m.clock=1;m.pf=59;tick();assert.equal(m.phase,'ko');}
    else if(action==='reset'){m.startRound();assert.ok(m.f.every(f=>f.state==='intro'));}
    else {
      const target=action==='pillar-on-victim'?b:a, owner=target===b?a:b;
      if(action==='lethal')target.hp=1;
      m.pillars.push({owner,x:target.x,z:target.z,t:1,sp:{id:'delayed',kind:'pillar',dmg:120}});tick();
      assert.equal(target.state,'knockdown');assert.ok(owner.free);assert.ok(m.hitstop>0);
      assert.equal(m.phase,action==='lethal'?'ko':'fight');
    }
    assert.ok(!m.grasp);assert.ok(!m.f.some(f=>['graspHold','grasped'].includes(f.state)));
  }
});

test('first button uses direction at its edge even across hitstop; neutral Heavy cannot become a grab later',()=>{
  for(const side of [1,2])for(const facing of [-1,1])for(const withDir of [true,false]){
    const {a,m,tick,keys}=bout(ROSTER[0],side,facing), forward=facing>0?'right':'left';
    m.hitstop=2;keys('C',...(withDir?[forward]:[]));tick();keys(...(withDir?[]:[forward]));tick(2);
    assert.equal(a.move?.name,withDir?'throw':'heavy');
  }
});

test('held defender follows the holder on its lane; pushboxes never collapse at stage ends',()=>{
  for(const facing of [-1,1])for(const side of [1,2])for(const dir of [-1,1]){
    const {a,b,tick,keys,catchFirst}=bout(ROSTER[0],side,facing);catchFirst();
    a.x=STAGE_HALF*facing;a.z=1.4;keys();tick(); // move the anchor to the wall
    const check=()=>{assert.ok([a,b].every(f=>Math.abs(f.x)<=STAGE_HALF));assert.ok(Math.abs(a.x-b.x)>=.54);};
    check();assert.equal(b.z,a.z);assert.ok(Math.abs(b.x-a.x)<.6);assert.equal(Math.sign(b.x-a.x),facing);
    keys('C',dir*facing>0?'right':'left');tick();check();assert.equal(b.state,'knockdown');assert.equal(Math.sign(b.vx),dir*facing);
    for(let n=0;n<32;n++){tick();check();}
  }
});

test('reject airborne, recovering invulnerable and out-of-range targets on the contact tick',()=>{
  for(const side of [1,2])for(const facing of [-1,1])for(const mode of ['air','invulnerable','knockdown','getup','depth','distance','behind','guard']){
    const {a,b,tick,attempt,keys}=bout(ROSTER[0],side,facing);attempt();keys();tick(a.move.startup);
    if(mode==='air'){b.state='jump'; b.y=.3;b.vy=.1;}
    if(mode==='invulnerable')b.invuln=2;
    if(mode==='knockdown'||mode==='getup'){b.state=mode;b.sf=0;}
    if(mode==='depth')b.z=.50;
    if(mode==='distance')b.x=.951*facing;
    if(mode==='behind')b.x=-.7*facing;
    if(mode==='guard'){b.buffs.evade={t:10,mag:1};b.state='blockstun';b.stun=3;}
    tick();assert.equal(a.state==='graspHold',mode==='guard',mode);assert.equal(b.hp,b.maxHp);
    if(mode==='invulnerable'){tick();assert.equal(a.state,'graspHold','last active tick retries');}
  }
});

test('simultaneous grabs whiff without a sword clash; an active strike beats a reaching hand in either slot',()=>{
  const blade=ROSTER.find(d=>d.weapon==='katana');
  for(const side of [1,2])for(const facing of [-1,1])for(const other of ['throw','light']){
    const {a,b,m,tick,attempt,keys,log}=bout(blade,side,facing);attempt();keys();
    tick(a.move.startup);b.startNormal(other);b.mf=b.move.startup;tick();
    assert.ok(!m.grasp && !log.some(e=>e.type==='clash'));assert.equal(b.hp,b.maxHp);
    if(other==='throw'){tick(40);assert.ok(a.free && b.free);assert.equal(a.hp,a.maxHp);}
    else {assert.equal(a.state,'hitstun');assert.ok(a.hp<a.maxHp);}
  }
});

test('older projectile contacts cannot spend an unrelated universal catch window',()=>{
  const {a,b,tick,attempt,keys,m}=bout();attempt();keys();
  m.pillars.push({owner:a,x:b.x,z:b.z,t:1,sp:{id:'old',kind:'pillar',dmg:10}});
  b.invuln=2;tick();assert.equal(b.hp,b.maxHp);assert.equal(a.hitCount,0);
  tick(a.move.startup);assert.equal(a.state,'graspHold');
});

test('command grabs still resolve immediately and Hiruma 236+C still releases her projectile',()=>{
  for(const def of ROSTER)for(const sp of def.specials.filter(s=>s.type==='grab' || s.id==='spearthrow'))for(const facing of [-1,1]){
    const {a,b,m,tick,keys,log}=bout(def,2,facing), forward=facing>0?'right':'left';
    const dirKeys={2:['down'],3:['down',forward],5:[],6:[forward]};
    const seq=sp.input==='22'?'252':sp.input;
    for(let i=0;i<seq.length;i++){keys(...dirKeys[seq[i]],...(i===seq.length-1?['C']:[]));tick();}
    assert.equal(a.move?.def,sp);keys();
    if(sp.id==='spearthrow'){
      b.x=a.x+3*facing;
      m.sprites[a.side-1].projectile=()=>({scale:{x:1},position:{set(){}},userData:{}});
      tick(sp.startup-1);assert.equal(m.projectiles.length,0);tick();
      assert.equal(m.projectiles[0]?.kind,'spear');assert.equal(m.projectiles[0]?.returnWeapon,true);
    } else {
      tick(sp.startup);assert.equal(b.state,'knockdown');assert.ok(b.hp<b.maxHp);assert.equal(log.filter(e=>e.move===sp.id && e.type==='hit').length,1);
    }
    assert.ok(!m.grasp);assert.ok(!a.disarmed && !b.disarmed);
  }
});

test('Training reports grab startup/window on the attempt and damage/KD only on deliberate release',()=>{
  for(const def of ROSTER){
    const {a,b,m,tick,keys,catchFirst}=bout(def);
    m.opts.training=true;m.train={hist:[],last:'',t:0,combo:0,comboDmg:0};
    catchFirst();const info=m.train.info;assert.equal(info.name,'throw');assert.equal(info.startup,a.move.startup+1);
    assert.equal(info.active,def.weapon==='fists'?4:2);assert.equal(info.dmg,0);assert.equal(info.onHit,null);
    keys();tick();keys('C');tick();assert.equal(info.onHit,'KD');assert.equal(info.dmg,Math.round(b.maxHp-b.hp));assert.equal(m.train.combo,1);
  }
});

test('a lethal toss enters airborne KO on the chosen side, not a grounded collapse',()=>{
  for(const facing of [-1,1]){
    const {a,b,m,keys,tick,catchFirst,log}=bout(ROSTER[0],1,facing);b.hp=1;catchFirst();keys();tick();
    keys('C',facing>0?'left':'right');tick();assert.equal(m.phase,'ko');assert.equal(m.koWinner,a);
    assert.equal(b.hp,0);assert.equal(b.state,'knockdown');assert.equal(b.visualGroundKO,false);
    assert.equal(Math.sign(b.vx),-facing);assert.equal(log.filter(e=>e.type==='ko').length,1);assert.ok(!m.grasp);
  }
});
