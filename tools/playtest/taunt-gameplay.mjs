// Real input polling, command readers and 60 Hz combat; no browser or fighter assets.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input } from '../../js/input.js';
import { ROSTER } from '../../js/roster.js';

registerHooks({resolve(spec, ctx, next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual=()=>({})', shortCircuit:true};
  if (spec === 'three') return {url:new URL('../../vendor/three.module.js', import.meta.url).href, shortCircuit:true};
  return next(spec, ctx);
}});
const { Match } = await import('../../js/game.js');
globalThis.addEventListener = () => {};
Object.defineProperty(globalThis, 'localStorage', {value:{getItem:() => null}});
const quiet = new Proxy({}, {get:() => () => {}});
const chords = [['KeyJ','KeyK'], ['Numpad1','Numpad2']];
function bout(side=1, opts={}) {
  const input = new Input(), pad = {index:0, id:'Standard', axes:[], buttons:[]};
  input.pads = () => [pad]; input.padOwner[0] = side;
  const m = new Match({p1:ROSTER[0], p2:ROSTER[0], timer:0, ...opts},
    {input, audio:quiet, fx:quiet, hud:quiet, scene:quiet, visuals:{views:[{},{}]}});
  m.render = () => {}; m.phase = 'fight'; m.f.forEach(f => f.toNeutral());
  const f = m.f[side-1], o = m.f[2-side];
  const tick = (n=1) => { while (n--) { input.poll(); m.step(); } };
  const keys = (...codes) => { input.keys = new Set(codes); tick(); };
  const buttons = (...ids) => { pad.buttons = []; for (const i of ids) pad.buttons[i] = {pressed:true}; tick(); };
  return {input, m, f, o, tick, keys, buttons, chord:() => keys(...chords[side-1])};
}

test('fresh Light+Medium starts a grounded taunt through either keyboard or mapped pad', () => {
  for (const side of [1,2]) for (const binding of ['keys','alternate','modern','classic','custom']) {
    const {input, f, keys, buttons, chord} = bout(side);
    if (binding === 'keys') chord();
    else if (binding === 'alternate') {
      input.keymap[side].A = ['KeyV']; input.keymap[side].B = ['KeyN']; keys('KeyV','KeyN');
    } else if (binding === 'custom') {
      input.customPad = {A:[17], B:[18]}; input.applyPadPreset('custom'); buttons(17,18);
    } else { input.applyPadPreset(binding); buttons(2,3); }
    assert.equal(f.state,'taunt', `P${side} ${binding}`); assert.equal(f.sf,0);
    assert.equal(f.move,null); assert.equal(f.rage,0);
  }
});

test('60 unfrozen ticks: no attack, guard or movement; one +15 payout, next tick actionable', () => {
  const {m, f, o, tick, keys, chord} = bout();
  f.rage = 24; f.vx = .1;
  const [x,z] = [f.x,f.z]; chord();
  m.hitstop = 5; tick(5); assert.equal(f.sf,0);
  m.freeze = 3; tick(3); assert.equal(f.sf,0);
  for (let i=1; i<59; i++) {
    keys('KeyA','KeyF','KeyW', ...(i%2 ? ['KeyL','KeyI'] : []));
    assert.equal(f.state,'taunt'); assert.equal(f.sf,i); assert.equal(f.free,false);
    assert.equal(f.isActive(),false); assert.equal(f.blocking('mid'),false);
    assert.ok(f.hurtbox()); assert.equal(f.invuln,0); assert.ok(f.grounded);
    assert.deepEqual([f.x,f.z,f.rage,o.hp],[x,z,24,o.maxHp]);
  }
  keys('KeyH'); assert.equal(f.state,'idle'); assert.equal(f.rage,39);
  tick(70); assert.equal(f.state,'idle'); assert.equal(f.rage,39,'no late buffered move or repeat payout');
  const next = bout(); next.chord(); next.tick(59); next.keys('KeyL');
  assert.equal(next.f.move?.name,'heavy','tick 61 accepts a fresh attack');
});

test('payout caps the gauge and activates standard Rage once; an active timer is never extended', () => {
  for (const [start, timer, end, endTimer] of [[84,0,99,0],[85,0,100,600],[97,0,100,600],[100,73,100,13]]) {
    const {m, f, chord, tick} = bout(2), cues = [];
    m.audio = {sfx:(...args) => cues.push(args), voice:(...args) => cues.push(args)};
    m.input.rumble = (...args) => cues.push(args);
    m.hud = {popup:(...args) => cues.push(args)};
    f.rage = start; f.rageT = timer; chord(); tick(59);
    assert.deepEqual([f.rage,f.rageT],[end,endTimer]);
    assert.deepEqual(cues, endTimer === 600 ? [[2,'怒り RAGE',0xff3020],['rage'],[f.def.id,'rage',2],[2,.9,400]] : []);
    if (endTimer === 600) { tick(); assert.equal(f.rageT,599); }
  }
});

