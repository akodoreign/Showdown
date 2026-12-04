// CPU-only: exercise real player input, move clocks and Match hit resolution without a renderer.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input, CommandReader, DEFAULT_KEYS, CLASSIC_PAD } from '../../js/input.js';
import { Fighter, NORMALS } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';
registerHooks({ resolve(spec, ctx, next) {
  return spec === 'three' ? {url: new URL('../../vendor/three.module.js', import.meta.url).href, shortCircuit:true} : next(spec, ctx);
}});
const { Match } = await import('../../js/game.js');
const quiet = new Proxy({}, {get: () => () => {}});
const store = new Map();
globalThis.localStorage = {getItem:k => store.get(k), setItem:(k,v) => store.set(k,v)};
globalThis.addEventListener = () => {};
function bout(def = ROSTER[0], side = 1, facing = 1, gap = .72) {
  const input = new Input(), pads = []; input.pads = () => pads;
  const m = Object.assign(Object.create(Match.prototype), {input, fx:quiet, hud:quiet, audio:quiet, render(){},
    sprites:[{},{}], projectiles:[], pillars:[], opts:{timer:0}, ai:[null,null], readers:[new CommandReader(),new CommandReader()],
    phase:'fight', pf:0, time:0, hitstop:0, combo:[0,0]});
  m.f = [1,2].map(p => new Fighter(def,p,m));
  const a = m.f[side-1], b = m.f[2-side];
  a.x = 0; b.x = gap * facing; a.facing = facing; b.facing = -facing;
  for (const f of m.f) f.toNeutral();
  return {m,input,pads,a,b,tick(){input.poll(); m.step();}};
}
const neutral = {x:0};

test('feet do not draw a sword, slash, cut, bleed or clash; armed heavies still clash',async()=>{
  const {attackMaterial}=await import('../../js/audio.js');
  const {Animator}=await import('../../js/anim/animator.js');
  const sword=ROSTER.find(f=>f.weapon==='katana');
  for(const name of ['sweep','heavyKick','kick','crKick','heavy']){
    const {m,a,b,tick}=bout(sword,1,1,.63);let clashes=0;const cuts=[],blood=[],slashes=[];
    m.clash=()=>clashes++;m.fx=new Proxy({impact:(x,y,dir,opts)=>cuts.push(opts.cut),blood:(...args)=>blood.push(args),slash:(...args)=>slashes.push(args)}, {get:(o,k)=>o[k]??quiet[k]});
    a.startNormal(name);b.startNormal('heavy');const blade=name==='heavy';
    assert.equal(attackMaterial(a,a.move),blade?'edge':'body',name+' sound');
    assert.equal(Animator.prototype.drawn(a.move),blade,name+' draw');
    a.mf=a.move.startup+1;b.mf=b.move.startup+1;m.resolveHits();assert.equal(clashes,Number(blade),name+' clash');
    if(!blade){assert.deepEqual(cuts,[false],name+' strike');assert.equal(blood.length,0);}
    a.toNeutral();b.toNeutral();b.x=4;a.startNormal(name);a.mf=a.move.startup;tick();assert.equal(slashes.length,Number(blade),name+' trail');
  }
});
test('grounded HK and down+HK select different normals through ordinary fighter intent', () => {
  for (const [down,name] of [[false,'heavyKick'],[true,'sweep']]) {
    const {a,b} = bout(); a.update({x:0,btn:'HK',down},b);
    assert.equal(a.move?.name,name); assert.ok(a.move.normal);
  }
});

