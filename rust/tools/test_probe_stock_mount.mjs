import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { legacyView } from './probe_stock_mount.mjs';

const path = fileURLToPath(new URL('./probe_stock_mount.mjs', import.meta.url));
const archive = process.env.STOCK_PROBE_ARCHIVE;
const revision = process.env.STOCK_PROBE_REVISION;
function run(bridge = false, source = archive, pin = revision) {
  const result = spawnSync(process.execPath, [path, source, pin, ...(bridge ? ['--legacy-names'] : [])], {
    encoding: 'utf8', maxBuffer: 1024 * 1024,
  });
  assert(result.stdout, result.stderr);
  return { exit: result.status, report: JSON.parse(result.stdout) };
}

const here = fileURLToPath(new URL('.', import.meta.url));
test('absent archive receipt fails with the exact missing path', () => {
  const { exit, report } = run(true, here, 'a'.repeat(40));
  assert.equal(exit, 2);
  assert.deepEqual(report.fighters, []);
  assert.deepEqual(report.missing, ['art/True3d/roster-receipt.json']);
  assert.match(report.fatal, /ENOENT/);
});

const rightArm = { authored: 'mixamorig:RightArm', runtime: 'mixamorigRightArm', legacy: 'RightArm' };
const head = { authored: 'mixamorig:Head', runtime: 'mixamorigHead', legacy: 'Head' };
function loadedRig(names, extras = []) {
  const joints = names.map(name => ({ name }));
  const skin = { name: 'Body_Base', isSkinnedMesh: true, skeleton: { bones: joints } };
  const nodes = [skin, ...joints, ...extras];
  const body = { getObjectByName: name => nodes.find(n => n.name === name), traverse: fn => nodes.forEach(fn) };
  return { view: { body, rigidArmor: {}, armorBone: rightArm.authored }, joints };
}

test('legacy name plan is atomic on collisions and missing armor sockets', () => {
  const names = [rightArm, head];
  const runtime = names.map(n => n.runtime);
  const { view, joints } = loadedRig(runtime, [{ name: 'Head' }]);
  assert.throws(() => legacyView(view, names), /ambiguous diagnostic joint: Head/);
  assert.deepEqual(joints.map(n => n.name), runtime);
  const clean = loadedRig(runtime);
  assert.throws(() => legacyView({ ...clean.view, armorBone: 'Missing' }, names), /no verified joint/);
  assert.deepEqual(clean.joints.map(n => n.name), runtime);
  const adapted = legacyView(clean.view, names);
  assert.equal(adapted.body, clean.view.body);
  assert.equal(adapted.rigidArmor, clean.view.rigidArmor);
  assert.equal(adapted.armorBone, 'RightArm');
  assert.equal(clean.view.armorBone, 'mixamorig:RightArm');
});

test('stock mount fails, only the name bridge opens both slots, and the real local hash guard remains red',
  { skip: !archive || !revision }, () => {
    const control = run();
    const bridge = run(true);
    assert.equal(control.exit, 2);
    assert.equal(bridge.exit, 0);
    assert.equal(control.report.mode, 'stock');
    assert.equal(bridge.report.mode, 'diagnostic-legacy-names');
    assert.equal(bridge.report.oracle, false);
    assert.equal(control.report.oracle, false);
    for (const { report } of [control, bridge]) {
      assert.equal(report.fighters.length, 15);
      assert.equal(new Set(report.fighters.map(x => x.fighter)).size, 15);
      assert.deepEqual(report.missing, []);
      assert.equal(report.revision, revision);
      assert.equal(Object.hasOwn(report, 'cases'), false);
    }
    for (const [i, a] of control.report.fighters.entries()) {
      const b = bridge.report.fighters[i];
      assert.equal(a.fighter, b.fighter);
      assert.equal(a.source, b.source);
      assert.equal(a.bodySha256, b.bodySha256);
      assert.equal(a.status, 'mount-error');
      assert.equal(b.status, 'mounted', b.error);
      assert.deepEqual(a.jointNames, b.jointNames);
      assert.equal(a.jointNames.length, 65);
      assert(a.jointNames.every(j => j.authored === `mixamorig:${j.legacy}` && j.runtime === `mixamorig${j.legacy}`));
      assert.equal(b.renamedJoints, 65);
      assert.deepEqual(b.steps, [{ tick: 1, phase: 'intro' }, { tick: 100, phase: 'fight' }]);
      assert.deepEqual(b.facings, [1, -1]);
      assert.deepEqual(a.localMotion, b.localMotion);
      assert.equal(b.localMotion.status, 'rejected');
      assert.match(b.localMotion.reason, /Rebuild local motion for updated fighter/);
      assert.equal(b.localMotion.targetSha256, b.localMotion.previousBodySha256);
      assert.notEqual(b.localMotion.targetSha256, b.bodySha256);
      if (a.fighter === 'natsuko') {
        assert.match(a.error, /Missing armor attachment bone mixamorig:RightArm/);
        assert.equal(b.armor, 'RightArm');
      } else if (a.fighter === 'katsuo') {
        assert.match(a.error, /at stroke/);
        assert.deepEqual(b.ink, { Aura_InkShoulder_L: 'LeftArm', Aura_InkBreast_L: 'Spine2',
          Aura_InkShoulder_R: 'RightArm', Aura_InkBreast_R: 'Spine2' });
      } else {
        assert.match(a.error, /at animateBase/);
      }
    }
    for (const [name, sha] of Object.entries(control.report.pins)) assert.equal(bridge.report.pins[name], sha, name);
  });
