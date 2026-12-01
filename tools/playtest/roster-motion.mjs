import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { AtlasMotion } from '../../js/atlas-motion.js';
import { Fighter, NORMALS } from '../../js/fighter.js';
import { ROSTER } from '../../js/roster.js';

const transition = (from, to, phase) => phase === 0 ? from : phase === 1 ? to : { from, to, phase };

for (const def of ROSTER) {
  const previewOnly = def.id === 'rensei';
  const atlas = previewOnly ? `${def.id}/partial` : def.id;
  const meta = JSON.parse(readFileSync(new URL(`../../assets/sprites3d/${atlas}/meta.json`, import.meta.url)));
  const hasPose = key => Object.hasOwn(meta.frames, key);
  if (previewOnly) {
    assert.ok(hasPose('idle'));
    continue;
  }
  const f = new Fighter(def, 1, { audio: { voice() {}, sfx() {} }, superFlash() {} });
  const motion = new AtlasMotion();
  const sample = () => motion.sample(f, transition, meta.nWalk, hasPose, meta.nIdle);
  const assertPose = key => {
    for (const pose of typeof key === 'string' ? [key] : [key.from, key.to]) {
      assert.ok(hasPose(pose), `${def.id} ${f.move?.name ?? f.state} requested missing pose ${pose}`);
    }
  };
  f.toNeutral();
  const idle = sample();
  for (let i = 0; i < 10; i++) assert.equal(sample(), idle);
  const breathing = new Set([idle]);
  for (let tick = 1; tick <= 80; tick++) {
    f.sf = tick;
    const key = sample();
    assertPose(key);
    breathing.add(key);
  }
  assert.equal(breathing.size, meta.nIdle);
  assert.equal(sample(), idle);

  for (const low of [false, true]) {
    f.state = 'blockstun';
    f.sf = 0;
    f.stun = 3;
    f.crouchGuard = low;
    const brace = low ? 'cblock' : 'block';
    assert.equal(sample(), brace, 'Even a short block must show closed guard during impact freeze');
    assert.equal(sample(), brace);
    f.stun--;
    f.sf++;
    const release = sample();
    assertPose(release);
    assert.equal(release.from, brace);
  }

  const assertSequence = () => {
    for (f.mf = 0; f.mf < f.move.total; f.mf++) assertPose(sample());
  };
  for (const name of Object.keys(NORMALS)) {
    const air = NORMALS[name].air;
    f.y = air ? 1 : 0;
    f.startNormal(name);
    assertSequence();
  }
  f.y = 0;
  for (const special of def.specials.concat(def.super ?? [])) {
    f.startSpecial(special, 0, special === def.super);
    assertSequence();
    if (special === def.super && special.type === 'rush') {
      f.mf = f.move.startup + 1;
      const named = [special.anim + '_w', special.anim + '_s'];
      assert.equal(sample(), named.every(hasPose) ? named[1] : 'super_s');
    }
  }
}