test('HK is a dedicated mapped press, not a menu, special strength or motion consumer', () => {
  const {input,pads} = bout();
  for (const [side,key] of [[1,'KeyH'],[2,'Numpad6']]) for (const device of ['keyboard','pad']) {
    const reader = new CommandReader();
    const pad = {index:0,id:'Standard',axes:[],buttons:[]};
    pads.splice(0,pads.length,pad); input.padOwner[0] = side;
    const read = () => { input.poll(); return reader.read(input.cur[side], {HK:input.pressed(side,'HK'), D:input.pressed(side,'D')}, 1); };
    reader.read({down:true},{},1); reader.read({down:true,right:true},{},1); reader.read({right:true},{},1);
    if (device === 'pad') pad.buttons[1] = {pressed:true}; else input.keys.add(key);
    const it = read(); assert.equal(it.btn,'HK'); assert.equal(it.motion,null); assert.equal(it.superReq,false);
    assert.ok(!Object.values(input.menu()).some(Boolean)); assert.equal(input.menuFor(side).palette,-1);
    assert.equal(read().btn,null); input.keys.clear(); pad.buttons=[]; read();
    input.keys.add(DEFAULT_KEYS[side].D[0]); const light = read(); assert.equal(light.motion,'236'); assert.equal(light.btn,'D');
    input.keys.clear(); read();
  }
});
test('old maps get unused defaults only; remaps persist without stealing keys or menu buttons', () => {
  const keys = structuredClone(DEFAULT_KEYS), pad = structuredClone(CLASSIC_PAD);
  for (const p of [1,2]) delete keys[p].HK; delete pad.HK;
  keys[2].A.push('KeyH'); pad.B.push(10);
  store.set('rs_keys', JSON.stringify(keys)); store.set('rs_pad', JSON.stringify(pad));
  try {
    const {input} = bout(); assert.deepEqual(input.keymap[1].HK,[]); assert.deepEqual(input.keymap[2].HK,['Numpad6']); assert.deepEqual(input.padmap.HK,[]);
    assert.equal(input.bindHeavyKick(1,'KeyQ'),false); assert.equal(input.bindHeavyKick(1,'Numpad6'),false);
    for (const i of [0,6,7,8,9,10,11,12,13,14,15,16]) assert.equal(input.bindHeavyKick('pad',i),false);
    assert.ok(input.bindHeavyKick(1,'KeyG')); assert.ok(input.bindHeavyKick('pad',17));
    const saved = new Input(); assert.deepEqual(saved.keymap[1].HK,['KeyG']); assert.deepEqual(saved.padmap.HK,[17]);
  } finally {store.clear();}
});

