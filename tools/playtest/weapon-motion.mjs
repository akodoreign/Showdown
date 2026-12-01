import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const transition = (from, to, phase) => phase === 0 ? from : phase === 1 ? to : { from, to, phase };
const impacts = new Map();
for (const id of ['tamotsu', 'yosai', 'haruki', 'natsuko', 'sachiko', 'mitsue']) {
  const def = ROSTER.find(f => f.id === id);
  const { frames } = JSON.parse(readFileSync(new URL(`../../assets/sprites3d/${id}/meta.json`, import.meta.url)));
  const f = new Fighter(def, 1, { audio: { voice() {}, sfx() {} } });
  const motion = new AtlasMotion();
  for (const name of ['light', 'medium', 'heavy', 'crLight']) {
    f.startNormal(name);
    const m = f.move, [wind, strike] = m.frames;
    const poses = [];
    while (f.move) {
      const key = motion.sample(f, transition);
      assert.ok(typeof key === 'string' ? frames[key] : frames[key.from] && frames[key.to],
        `${id} ${name} requested art missing from its own atlas`);
      poses[f.mf] = { key, shift: motion.shift, roll: motion.roll, stretch: motion.sy };
      assert.equal(f.isActive(), f.mf > m.startup && f.mf <= m.startup + m.active);
      f.runMove({});
    }
    const contact = poses[m.startup + 1];
    assert.equal(contact.key, strike);
    assert.ok(poses.slice(0, m.startup + 1).some(p => p.shift < 0));
    if (wind !== strike) assert.ok(poses.slice(1, m.startup).some(p => p.key === wind));
    const end = poses[m.startup + m.active];
    assert.equal(end.key, strike);
    assert.ok(end.shift < contact.shift && end.stretch < contact.stretch);
    assert.equal(poses.at(-1).key, m.crouch ? 'crouch' : 'idle');
    if (name === 'heavy') impacts.set(id, contact);
  }
}
assert.ok(impacts.get('tamotsu').shift > impacts.get('yosai').shift);
assert.equal(impacts.get('tamotsu').shift, impacts.get('haruki').shift);
assert.ok(impacts.get('natsuko').shift > impacts.get('tamotsu').shift);
assert.ok(impacts.get('sachiko').roll < impacts.get('mitsue').roll);
