import test from 'node:test';
import assert from 'node:assert/strict';
import { Audio } from '../../js/audio.js';

test('a match can use English without changing stored audio preferences', () => {
  const saved = JSON.stringify({ m: .4, s: .5, v: .6, lang: 'ja' });
  globalThis.localStorage = { getItem: () => saved, setItem: () => assert.fail('wrote settings') };
  globalThis.addEventListener = () => {};
  assert.equal(new Audio().voiceLang, 'ja');
  const attract = new Audio({ voiceLang: 'en' });
  assert.equal(attract.voiceLang, 'en');
  assert.equal(attract.voiceVol, .6);
  assert.equal(new Audio({ voiceLang: 'invalid' }).voiceLang, 'ja');
  assert.equal(new Audio().voiceLang, 'ja');
});