test('time out on the last tick cancels payout, and a held intro chord never enters combat', () => {
  const {m, f, chord, tick} = bout(1,{timer:1}); f.rage = 19;
  chord(); tick(58); assert.equal(f.state,'taunt'); assert.equal(f.sf,58);
  tick(); assert.equal(m.phase,'ko'); tick(5); assert.equal(f.rage,19); assert.notEqual(f.state,'taunt');
  const intro = bout(); intro.m.startRound(); intro.chord(); intro.tick(intro.m.fightFrame);
  assert.equal(intro.m.phase,'fight'); assert.equal(intro.f.state,'idle'); assert.equal(intro.f.rage,0);
});

test('last-tick melee and delayed pillars punish either slot through back, even with armor', () => {
  for (const side of [1,2]) for (const armor of [false,true]) for (const hit of ['light','pillar','grasp']) {
    const {m,f,o,chord,tick,keys} = bout(side);
    f.x = 0; o.x = .7*f.facing;
    chord(); tick(58);
    if (armor) f.buffs.armor = {t:3,mag:.5};
    if (hit === 'pillar') m.spawnPillar(o,{delay:1, id:'test-pillar', dmg:60});
    else { o.startNormal(hit === 'grasp' ? 'throw' : 'light'); o.mf = o.move.startup; }
    keys(side === 1 ? 'KeyA' : 'ArrowRight');
    if (hit === 'grasp') { assert.equal(f.state,'grasped'); assert.equal(f.rage,0); }
    else {
      assert.ok(f.hp < f.maxHp); assert.notEqual(f.state,'blockstun');
      assert.ok(Math.abs(f.rage - (f.maxHp-f.hp)*.3) < 1e-8, `${hit}: damage meter only`);
      assert.notEqual(f.state,'taunt');
    }
    const meter = f.rage; tick(80); assert.equal(f.rage,meter);
  }
});

test('damaging shout on the final tick interrupts even an armored taunter', () => {
  const attacker = ROSTER.find(d => d.specials.some(s => s.id === 'soulroar'));
  const {f,o,chord,tick} = bout(1,{p2:attacker});
  f.x=0; o.x=.8; chord(); tick(58); f.buffs.armor={t:2,mag:.5};
  o.startSpecial(attacker.specials.find(s => s.id === 'soulroar'),0,false);
  o.mf = o.move.startup - 1; tick();
  assert.ok(f.hp < f.maxHp); assert.equal(f.rage,0); assert.equal(f.state,'stunned');
});

test('Training history identifies the chord; held, staggered, directional and busy inputs do not taunt', () => {
  const training = bout(1,{training:true}); training.chord(); training.tick(120);
  assert.equal(training.f.rage,15,'holding both cannot retrigger');
  assert.ok(training.m.train.hist.some(entry => entry.tok.includes('A+B')));
  training.keys(); training.chord(); training.tick(59); assert.equal(training.f.rage,30);
  for (const first of chords[0]) {
    const b = bout(); b.keys(first); b.tick(50); b.chord();
    assert.equal(b.f.move?.name, first === 'KeyJ' ? 'medium' : 'light');
  }
  for (const direction of ['KeyW','KeyS','KeyA','KeyD','KeyF','KeyR']) {
    const b = bout(); b.keys(direction,...chords[0]);
    assert.equal(b.f.move?.name,direction === 'KeyS' ? 'crMedium' : 'medium');
  }
  for (const setup of [b => b.keys('KeyW'), b => b.keys('KeyL'), b => { b.f.state='hitstun'; b.f.stun=3; }]) {
    const b = bout(); setup(b); b.chord(); assert.notEqual(b.f.state,'taunt'); b.tick(100);
    assert.equal(b.f.rage,0); assert.equal(b.f.state,'idle','busy chord never buffers a taunt');
  }
});

test('no protected opening: an overlapping hit beats the entry chord even with residual immunity or evade', () => {
  for (const defense of ['immunity','evade']) {
    const {f,o,chord,tick} = bout(); f.x=0; o.x=.7;
    if (defense === 'immunity') f.invuln=3; else f.buffs.evade={t:2,mag:1};
    o.startNormal('light'); o.mf=o.move.startup; chord();
    assert.equal(f.state,'hitstun',defense); assert.ok(f.hp < f.maxHp);
    const damageMeter = f.rage; tick(75); assert.equal(f.rage,damageMeter);
  }
});
