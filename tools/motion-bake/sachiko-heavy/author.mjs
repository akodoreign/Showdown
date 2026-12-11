// Reproduce the archived Sachiko Great Sword Slash Heavy fit on fresh vector output.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, realpathSync, writeFileSync} from 'node:fs';
import {basename, dirname, isAbsolute, join, relative, resolve, sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {Quaternion, Vector3} from '../../../vendor/three.module.js';

const sha = data => createHash('sha256').update(data).digest('hex');
const recipe = JSON.parse(readFileSync(new URL('./recipe.json', import.meta.url), 'utf8'));
assert.equal(sha(JSON.stringify(recipe)), '2fc8438f308daa91d184445bcc3061673c6f00027609ddf801c677798bdd75e6', 'recipe samples changed');

const source = {
  filename: 'great-sword-slash.fbx',
  sha256: '2c41f708d232488f77cd0c72cc43066c3d3974bebf621ce3380fca944f1450c9',
  action: 'Armature|mixamo.com|Layer0',
  nativeFPS: 30,
  sourceFrames: [0, 38],
};
const targets = new Map([
  ['7f400f77004f00d67c438f8382f0d032bca1740107c5103afbac4a29f21bfeb4', {
    trackCount: 63, authoredSha: '93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d',
  }],
  ['1ab1efbde89d54eeaf14cdf26633ff7f3ac4e638b6b3ad6197d33a7ae3288704', {
    trackCount: 66, authoredSha: '8480d113b77419b0dbcee8f442b5c6bf87ba618ae1ab0d1fba8bc6712e7715a9',
  }],
]);
const spineNames = ['Spine', 'Spine1', 'Spine2'];
const bearingNames = ['LeftShoulder', 'RightShoulder', 'Neck'];
const eyeNames = ['Neck', 'Head'];
const affectedNames = new Set([...spineNames, ...bearingNames, ...eyeNames]);
const clamp01 = x => Math.max(0, Math.min(1, x));
const smooth = x => {
  const t = clamp01(x);
  return t * t * (3 - 2 * t);
};
const q = () => new Quaternion();
const v = a => new Vector3().fromArray(a);
const sampleQ = (track, i) => q().fromArray(track.values, 4 * i);

function store(track, i, rotation, sign = 1) {
  rotation.normalize().toArray().forEach((value, j) => {
    track.values[4 * i + j] = +(sign * value).toFixed(7);
  });
}

// First rekey: transfer lower-back bend into Spine1 without changing the
// composed rotation at the rib cage (before rounding the two baked keys).
function transferLowerBack(tracks) {
  const spine = spineNames.map(name => tracks.get(name));
  const [lower, middle] = spine;
  for (const [i, t] of lower.times.entries()) {
    const mix = .4 * smooth((t - .10) / .17) * smooth((1.35 - t) / .27);
    if (!mix) continue;
    const [a, b, c] = spine.map(track => sampleQ(track, i).normalize());
    const ab = a.clone().multiply(b);
    const chest = ab.clone().multiply(c);
    const aNew = a.clone().slerp(q().slerp(chest, .33), mix);
    const bNew = aNew.clone().invert().multiply(ab);
    for (const [track, prev, next] of [[lower, a, aNew], [middle, b, bNew]]) {
      store(track, i, next, next.dot(prev) < 0 ? -1 : 1);
    }
  }
}

function bracket(samples, t) {
  let j = samples.findIndex(sample => sample.t >= t);
  if (j < 0) j = samples.length - 1;
  const hi = samples[j], lo = samples[Math.max(0, j - 1)];
  return [lo, hi, lo === hi ? 0 : clamp01((t - lo.t) / (hi.t - lo.t))];
}

// Second rekey: frozen axial / .8 amount / zero lean / full compensation.
function alignWaist(tracks) {
  const spine = spineNames.map(name => tracks.get(name));
  const y = new Vector3(0, 1, 0), x = new Vector3(1, 0, 0);
  for (const [i, t] of spine[0].times.entries()) {
    const w = .8 * smooth((t - .10) / .16) * smooth((1.37 - t) / .26);
    if (!w) continue;
    const rotations = spine.map(track => sampleQ(track, i).normalize());
    const total = rotations.reduce((a, b) => a.multiply(b), q());
    const yaw = 2 * Math.atan2(total.y, total.w);
    for (const [j, share] of [.22, .34, .44].entries()) {
      const target = q().setFromAxisAngle(y, yaw * share).multiply(q().setFromAxisAngle(x, 0));
      store(spine[j], i, rotations[j].slerp(target, w));
    }
  }
  const compose = list => list.reduce((value, keys) => value.multiply(q().fromArray(keys)), q());
  const samples = recipe.compensation.map(({t, a, b}) => ({t, offset: compose(b).invert().multiply(compose(a)).normalize()}));
  for (const name of bearingNames) {
    const track = tracks.get(name);
    for (const [i, t] of track.times.entries()) {
      const w = smooth((t - .10) / .17) * smooth((1.37 - t) / .27);
      if (!w) continue;
      const [lo, hi, u] = bracket(samples, t);
      const offset = q().slerp(lo.offset.clone().slerp(hi.offset, u), w);
      store(track, i, offset.multiply(sampleQ(track, i)));
    }
  }
}

// Final eyeline correction; Neck deliberately starts from the compensated key.
function aimEyes(tracks) {
  const samples = recipe.eyeline.map(({mf, forward, localUp, aim, targetPitch, pitch, neckParent, headParent}) => {
    const f = v(forward), up = v(localUp), look = v(aim);
    const fhor = f.clone().addScaledVector(up, -f.dot(up)).normalize();
    const thor = look.clone().addScaledVector(up, -look.dot(up)).normalize();
    const flat = thor.lerp(fhor, .22).normalize();
    const angle = (targetPitch * .65 + pitch * .055) * Math.PI / 180;
    const gaze = flat.multiplyScalar(Math.cos(angle)).addScaledVector(up, Math.sin(angle)).normalize();
    const delta = q().setFromUnitVectors(f, gaze), neck = q().slerp(delta, .39);
    const inParent = (parent, offset) => q().fromArray(parent).invert().multiply(offset).multiply(q().fromArray(parent));
    return {
      t: mf <= 20 ? .27 + .28 * mf / 20 : .55 + .53 * (mf - 20) / 34,
      Neck: inParent(neckParent, neck),
      Head: inParent(headParent, neck.clone().invert().multiply(delta)),
    };
  });
  for (const name of eyeNames) {
    const track = tracks.get(name);
    for (const [i, t] of track.times.entries()) {
      const w = smooth((t - .10) / .17) * (1 - smooth((t - 1.08) / .24));
      if (!w) continue;
      const [lo, hi, u] = bracket(samples, t);
      const offset = q().slerp(lo[name].clone().slerp(hi[name], u), w);
      store(track, i, offset.multiply(sampleQ(track, i)));
    }
  }
}

function selectTracks(data) {
  assert.equal(data.format, 'showdown.native-motion.v1');
  assert.deepEqual(data.source, source, 'not the authored Slash source');
  const target = targets.get(data.targetSha256);
  assert.ok(target, 'unrecognized Sachiko target SHA-256');
  assert.equal(data.clip.name, 'Great Sword Slash');
  assert.equal(data.clip.duration, 1.2666666666666666);
  assert.equal(data.clip.tracks.length, target.trackCount, 'unexpected writer track count');
  const times = data.times;
  assert.ok(times.length === 77 && times[0] === 0 && times.at(-1) === data.clip.duration &&
    times.every((t, i) => Number.isFinite(t) && (!i || t > times[i - 1])), 'unexpected writer clock');
  const tracks = new Map();
  for (const track of data.clip.tracks) {
    // Match the two witnessed label spellings without ever changing output labels.
    const match = /^(?:mixamorig:)?([A-Za-z0-9]+)\.quaternion$/.exec(track.name);
    if (!match || !affectedNames.has(match[1])) continue;
    const name = match[1];
    assert.ok(!tracks.has(name), `ambiguous authored track ${name}`);
    assert.equal(track.type, 'quaternion');
    assert.deepEqual(track.times, times, `unexpected writer clock for ${name}`);
    assert.ok(track.values.length === 4 * times.length && track.values.every(Number.isFinite), `invalid keys for ${name}`);
    tracks.set(name, track);
  }
  assert.equal(tracks.size, affectedNames.size, 'missing authored tracks');
  return tracks;
}

// Pure parity primitive for compact retarget-vector JSON; no I/O or env knobs.
// Publication must go through replayPinnedSachikoHeavy, not this function.
export function applySachikoHeavy(raw) {
  const data = JSON.parse(raw);
  const tracks = selectTracks(data);
  const before = new Map([...tracks.values()].map(track => [track.name, track.values.slice()]));
  transferLowerBack(tracks);
  alignWaist(tracks);
  aimEyes(tracks);

  let text = raw;
  for (const track of tracks.values()) {
    const original = before.get(track.name), next = JSON.stringify(track.values);
    if (next === JSON.stringify(original)) continue;
    const needle = `"name":"${track.name}"`;
    const start = text.indexOf(needle);
    assert.ok(start >= 0 && start === text.lastIndexOf(needle), `no unique compact writer track ${track.name}`);
    const marker = '"values":[';
    const at = text.indexOf(marker, start + needle.length);
    const following = text.indexOf('"name":', start + needle.length);
    assert.ok(at >= 0 && (following < 0 || at < following), `missing compact values for ${track.name}`);
    const a = at + marker.length - 1, b = text.indexOf(']', a) + 1;
    assert.ok(b > a, `unterminated values for ${track.name}`);
    assert.deepEqual(JSON.parse(text.slice(a, b)), original);
    text = text.slice(0, a) + next + text.slice(b);
  }
  assert.deepEqual(JSON.parse(text), data, 'unexpected record edit');
  return text;
}

export function replayPinnedSachikoHeavy(raw) {
  const expected = targets.get(JSON.parse(raw).targetSha256)?.authoredSha;
  assert.ok(expected, 'unrecognized Sachiko target SHA-256');
  assert.notEqual(sha(raw), expected, 'input is already authored; use fresh vector output');
  const result = applySachikoHeavy(raw);
  assert.equal(sha(result), expected, 'unexpected authored output SHA-256; do not stage');
  return result;
}

function main(args) {
  assert.equal(args.length, 2, 'usage: node author.mjs <raw-vector.json> <new-scratch-output.json>');
  const [input, output] = args.map(arg => resolve(arg));
  const repo = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)));
  const parent = realpathSync(dirname(output));
  const rel = relative(repo, parent);
  assert.ok(isAbsolute(rel) || rel === '..' || rel.startsWith(`..${sep}`), 'output must be outside the checkout');
  const result = replayPinnedSachikoHeavy(readFileSync(input, 'utf8'));
  const dest = join(parent, basename(output));
  writeFileSync(dest, result, {flag: 'wx'});
  assert.equal(readFileSync(dest, 'utf8'), result, 'authored output readback failed');
  console.log(`Sachiko Heavy ${sha(result)}  ${dest}`);
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
