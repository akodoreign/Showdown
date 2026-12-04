// Standard Gamepad API samples -> Input.poll -> Match's command reader -> combat.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { registerHooks } from 'node:module';
import { Input } from '../../js/input.js';
import { ROSTER } from '../../js/roster.js';

registerHooks({ resolve(spec, ctx, next) {
  if (spec === './live-fighter.js') return {url:'data:text/javascript,export const createFighterVisual = () => ({})', shortCircuit:true};
  if (spec === 'three') return {url:new URL('../../vendor/three.module.js', import.meta.url).href, shortCircuit:true};
  return next(spec, ctx);
}});
const { Match } = await import('../../js/game.js');
const quiet = new Proxy({}, {get:() => () => {}});
const store = new Map();
Object.defineProperty(globalThis, 'localStorage', {value:{
  getItem:key => store.get(key) ?? null, setItem:(key,value) => store.set(key,String(value)), removeItem:key => store.delete(key),
}});
globalThis.addEventListener = () => {};
let connected = [];
Object.defineProperty(globalThis, 'navigator', {value:{getGamepads:() => connected}});

// Physical indices are the contract under test; never derive them from the input map.
const layouts = {modern:{A:2, B:3, C:5, D:0, HK:1}, classic:{A:2, B:3, C:1, D:0, HK:10}};
function bout(layout, def=ROSTER[0], side=1, gap=3) {
  store.clear();
  const input = new Input();
  if (layout === 'classic') input.setPadPreset('classic'); // Modern must work without a selection.
  const pad = {id:'Standard Gamepad', mapping:'standard', index:0, connected:true, axes:[0,0,0,0],
    buttons:Array.from({length:17}, () => ({pressed:false, value:0}))};
  connected = [pad]; input.assignPad(pad.index, side);
  const match = new Match({p1:def, p2:def, timer:0}, {input, audio:quiet, fx:quiet, hud:quiet, scene:quiet, visuals:{views:[{},{}]}});
  match.phase = 'fight'; match.render = () => {};
  const a = match.f[side-1], b = match.f[2-side];
  a.x = 0; b.x = gap * a.facing; a.toNeutral(); b.toNeutral(); match.faceEachOther();
  function tick(n=1) { while (n--) { input.poll(); match.step(); } }
  function frame(buttons=[], axes=[0,0,0,0]) {
    pad.axes = axes;
    pad.buttons.forEach((b,i) => { b.pressed = buttons.includes(i); b.value = Number(b.pressed); });
    tick();
  }
  return {a,b,tick,frame};
}