const kicks = [['kick','D',false],['crKick','D',true],['heavyKick','HK',false],['sweep','HK',true]];
test('the four ground normals have distinct contact, reach and punish windows for every fighter', () => {
  assert.equal(ROSTER.length,15);
  for (const def of ROSTER) for (const side of [1,2]) for (const facing of [-1,1]) for (const [name,btn,down] of kicks) {
    const {m,a,b} = bout(def,side,facing,4);
    a.update({x:0,btn,down},b); const move = a.move, tag = `${def.id} P${side}/${facing} ${name}`;
    assert.equal(move.name,name,tag);
    if (btn === 'HK') {
      const light = NORMALS[down ? 'crKick' : 'kick'];
      assert.ok(NORMALS[name].startup > light.startup && move.recovery > light.recovery && NORMALS[name].reach > light.reach && NORMALS[name].dmg > light.dmg, tag);
      assert.ok(move.recovery - move.bs >= 8, 'unsafe even on last active frame');
    }
    for (let mf=0; mf<move.total; mf++) {
      assert.equal(a.mf,mf,tag); assert.equal(a.free,false,tag);
      assert.equal(a.isActive(),mf>move.startup && mf<=move.startup+move.active,tag);
      assert.equal(a.blocking('mid'),false); m.resolveHits(); assert.equal(b.hp,b.maxHp,'whiff');
      a.update(neutral,b);
    }
    assert.ok(a.free,tag); a.update({x:0,btn:'C'},b); assert.equal(a.move.name,'heavy');
  }
});
test('mid guards high or low; lows beat standing guard; only sweep knocks down', () => {
  for (const def of ROSTER) for (const side of [1,2]) for (const facing of [-1,1]) for (const [name,btn,down] of kicks) {
    for (const guard of ['none','standing','low']) {
      const {m,a,b,tick} = bout(def,side,facing); a.update({x:0,btn,down},b);
      const move = a.move, defend = {x:guard==='none' ? 0 : -1, down:guard==='low'};
      // Set the defender's actual guard intent at contact; do not let backwards walking turn a block into a whiff.
      for (let n=0;n<=move.startup;n++) { m.resolveHits(); assert.equal(b.hp,b.maxHp); a.update(neutral,b); }
      b.update(defend,a); m.resolveHits();
      const block = guard==='low' || (guard==='standing' && !down);
      assert.equal(b.state,block?'blockstun':name==='sweep'?'knockdown':'hitstun',`${def.id} ${name} ${guard}`);
      assert.equal(b.hp===b.maxHp,block); assert.equal(a.hitCount,1);
      const snap = () => [a.mf,a.x,b.hp,b.sf,b.x,b.y]; const before = snap();
      assert.ok(m.hitstop>0); while (m.hitstop) {tick(); assert.deepEqual(snap(),before);}
      tick(); assert.equal(a.mf,before[0]+1); assert.equal(a.hitCount,1); assert.equal(b.hp,before[2]);
    }
  }
});
test('HK retains body frames and kick damage treatment when disarmed, never a slash special; air uses the existing jump kick', () => {
  for (const def of ROSTER) for (const disarmed of [false,true]) for (const down of [false,true]) {
    const {a,b} = bout(def); a.disarmed = disarmed;
    a.update({x:0,down,btn:'HK',motion:def.specials[0].input},b);
    const name = down?'sweep':'heavyKick'; assert.equal(a.move.name,name); assert.equal(a.move.dmg,NORMALS[name].dmg*a.weapon.power);
    a.mf=a.move.startup+1; assert.equal(a.pickFrame(),a.move.frames[1]);
    a.toNeutral(); a.y=.8; a.state='jump'; a.update({x:0,btn:'HK',down},b); assert.equal(a.move.name,'jKick');
  }
});

test('Controls offers editable Heavy Kick button bindings', async () => {
  globalThis.location = new URL('../../index.html',import.meta.url);
  const {UI} = await import('../../js/ui.js'); const {input,pads} = bout();
  pads.push({index:1,id:'DualSense',axes:[],buttons:[]});
  const shell = {overlay:()=>({querySelectorAll:()=>[]})};
  const help = UI.prototype.controls.call(shell,input).innerHTML;
  assert.match(help,/Heavy Kick H/); assert.match(help,/Heavy Kick Num 6/); assert.match(help,/Heavy Kick ○/);
  assert.match(help,/Controller layout/); assert.match(help,/Classic/);
  assert.match(help,/select data-hk=/); assert.match(help,/sweep/i);
});

test('the roster move list names neutral HK Roundhouse Kick and keeps directional kicks distinct', async () => {
  globalThis.location = new URL('../../index.html',import.meta.url);
  const {UI} = await import('../../js/ui.js');
  const moves = UI.prototype.moveList.call({overlay:()=>({})},ROSTER,()=>{}).innerHTML;
  const rows = [...moves.matchAll(/<tr><td>([^<]+)<\/td><td>([^<]+)<\/td><\/tr>/g)];
  for (const [label,cmd] of [['Light kick','D'],['Low kick','↓ + D'],['Roundhouse Kick','HK'],['Sweep','↓ + HK'],
    ['Tracking strike (catches sidesteps)','Toward + HK while standing']]) {
    assert.deepEqual(rows.filter(row => row[2] === cmd).map(row => row[1]), [label], cmd);
  }
});

test('a standard pad can remap HK to a spare shoulder alias without losing either face action', () => {
  const {input} = bout(); input.setPadPreset('classic'); assert.ok(input.bindHeavyKick('pad',4));
  assert.deepEqual(input.padmap.HK,[4]); assert.deepEqual(input.padmap.D,[0,10]); assert.deepEqual(input.padmap.C,[1,5]);
  assert.ok(input.bindHeavyKick('pad',10)); assert.deepEqual(input.padmap.D,[0,4]); store.clear();
});

