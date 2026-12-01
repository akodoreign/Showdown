import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const transition = (from, to, phase) => phase === 0 ? from : phase === 1 ? to : { from, to, phase };

for (const def of ROSTER.filter(f => f.specials.some(s => s.type === 'counter'))) {
  const special = def.specials.find(s => s.type === 'counter');
  const { frames } = JSON.parse(readFileSync(new URL(`../../assets/sprites3d/${def.id}/meta.json`, import.meta.url)));
  const f = new Fighter(def, 1, { audio: { voice() {}, sfx() {} } });
  const motion = new AtlasMotion();
  const sample = () => ({
    key: motion.sample(f, transition, undefined, pose => !!frames[pose]),
    roll: motion.roll, stretch: motion.sy,
  });
  f.startSpecial(special, 0, false);
  const stance = f.move, [wind, brace] = stance.frames;
  const strike = `${special.counterAnim}_s`;
  const impactKey = def.id === 'natsuko' && !frames[strike] ? 'heavy_s' : strike;
  for (const pose of [wind, brace, impactKey]) assert.ok(frames[pose], `${def.id} is missing ${pose}`);
  const [opens, closes] = stance.counter;
  const poses = [];
  while (f.move) {
    poses[f.mf] = sample();
    assert.equal(f.countering, f.mf >= opens && f.mf <= closes);
    f.runMove({});
  }
  assert.equal(poses[0].key, 'idle');
  assert.equal(poses[opens].key, wind);
  assert.equal(poses[closes].key, brace);
  assert.ok(poses[closes + 2].key.phase < 1);
  assert.equal(poses.at(-1).key, 'idle');

  // Match.counterStrike replaces the stance with this already-connected move.
  f.startSpecial(special, 0, false);
  f.move = { ...f.move, counter: null, frames: [`${special.counterAnim}_w`, strike],
    startup: 2, active: 4, recovery: 16, total: 22, dmg: 0 };
  f.mf = 3;
  const impact = sample();
  assert.equal(impact.key, impactKey);
  for (let frame = 0; frame < 18; frame++) assert.deepEqual(sample(), impact);
  const recovery = [];
  while (f.move) {
    recovery.push(sample());
    f.runMove({});
  }
  assert.ok(recovery.some(p => p.stretch < .96 && p.roll > impact.roll));
  assert.deepEqual(recovery.at(-1), { key: 'idle', roll: 0, stretch: 1 });
}