for (const [layout, keys] of Object.entries(layouts)) {
  test(`${layout}: neutral light + medium taunts once on either pad slot`, () => {
    for (const side of [1,2]) {
      const {a,b,frame,tick} = bout(layout, ROSTER[0], side);
      frame([keys.A, keys.B]);
      assert.equal(a.state, 'taunt');
      tick(120); // holding both buttons cannot repeat it
      assert.equal(a.rage, 15);
      assert.equal(a.state, 'idle');
      assert.equal(b.rage, 0);
    }
  });

  test(`${layout}: standing, crouching and airborne basics`, () => {
    const normals = {A:['light','crLight','jLight'], B:['medium','crMedium','jLight'],
      C:['heavy','crHeavy','jHeavy'], D:['kick','crKick','jKick'], HK:['heavyKick','sweep','jKick']};
    for (const [button,names] of Object.entries(normals)) for (const [stance,name] of names.entries()) {
      const {a,b,frame,tick} = bout(layout,ROSTER[0],1,.7);
      if (stance === 2) { frame([12]); assert.ok(a.y > 0); }
      frame(stance === 1 ? [13,keys[button]] : [keys[button]]);
      const tag = `${layout} ${button} -> ${name}`;
      assert.equal(a.move?.name, name, tag);
      tick(a.move.startup + 1);
      assert.ok(b.hp < b.maxHp, `${tag}: hit`);
    }
  });

  test(`${layout}: every roster special starts at the chosen strength on either facing`, () => {
    for (const def of ROSTER) for (const sp of def.specials) for (const side of [1,2]) {
      const buttons = sp.btn === 'S' ? ['A','B','C'] : ['D'];
      for (const button of buttons) {
        const {a,frame} = bout(layout,def,side);
        const forward = side === 1 ? 15 : 14, back = side === 1 ? 14 : 15;
        const directions = {1:[13,back], 2:[13], 3:[13,forward], 4:[back], 5:[], 6:[forward]};
        // Two down taps require a physical release between them.
        const sequence = sp.input === '22' ? '252' : sp.input;
        for (const digit of sequence.slice(0,-1)) frame(directions[digit]);
        frame([...directions[sequence.at(-1)], keys[button]]);
        const tag = `${layout} P${side} ${def.id} ${sp.input}+${button} -> ${sp.id}`;
        assert.equal(a.state, 'attack', tag);
        assert.equal(a.move?.name, sp.id, tag);
        assert.equal(a.move.def, sp, tag);
        assert.equal(a.move.strength, {A:0,B:1,C:2,D:1}[button], tag);
      }
    }
  });

  test(`${layout}: trigger and Heavy+Kick spend Rage on each fighter's super`, () => {
    for (const def of ROSTER) for (const buttons of [[7],[keys.C,keys.D]]) {
      const {a,frame} = bout(layout,def);
      a.rage = 100; a.rageT = 300;
      frame(buttons);
      assert.equal(a.move?.def, def.super, `${def.id} buttons ${buttons}`);
      assert.equal(a.move.super, true);
      assert.equal(a.raging, false); assert.equal(a.rage, 0);
    }
    const uncharged = bout(layout);
    uncharged.frame([7]); assert.equal(uncharged.a.move?.name, 'heavy');
  });

  test(`${layout}: direction + Heavy catches; releasing and pressing Heavy again throws`, () => {
    for (const side of [1,2]) for (const toward of [false,true]) {
      const {a,b,frame,tick} = bout(layout,ROSTER[0],side,.7);
      const facing = a.facing, forward = facing > 0 ? 15 : 14, back = facing > 0 ? 14 : 15;
      frame([forward,keys.C]); assert.equal(a.move?.name, 'throw');
      tick(a.move.startup + 4); // Holding the first press never tosses.
      assert.equal(a.state, 'graspHold'); assert.equal(b.state, 'grasped'); assert.equal(b.hp,b.maxHp);
      frame(); frame([toward ? forward : back,keys.C]);
      assert.equal(b.state, 'knockdown'); assert.ok(b.hp < b.maxHp);
      assert.equal(Math.sign(b.vx), toward ? facing : -facing);
    }
  });

  test(`${layout}: sticks steer walk, dash, backstep, depth dodge and horizontal roll`, () => {
    for (const side of [1,2]) for (const direction of [-1,1]) {
      const walk = bout(layout,ROSTER[0],side), x = direction * walk.a.facing;
      walk.frame([], [x,0,0,0]);
      assert.equal(walk.a.state, 'walk'); assert.equal(Math.sign(walk.a.x), x);
      walk.frame(); walk.frame([], [x,0,0,0]);
      assert.equal(walk.a.state, direction > 0 ? 'dash' : 'backstep');
      const roll = bout(layout,ROSTER[0],side);
      roll.frame([6], [x,0,0,0]); assert.equal(roll.a.state,'roll');
      assert.equal(Math.sign(roll.a.x), x); assert.equal(roll.a.z,0);
      const dodge = bout(layout,ROSTER[0],side);
      dodge.frame([6], [0,0,0,direction]); assert.equal(dodge.a.state,'dodge');
      assert.equal(Math.sign(dodge.a.z), direction); assert.equal(dodge.a.x,0);
    }
  });
}
