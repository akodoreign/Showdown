// No browser, assets or renderer: real polling, commands, fighters and Match combat.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input, CommandReader, DEFAULT_KEYS, DEFAULT_PAD } from '../../js/input.js';
import { Fighter, STAGE_HALF, STAGE_DEPTH } from '../../js/fighter.js';
import { EVADE } from '../../js/evasion.js';
import { ROSTER } from '../../js/roster.js';

registerHooks({resolve(spec, ctx, next) {
  return spec === 'three' ? {url: new URL('../../vendor/three.module.js', import.meta.url).href, shortCircuit: true} : next(spec, ctx);
}});
const { Match } = await import('../../js/game.js');
const quiet = new Proxy({}, {get: () => () => {}});
function hardware() {
  const input = new Input(), pads = [];
  input.pads = () => pads;
  return {input, pads};
}
Object.defineProperty(globalThis, 'localStorage', {value: {getItem: () => null}});
globalThis.addEventListener = () => {}; // Input also accepts real code strings via its held-key set.
function bout(def = ROSTER[0]) {
  const {input, pads} = hardware();
  const m = Object.assign(Object.create(Match.prototype), {input, fx: quiet, hud: quiet, audio: quiet,
    render() {}, sprites: [{},{}], projectiles: [], pillars: [], opts: {timer: 0}, ai: [null, null],
    readers: [new CommandReader(), new CommandReader()], phase: 'fight', pf: 0, time: 0, hitstop: 0, combo: [0,0]});
  m.f = [1,2].map(side => new Fighter(def, side, m));
  m.f.forEach(f => f.toNeutral());
  return {m, input, pads, tick() { input.poll(); m.step(); }};
}
test('Evade reaches each human command reader on the press edge only, including legacy saved layouts', () => {
  const {input, pads, m} = bout();
  // Ignore settings on the workstation and emulate pre-Evade bindings.
  input.keymap = structuredClone(DEFAULT_KEYS); input.padmap = structuredClone(DEFAULT_PAD);
  for (const side of [1,2]) delete input.keymap[side].evade;
  delete input.padmap.evade;
  for (const [side, key] of [[1,'KeyI'], [2,'Numpad4']]) {
    const edges = () => { input.poll(); return m.readHumans().map(it => !!it.evade); };
    const expected = [side === 1, side === 2];
    input.keys.add(key); assert.deepEqual(edges(), expected, `P${side} ${key}`);
    assert.deepEqual(edges(), [false,false]); input.keys.clear(); edges();
    const pad = {index: 3, id: 'Standard', axes: [], buttons: []};
    input.padOwner[3] = side; pads.push(pad); pad.buttons[6] = {pressed:true};
    assert.deepEqual(edges(), expected, `P${side} LT`); assert.deepEqual(edges(), [false,false]);
    pads.pop(); edges();
  }
});

test('all fighters on either side and facing: depth wins, neutral steps near, roll is facing-relative', () => {
  for (const def of ROSTER) for (const side of [1,2]) for (const facing of [-1,1]) {
    const {m} = bout(def), f = m.f[side-1], o = m.f[2-side];
    for (const [x,depth,state,dir] of [[0,0,'dodge',1],[1,-.5,'dodge',-1],[-1,.5,'dodge',1],[1,0,'roll',1],[-1,0,'roll',-1]]) {
      f.reset(0); f.toNeutral(); f.facing = facing;
      f.update({x,depth,evade:true},o);
      assert.equal(f.state,state,`${def.id} P${side}, facing ${facing}: ${x}/${depth}`);
      assert.equal(f.evadeDir,dir); assert.equal(f.sf,0);
      const timing = EVADE[state]; assert.ok(Number.isInteger(timing.frames));
      for (let sf = 0; sf < timing.frames; sf++) {
        assert.equal(f.sf,sf); assert.equal(f.state,state); assert.equal(f.free,false);
        assert.equal(f.invuln > 0, sf >= timing.invulnStart && sf < timing.invulnEnd);
        assert.equal(f.blocking('mid'), false);
        f.update({x:-dir,depth:-dir,up:true,btn: 'A'},o);
      }
      assert.equal(f.state,'attack','first actionable tick accepts attack');
      const axis = state === 'roll' ? f.x * facing : f.z;
      assert.ok(Math.abs(axis - dir * timing.distance) < 1e-8, `wrong ${state} travel: ${axis}`);
      assert.equal(state === 'roll' ? f.z : f.x,0);
    }
  }
});

