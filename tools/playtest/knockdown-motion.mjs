import assert from 'node:assert/strict';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const transition = (from, to, phase) => phase === 0 ? from : phase === 1 ? to : { from, to, phase };
const game = { audio: { voice() {}, sfx() {} }, fx: { dust() {} } };

for (const [side, height, ko] of [[1, 0, false], [2, .65, false], [2, 0, true]]) {
  const f = new Fighter(ROSTER[0], side, game);
  const opponent = new Fighter(ROSTER[1], 3 - side, game);
  const motion = new AtlasMotion();
  f.state = 'knockdown';
  f.y = height;
  f.vy = 5 / 60;
  if (ko) f.hp = 0;
  const sample = () => ({
    key: motion.sample(f, transition), roll: motion.roll, stretch: motion.sy, floor: motion.floor,
  });
  const initial = sample();
  assert.equal(initial.key, 'hit');
  assert.deepEqual(sample(), initial);
  const fall = [];
  while (f.state === 'knockdown') {
    fall.push(sample());
    assert.ok(fall.length < 60);
    f.update({}, opponent);
  }
  assert.ok(fall.some(p => p.stretch < .94 && p.key.to === 'jump'));
  const impact = sample();
  assert.equal(impact.key, 'hit');
  assert.ok(Math.abs(impact.roll - fall.at(-1).roll) < .001);
  assert.ok(Math.abs(impact.stretch - fall.at(-1).stretch) < .001);
  if (ko) {
    for (let i = 0; i < 80; i++) f.update({}, opponent);
    assert.equal(f.state, 'ko');
    assert.deepEqual(sample(), impact);
    continue;
  }
  for (let i = 0; i < 37; i++) f.update({}, opponent);
  assert.equal(f.state, 'getup');
  assert.deepEqual(sample(), impact);
  const rise = [];
  while (f.state === 'getup') {
    assert.equal(f.hurtbox(), null);
    rise.push(sample());
    f.update({}, opponent);
  }
  assert.equal(rise.length, 23);
  assert.ok(rise[9].roll > 0 && rise[9].roll < impact.roll && rise[9].key.to === 'crouch');
  assert.equal(rise[15].key, 'crouch');
  assert.ok(rise[15].stretch < .9);
  assert.deepEqual(rise[22], { key: 'idle', roll: 0, stretch: 1, floor: 0 });
  assert.equal(f.state, 'idle');
  f.update({ btn: 'A' }, opponent);
  assert.equal(f.move?.name, 'light');
}
