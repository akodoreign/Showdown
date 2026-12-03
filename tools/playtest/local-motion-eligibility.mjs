import test from 'node:test';
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
registerHooks({resolve(spec, ctx, next) {
  return next(spec === 'three' ? new URL('../../vendor/three.module.js', import.meta.url).href : spec, ctx);
}});
const api = await import('../../js/anim/local-motions.js');

test('an ineligible native clip is rejected without fetching private motion data', async () => {
  const calls = [];
  const old = globalThis.fetch;
  globalThis.fetch = async url => {calls.push(String(url)); throw Error('unexpected fetch');};
  try {
    const clip = {folder:'test-guard', casting:'female', previewActors:['shizue','akuro']};
    await assert.rejects(api.nativeRecord(clip, 'akuro'), /unavailable/i);
    assert.deepEqual(calls, []);
    assert.equal(api.motionAvailable(clip,'shizue'), true);
    assert.equal(api.motionAvailable(clip,'sachiko'), false);
    assert.equal(api.motionAvailable({casting:'generic'},'shizue'), false);
    assert.equal(api.legacyMotionAvailable({name:'Quad_Jump_Left'},'shizue'), false);
  } finally { globalThis.fetch = old; }
});
