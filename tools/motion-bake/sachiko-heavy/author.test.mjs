import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import test from 'node:test';
import {fileURLToPath} from 'node:url';
import {applySachikoHeavy, replayPinnedSachikoHeavy} from './author.mjs';

const sha = data => createHash('sha256').update(data).digest('hex');
const legacyPath = process.env.SACHIKO_HEAVY_LEGACY_WITNESS ??
  new URL('../../../js/anim/local-motions-pack/great-sword--great-sword-slash/sachiko.json', import.meta.url);
const legacyDigest = '93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d';
const stockDigest = '8480d113b77419b0dbcee8f442b5c6bf87ba618ae1ab0d1fba8bc6712e7715a9';
const stockPath = process.env.SACHIKO_HEAVY_STOCK_WITNESS;
const tracks = ['Spine', 'Spine1', 'Spine2', 'Neck', 'Head', 'LeftShoulder', 'RightShoulder'];

function readPinned(path, digest) {
  const bytes = readFileSync(path);
  assert.equal(sha(bytes), digest, `witness drift: ${path}`);
  return bytes.toString('utf8');
}

function witnessParity(raw, prefix, probeDigest) {
  // These witnesses are already authored. Repeating the math is an offline
  // parity probe only, not how the recipe is used or a fresh writer replay.
  const next = applySachikoHeavy(raw);
  assert.equal(sha(next), probeDigest);
  const before = JSON.parse(raw).clip.tracks;
  const after = JSON.parse(next).clip.tracks;
  assert.deepEqual(after.filter((t, i) => JSON.stringify(t.values) !== JSON.stringify(before[i].values))
    .map(t => t.name), tracks.map(name => `${prefix}${name}.quaternion`));
  const mask = text => text.replace(/("name":"([^".]+)\.quaternion","type":"quaternion","times":\[[^\]]*\],"values":)\[[^\]]*\]/g,
    (match, header, label) => tracks.includes(label.replace(/^mixamorig:/, '')) ? `${header}[]` : match);
  assert.equal(mask(next), mask(raw), 'must preserve every byte outside the seven rotation arrays');
}

// Golden probe digests were taken from the pinned original sources, not this port.
test('legacy authored witness matches the original offline parity probe', () => {
  witnessParity(readPinned(legacyPath, legacyDigest), '',
    '86f93df9d9cdce8630b28c916e8ba010bb22bf6b427b81e9d462c09ebd46a9dd');
});

test('stock authored scratch witness matches the original offline parity probe', {skip: !stockPath}, () => {
  witnessParity(readPinned(stockPath, stockDigest), 'mixamorig:',
    '0f3babc1013bb4a2cae4cbc06f920357ba43a18b5c5594360eb9fd29ad925302');
});

test('production replay rejects an already-authored witness', () => {
  assert.throws(() => replayPinnedSachikoHeavy(readPinned(legacyPath, legacyDigest)), /already authored/);
});

test('wrong actor target, source and ambiguous track match fail closed', () => {
  const raw = readPinned(legacyPath, legacyDigest);
  assert.throws(() => applySachikoHeavy(raw.replace(/("targetSha256":")[a-f0-9]{64}/, '$1' + '0'.repeat(64))), /target/);
  assert.throws(() => applySachikoHeavy(raw.replace('great-sword-slash.fbx', 'other.fbx')), /source/);
  const record = JSON.parse(raw);
  record.clip.tracks[0].name = 'mixamorig:Spine.quaternion';
  assert.throws(() => applySachikoHeavy(JSON.stringify(record)), /ambiguous.*Spine/);
});

test('unexpected writer result cannot be published even with matching provenance', () => {
  const record = JSON.parse(readPinned(legacyPath, legacyDigest));
  record.rootTravel[0][0] += 1;
  assert.throws(() => replayPinnedSachikoHeavy(JSON.stringify(record)), /authored output SHA-256/);
});

test('CLI refuses an output in the checkout without changing it', () => {
  const entrypoint = fileURLToPath(new URL('./author.mjs', import.meta.url));
  const before = readFileSync(entrypoint);
  const witness = legacyPath instanceof URL ? fileURLToPath(legacyPath) : legacyPath;
  const result = spawnSync(process.execPath, [entrypoint, witness, entrypoint], {encoding: 'utf8'});
  assert.equal(result.status, 1);
  assert.match(result.stderr, /outside the checkout/);
  assert.deepEqual(readFileSync(entrypoint), before);
});

const compPath = process.env.SACHIKO_HEAVY_COMP_WITNESS;
const gazePath = process.env.SACHIKO_HEAVY_GAZE_WITNESS;
const recipe = () => JSON.parse(readFileSync(new URL('./recipe.json', import.meta.url), 'utf8'));

test('portable compensation samples equal the pinned original sample table', {skip: !compPath}, () => {
  assert.deepEqual(recipe().compensation, JSON.parse(readPinned(compPath,
    '98d57637b90b553f94e31589740986c8c475b8162d4bdd5c240e1f712ec28072')));
});

test('portable eyeline samples equal the used fields of the pinned original capture', {skip: !gazePath}, () => {
  const capture = JSON.parse(readPinned(gazePath,
    '72c93066f0841a2980c9c92d224acfcac3b5a9bb08b3e533b5c64cf3ca50d469'));
  const fields = ['forward', 'localUp', 'aim', 'targetPitch', 'pitch', 'neckParent', 'headParent'];
  const expected = capture.cases[0].rows.filter(r => r.move === 'heavy' && r.mf >= 5 && r.mf <= 48)
    .map(r => ({mf: r.mf, ...Object.fromEntries(fields.map(k => [k, r.eyes[k]]))}));
  assert.equal(expected.length, 44);
  assert.deepEqual(recipe().eyeline, expected);
});

for (const [kind, rawPath, expectedDigest] of [
  ['legacy', process.env.SACHIKO_HEAVY_LEGACY_RAW, legacyDigest],
  ['stock', process.env.SACHIKO_HEAVY_STOCK_RAW, stockDigest],
]) {
  test(`deferred fresh ${kind} writer output reproduces the historical authored bytes`, {skip: !rawPath}, () => {
    assert.equal(sha(replayPinnedSachikoHeavy(readFileSync(rawPath, 'utf8'))), expectedDigest);
  });
}