const neutral = {x: 0};
function arrange(m, defenderSide, facing) {
  const d = m.f[defenderSide-1], a = m.f[2-defenderSide];
  d.x = 0; a.x = .65 * facing; d.facing = facing; a.facing = -facing;
  return {a,d};
}
function onFrame(d,a,state,sf) {
  d.update({x:state === 'roll' ? -1 : 0,evade:true},a);
  while (d.sf < sf) d.update(neutral,a);
  a.x = d.x + .65 * d.facing; a.z = d.z; // Actual attack boxes overlap, even after movement.
}
test('overlapping active strikes miss only during i-frames and can punish on the next active tick', () => {
  for (const def of ROSTER) for (const side of [1,2]) for (const facing of [-1,1]) for (const state of ['dodge','roll']) {
    const timing = EVADE[state];
    for (const sf of [0,timing.invulnStart,timing.invulnEnd-1,timing.invulnEnd,timing.frames-1]) {
      const {m} = bout(def), {a,d} = arrange(m,side,facing);
      onFrame(d,a,state,sf);
      a.startNormal('light'); a.mf = a.move.startup + 1;
      m.resolveHits();
      const immune = sf >= timing.invulnStart && sf < timing.invulnEnd;
      assert.equal(d.state,immune ? state : 'hitstun',`${def.id} P${side} ${state}@${sf}`);
      assert.equal(d.hp === d.maxHp,immune); assert.equal(a.hitCount,immune ? 0 : 1);
      if (sf === timing.invulnEnd-1) {
        a.update(neutral,d); d.update(neutral,a); m.resolveHits();
        assert.equal(d.state,'hitstun','still-active strike must catch recovery');
      }
    }
  }
});
test('hitstop preserves a tapped Evade and its direction, and freezes the move clock and travel', () => {
  const {m,input,tick} = bout(), f = m.f[0];
  m.hitstop = 3; input.keys.add('KeyI'); input.keys.add('KeyA'); tick();
  input.keys.clear(); tick(); tick(); assert.equal(f.state,'idle');
  tick(); assert.equal(f.state,'roll'); assert.equal(f.evadeDir,-1);
  for (let i=0;i<EVADE.roll.invulnStart;i++) tick();
  const snap = () => [f.state,f.sf,f.invuln,f.x,f.z]; const frozen = snap();
  m.hitstop = 3; for(let i=0;i<3;i++) { tick(); assert.deepEqual(snap(),frozen); }
  tick(); assert.equal(f.sf,frozen[1]+1);
});

test('grab and shout resolve against this tick’s vulnerability for both players', () => {
  for (const type of ['grab','shout']) for (const side of [1,2]) for (const state of ['dodge','roll']) {
    const def = ROSTER.find(d => d.specials.some(s => s.type === type && s.dmg)), sp = def.specials.find(s => s.type === type && s.dmg);
    for (const sf of [EVADE[state].invulnStart,EVADE[state].invulnEnd]) {
      const {m,tick} = bout(def), {a,d} = arrange(m,side,1);
      onFrame(d,a,state,sf-1); a.startSpecial(sp,0,false); a.mf = a.move.startup-1;
      tick();
      assert.equal(d.hp === d.maxHp,sf === EVADE[state].invulnStart,`P${side} ${state}@${sf} vs ${sp.name}`);
    }
  }
});
test('ordinary double taps, held Evade, locked states and all four stage rails', () => {
  for (const side of [1,2]) for (const facing of [-1,1]) for (const dir of [-1,1]) {
    const {m,input,tick} = bout(), f = m.f[side-1], o = m.f[2-side];
    const towardKey = DEFAULT_KEYS[side][dir*facing > 0 ? 'right':'left'][0];
    const hold = key => input.keys.add(key), release = key => input.keys.delete(key);
    arrange(m,side,facing); hold(towardKey); tick(); release(towardKey); tick(); hold(towardKey); tick();
    assert.equal(f.state,dir > 0 ? 'dash' : 'backstep');
    input.keys.clear(); tick(); f.reset(0); f.toNeutral(); f.facing = facing;
    hold(DEFAULT_KEYS[side].evade[0]); tick(); assert.equal(f.state,'dodge');
    for(let i=0; i<EVADE.dodge.frames*2;i++) tick(); assert.equal(f.state,'idle');
    assert.ok(Math.abs(f.z-EVADE.dodge.distance)<1e-8);
    for(const state of ['dodge','roll']) {
      f.reset(dir*facing*(STAGE_HALF-.01)); f.z=dir*(STAGE_DEPTH-.01); f.facing = facing; f.toNeutral();
      f.update({x: dir,depth:state === 'dodge' ? dir : 0,evade:true},o);
      for(let i=1;i<EVADE[state].frames;i++) f.update(neutral,o);
      assert.equal(state === 'roll' ? f.x : f.z,state === 'roll' ? dir*facing*STAGE_HALF : dir*STAGE_DEPTH);
    }
    for(const state of ['hitstun','blockstun','knockdown','getup','jump','attack','dash','backstep','intro','win','ko']) {
      f.reset(0); f.toNeutral(); f.startNormal('light'); f.state=state; f.stun=8;
      if(state === 'jump') f.y=.8;
      f.update({x:0,evade:true},o); assert.notEqual(f.state,'dodge',state);
    }
  }
});