test('human HK reaches Training and down survives a tap and release entirely during hitstop', () => {
  for (const side of [1,2]) for (const device of ['keys','pad']) {
    const {input,pads,m,a,tick} = bout(ROSTER[0],side,1,4); const km = DEFAULT_KEYS[side];
    m.opts.training=true; m.train={hist:[],t:0}; m.hitstop=2;
    const pad={id:'Standard',index:1,buttons:[],axes:[]}; pads.push(pad); input.padOwner[1]=side;
    if (device==='keys') {input.keys.add(km.HK[0]); input.keys.add(km.down[0]);}
    else {pad.buttons[13]={pressed:true}; pad.buttons[1]={pressed:true};}
    tick(); input.keys.clear(); pad.buttons=[]; tick(); assert.ok(a.free); tick(); assert.equal(a.move?.name,'sweep');
    if (side===1) {assert.ok(m.train.hist.some(e => e.tok==='↓ HK')); assert.equal(m.train.info.name,'sweep');}
    for (let i=0;i<60;i++) tick(); assert.ok(a.free);
  }
});
test('existing weapon heavies, jump kick, throw, evade, roster specials and Rage chord retain priority', () => {
  for (const [btn,down,air,x,name] of [['C',false,false,0,'heavy'],['C',true,false,0,'crHeavy'],['D',false,true,0,'jKick'],['C',false,false,1,'throw']]) {
    const {a,b}=bout(); if(air){a.state='jump'; a.y=.8;} a.update({x,btn,down},b); assert.equal(a.move.name,name);
  }
  const {a,b} = bout(); a.update({x:0,btn:'HK',evade:true},b); assert.equal(a.state,'dodge');
  for (const def of ROSTER) for (const sp of def.specials) {
    const {a,b}=bout(def); a.update({x:0,btn:sp.btn==='S'?'A':'D',motion:sp.input,strength:0},b); assert.equal(a.move.def,sp);
  }
  const reader = new CommandReader(), chord=reader.read({C:true,D:true},{C:true,D:true,HK:true},1);
  assert.equal(chord.btn,'C'); assert.equal(chord.superReq,true);
  const close=bout(); close.a.update({...chord,x:1},close.b); assert.equal(close.a.move.name,'throw');
  const rage=bout(); rage.a.rageT=300; rage.a.update(chord,rage.b); assert.ok(rage.a.move.super);
});
test('a light strike can punish a whiffed heavy kick or sweep before the attacker can block', () => {
  for (const def of ROSTER) for (const side of [1,2]) for (const facing of [-1,1]) for (const down of [false,true]) {
    const {m,a,b} = bout(def,side,facing,4); a.update({btn:'HK',down,x:0},b);
    const lastActive = a.move.startup+a.move.active;
    while (a.mf < lastActive) {a.update(neutral,b); m.resolveHits();}
    assert.equal(b.hp,b.maxHp); b.x=a.x+.64*facing; b.update({btn:'A',x:0},a);
    for (let i=0;i<=b.move.startup;i++) {a.update({x:-1,down:true},b); b.update(neutral,a); m.resolveHits();}
    assert.equal(a.state,'hitstun'); assert.ok(a.hp<a.maxHp); assert.equal(b.hp,b.maxHp);
  }
});

test('an old pad layout with L3 occupied can claim an alternate without displacing its primary action', () => {
  const old={...CLASSIC_PAD,evade:[6,10]}; delete old.HK; store.set('rs_pad',JSON.stringify(old));
  try {
    const {input}=bout(); assert.deepEqual(input.padmap.HK,[]); assert.ok(input.bindHeavyKick('pad',4));
    assert.deepEqual(input.padmap.HK,[4]); assert.deepEqual(input.padmap.D,[0]); assert.deepEqual(input.padmap.evade,[6,10]);
  } finally {store.clear();}
});
