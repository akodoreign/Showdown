import assert from 'node:assert/strict';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const transition = (from, to, phase) => phase === 0 ? from : phase === 1 ? to : { from, to, phase };

for (const id of ['pincers', 'niten']) {
  const def = ROSTER.find(f => f.specials.some(s => s.id === id));
  const special = def.specials.find(s => s.id === id);
  const f = new Fighter(def, 1, { audio: { voice() {}, sfx() {} } });
  const motion = new AtlasMotion();
  f.startSpecial(special, 0, false);
  const m = f.move, [wind, strike] = m.frames;
  const first = m.startup + 1, last = first + (m.hits - 1) * m.hitInterval;
  const poses = [];
  const sample = () => ({ key: motion.sample(f, transition), roll: motion.roll, shift: motion.shift });
  while (f.move) {
    const pose = poses[f.mf] = sample();
    assert.deepEqual(sample(), pose);
    f.runMove({});
  }
  for (let tick = first; tick < last; tick += m.hitInterval) {
    assert.equal(poses[tick].key, strike);
    const plant = poses[tick + Math.floor(m.hitInterval / 2)];
    assert.equal(plant.key.to, wind);
    assert.ok(plant.key.phase > .6 && plant.roll > 0 && plant.shift < poses[tick].shift);
  }
  for (let tick = last; tick <= m.startup + m.active; tick++) assert.equal(poses[tick].key, strike);
  assert.equal(poses.at(-1).key, 'idle');

  f.startSpecial(special, 0, false);
  const late = first + Math.floor(m.hitInterval / 2);
  while (f.mf < late) f.runMove({});
  f.hitCount = 1;
  f.lastHitF = late;
  assert.equal(sample().key, strike);
}