test('Controls and the universal move list explain both choices; Training records the Evade edge', async () => {
  globalThis.location = new URL('../../index.html', import.meta.url);
  const {UI} = await import('../../js/ui.js');
  const {m,input,pads,tick} = bout();
  const shell = {overlay: () => ({querySelectorAll: () => []})};
  pads.push({index:5,id:'DualSense',axes:[],buttons:[]});
  const help = UI.prototype.controls.call(shell,input).innerHTML;
  for (const text of ['Evade I','Evade Num 4','Evade L2','dodge','roll']) assert.ok(help.includes(text),text);
  const moves = UI.prototype.moveList.call(shell,[ROSTER[0]],()=>{}).innerHTML;
  assert.match(moves,/Dodge/); assert.match(moves,/Roll/);
  m.opts.training = true; m.train = {hist:[],t:0};
  input.keys.add('KeyR'); input.keys.add('KeyI'); tick(); tick();
  assert.ok(m.train.hist.some(entry => entry.tok.includes('Evade')));
  assert.equal(m.f[0].state,'dodge'); assert.equal(m.f[0].evadeDir,-1);
});
test('projectiles pass through i-frames without spending a hit and can catch recovery', () => {
  for(const side of [1,2]) for(const state of ['dodge','roll']) {
    const {m} = bout(), {a,d} = arrange(m,side,1);
    onFrame(d,a,state,EVADE[state].invulnEnd-1);
    m.scene = quiet; m.sprites[a.side-1].projectile = () => ({position: quiet, scale: {}, userData: {}});
    m.spawnProjectile(a,{kind:'arrow',speed:0,size:.4,dmg:30},0,false,false);
    const p = m.projectiles[0]; p.x=d.x; p.z=d.z;
    m.updateProjectiles(); assert.equal(p.hitCount,0); assert.equal(m.projectiles.length,1);
    d.update(neutral,a); m.updateProjectiles();
    assert.equal(d.state,'hitstun'); assert.equal(m.projectiles.length,0);
  }
});

test('LT combines with either stick, ignores depth drift, and re-arms only after release', () => {
  for (const side of [1,2]) for (const facing of [-1,1]) {
    const {m,input,pads,tick} = bout(), {d} = arrange(m,side,facing);
    const pad = {index: 2, id: 'Standard', axes: [facing,0,0,.1], buttons: []};
    input.padOwner[2] = side; pads.push(pad); pad.buttons[6] = {pressed: true};
    tick(); assert.equal(d.state,'roll'); assert.equal(d.evadeDir,1);
    pad.axes = [0,0,0,0];
    for(let sf=1;sf<EVADE.roll.frames+3;sf++) tick(); assert.equal(d.state,'idle');
    pad.buttons[6].pressed=false; tick(); pad.buttons[6].pressed=true; pad.axes=[-facing,0,0,-.8];
    tick(); assert.equal(d.state,'dodge'); assert.equal(d.evadeDir,-1);
  }
});
