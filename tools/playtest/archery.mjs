import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const def = ROSTER.find(f => f.id === 'tamotsu');
const move = def.specials.find(s => s.proj?.kind === 'arrow');
const meta = JSON.parse(readFileSync(new URL('../../assets/sprites3d/tamotsu/meta.json', import.meta.url)));
for (const side of [1, 2]) {
  const shots = [];
  const f = new Fighter(def, side, { audio: { voice() {}, sfx() {} },
    spawnProjectile(owner, p) { shots.push([owner.mf, p.kind]); } });
  const motion = new AtlasMotion();
  f.startSpecial(move, 0, false);
  while (f.move) {
    const key = motion.sample(f);
    assert.ok(meta.frames[key] && meta.basePages[meta.frames[key][0]]);
    if (f.mf < move.startup) {
      assert.match(key, /^bow_draw~/);
      assert.equal(shots.length, 0);
      if (f.mf === move.startup - 1) assert.equal(key, 'bow_draw~8');
    } else {
      assert.match(key, /^bow_loose~/);
      assert.deepEqual(shots, [[move.startup, 'arrow']]);
    }
    f.runMove({});
  }
}
