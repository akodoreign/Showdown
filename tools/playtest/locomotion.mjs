import assert from 'node:assert/strict';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const def = ROSTER.find(f => f.id === 'natsuko');
const game = { time: 0, fx: { dust() {} } };
const transition = (from, to, phase) => ({ from, to, phase });

for (const side of [1, 2]) {
  const fighter = new Fighter(def, side, game);
  const opponent = new Fighter(def, 3 - side, game);
  for (const direction of [1, -1]) {
    fighter.reset(0);
    fighter.toNeutral();
    const motion = new AtlasMotion();
    fighter.update({ x: 0, dash: direction }, opponent);
    const poses = [];
    while (fighter.state === (direction === 1 ? 'dash' : 'backstep')) {
      const sample = () => ({
        frame: motion.sample(fighter, transition, 40), roll: motion.roll, stretch: motion.sy,
        grounded: fighter.grounded,
      });
      const pose = sample();
      assert.deepEqual(sample(), pose, 're-rendering the same tick must not advance the pose');
      poses.push(pose);
      assert.ok(poses.length < 60, 'movement did not return to neutral');
      fighter.update({ x: 0 }, opponent);
    }
    assert.equal(fighter.free, true);
    assert.ok(fighter.x * fighter.facing * direction > 0);
    if (direction === 1) {
      assert.ok(new Set(poses.map(p => p.frame)).size > 5);
      assert.ok(poses.some((p, i) => p.roll < -.15 && poses.slice(i + 1).some(q => q.roll > .05)));
      assert.equal(poses.at(-1).roll, 0);
    } else {
      assert.ok(poses.some(p => !p.grounded && p.frame.to === 'jump' && p.frame.phase > .9));
      const landed = poses.at(-1);
      assert.ok(landed.grounded && landed.frame.to === 'crouch' && landed.frame.phase > .5);
      const recovery = motion.sample(fighter, transition, 40);
      assert.ok(recovery.to === 'crouch' && recovery.phase < landed.frame.phase);
    }
  }
}
