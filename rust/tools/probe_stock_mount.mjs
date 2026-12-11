// CPU-only stock roster mount diagnostic. Deliberately does not emit parity vectors.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';

const ART = 'art/True3d/';
const PACK = 'js/anim/local-motions-pack/';
const RECEIPT = `${ART}roster-receipt.json`;
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const legacyName = authored => authored.replace(/^mixamorig:/, '');
const noop = () => {};
const noops = fields => new Proxy(fields, { get: (obj, key) => key in obj ? obj[key] : noop });

function bodyJointNames(bytes) {
  assert(bytes.length >= 20 && bytes.toString('ascii', 0, 4) === 'glTF' && bytes.readUInt32LE(4) === 2 &&
    bytes.readUInt32LE(8) === bytes.length, 'bad GLB header');
  const end = 20 + bytes.readUInt32LE(12);
  assert(end <= bytes.length && bytes.toString('ascii', 16, 20) === 'JSON', 'bad GLB JSON chunk');
  const { nodes, skins } = JSON.parse(bytes.subarray(20, end));
  const bodies = nodes.filter(node => node.name === 'Body_Base' && Number.isInteger(node.skin));
  assert.equal(bodies.length, 1, 'need exactly one authored skinned Body_Base');
  const names = skins[bodies[0].skin].joints.map(i => nodes[i].name);
  assert(names.length && names.every(n => typeof n === 'string' && n), 'empty authored joint name');
  return names;
}

function bones(model) {
  const mesh = model.getObjectByName('Body_Base');
  assert(mesh?.isSkinnedMesh && mesh.skeleton.bones.length, 'missing loaded skinned Body_Base');
  return mesh.skeleton.bones;
}

function inspectNames(view, authored, sanitize) {
  const joints = bones(view.body);
  assert.equal(joints.length, authored.length, 'loaded joint count differs from GLB');
  return joints.map((bone, i) => {
    assert(bone.isBone && bone.name === sanitize(authored[i]), `unexpected loaded joint ${i}: ${bone.name}`);
    return { authored: authored[i], runtime: bone.name, legacy: legacyName(authored[i]) };
  });
}

// Change only the loaded body's joint labels and the per-match armor lookup. No
// source, record, receipt, shared Three prototype, or inverse bind is changed.
export function legacyView(view, names) {
  const joints = bones(view.body);
  assert.equal(joints.length, names.length, 'incomplete joint map');
  const used = new Set();
  const skinned = new Set(joints);
  view.body.traverse(node => { if (!skinned.has(node)) used.add(node.name); });
  for (const [i, { authored, runtime, legacy }] of names.entries()) {
    assert(joints[i].name === runtime && legacy === legacyName(authored), `invalid joint map: ${runtime}`);
    assert(legacy && !used.has(legacy), `ambiguous diagnostic joint: ${legacy}`);
    used.add(legacy);
  }
  const armor = view.rigidArmor ? names.find(n => n.authored === view.armorBone || n.legacy === view.armorBone) : null;
  if (view.rigidArmor) assert(armor, `no verified joint for armor socket ${view.armorBone}`);
  joints.forEach((joint, i) => { joint.name = names[i].legacy; });
  return armor ? { ...view, armorBone: armor.legacy } : view;
}

function makeReader(root, pins, missing) {
  const relative = url => {
    assert(url.href.startsWith(root.href) && !url.search && !url.hash, `non-archive URL: ${url}`);
    return decodeURIComponent(url.href.slice(root.href.length));
  };
  const pin = (path, bytes) => {
    const hash = sha(bytes);
    assert(!Object.hasOwn(pins, path) || pins[path] === hash, `input changed during probe: ${path}`);
    pins[path] = hash;
  };
  const file = url => {
    const path = relative(url);
    try {
      const bytes = readFileSync(url);
      pin(path, bytes);
      return bytes;
    } catch (error) {
      if (error.code === 'ENOENT') missing.add(path);
      throw error;
    }
  };
  const three = new URL('vendor/three.module.js', root);
  registerHooks({
    resolve: (specifier, context, next) => {
      const res = specifier === 'three' ? { url: three.href, shortCircuit: true } : next(specifier, context);
      if (context.parentURL?.startsWith(root.href) || specifier.startsWith(root.href)) relative(new URL(res.url));
      return res;
    },
    load: (url, context, next) => {
      const result = next(url, context);
      if (url.startsWith(root.href)) pin(relative(new URL(url)), result.source ?? file(new URL(url)));
      return result;
    },
  });
  const RequestBase = globalThis.Request, fetchBlob = globalThis.fetch;
  Object.defineProperty(globalThis, 'localStorage', { value: { getItem: () => null, setItem: noop } });
  Object.assign(globalThis, {
    self: globalThis, location: { href: new URL('index.html', root).href, search: '' }, addEventListener: noop,
    Request: class extends RequestBase {
      constructor(url, opts) { super(typeof url === 'string' ? new URL(url, root) : url, opts); }
    },
    ProgressEvent: class {}, createImageBitmap: async () => ({ width: 1, height: 1, close: noop }),
    document: { createElement: () => ({ getContext: () => ({ createRadialGradient: () => ({ addColorStop: noop }), fillRect: noop }) }) },
    fetch: async req => {
      const url = new URL(req?.url ?? req, root);
      if (url.protocol === 'blob:') return fetchBlob(req);
      try { return new Response(file(url)); }
      catch (error) { if (error.code !== 'ENOENT') throw error; return new Response(null, { status: 404 }); }
    },
  });
  return { load: path => import(new URL(path, root)), file: path => file(new URL(path, root)) };
}

async function checkMotion(api, file, def, row) {
  const entry = (await api.localMotions()).find(e => api.motionAvailable(e, def.id));
  if (!entry) return { status: 'no-applicable-record' };
  const source = `${PACK}${entry.folder}/${def.id}.json`;
  let targetSha256;
  try { ({ targetSha256 } = JSON.parse(file(source))); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  const evidence = { source, targetSha256, previousBodySha256: row.previous_glb_sha256 };
  try {
    const accepted = await api.nativeRecord(entry, def.id);
    assert.equal(accepted.targetSha256, targetSha256, 'native loader returned different record bytes');
    assert.equal(accepted.targetSha256, row.glb_sha256, 'native hash guard accepted a different target');
  } catch (error) {
    if (error instanceof assert.AssertionError) throw error;
    return { status: 'rejected', ...evidence, reason: error.message };
  }
  return { status: 'accepted-by-hash-guard', ...evidence };
}

async function stepMatch(T, Match, def, view, report) {
  const match = new Match({ p1: def, p2: def, seed: 12345, timer: 0, rounds: 1 }, {
    scene: new T.Scene(), camera: new T.PerspectiveCamera(33, 16/9), visuals: { views: [view, view], dispose: noop },
    input: { cur: [{}, {}, {}], prev: [{}, {}, {}], rumble: noop, pressed: () => false },
    audio: noops({ voice: () => 0 }), hud: noops({ cutFighter: null }), fx: noops({ norm: { emit: noop } }),
  });
  try {
    // Let the local file/Promise chains queued by the real constructor settle.
    for (let i = 0; i < 4; i++) await new Promise(setImmediate);
    const sourceBones = bones(view.body);
    const slots = match.sprites.map(sprite => bones(sprite.model));
    for (const [i, original] of sourceBones.entries()) {
      assert(slots.every(slot => slot.length === sourceBones.length && slot[i].name === original.name && slot[i] !== original) &&
        slots[0][i] !== slots[1][i], `joint ${i} was not independently cloned`);
    }
    report.steps = [];
    for (let tick = 1; tick <= 100; tick++) {
      match.step();
      if (tick !== 1 && tick !== 100) continue;
      assert.equal(match.pf, tick);
      assert.equal(match.phase, tick === 1 ? 'intro' : 'fight');
      match.scene.updateMatrixWorld(true);
      assert(slots.flat().every(b => b.matrixWorld.elements.every(Number.isFinite)), 'nonfinite joint matrix');
      report.steps.push({ tick, phase: match.phase });
    }
    report.facings = match.f.map(f => f.facing);
    assert.deepEqual(report.facings, [1, -1]);
    if (view.rigidArmor) {
      const scale = view.rigidArmor.scale.clone().multiplyScalar(view.bindScale);
      assert(match.sprites.every(s => s.model.getObjectByName(view.armorBone)?.children.some(n =>
        n !== view.rigidArmor && n.name === view.rigidArmor.name && n.scale.equals(scale))), 'missing mounted armor clone');
      report.armor = view.armorBone;
    }
    if (def.id === 'katsuo') {
      report.ink = { Aura_InkShoulder_L: 'LeftArm', Aura_InkBreast_L: 'Spine2',
        Aura_InkShoulder_R: 'RightArm', Aura_InkBreast_R: 'Spine2' };
      for (const [name, parent] of Object.entries(report.ink)) {
        assert(match.sprites.every(s => s.model.getObjectByName(name)?.parent.name === parent), `missing ink socket ${name}`);
      }
    }
  } finally { match.dispose(); }
}

async function run(args) {
  const [path, revision, option] = args;
  assert(path && /^[a-f0-9]{40}$/.test(revision) && args.length <= 3 && (!option || option === '--legacy-names'),
    'usage: node probe_stock_mount.mjs ARCHIVE_ROOT COMMIT [--legacy-names]');
  const bridge = option === '--legacy-names';
  const report = { schema: 1, revision, mode: bridge ? 'diagnostic-legacy-names' : 'stock', oracle: false,
    probeSha256: sha(readFileSync(new URL(import.meta.url))), fighters: [], pins: Object.create(null) };
  const missing = new Set();
  try {
    const root = pathToFileURL(realpathSync(resolve(path)) + sep);
    const { load, file } = makeReader(root, report.pins, missing);
    const { fighters } = JSON.parse(file(RECEIPT));
    const T = await load('vendor/three.module.js');
    const { ROSTER } = await load('js/roster.js');
    const { Match } = await load('js/game.js');
    const { loadFighters } = await load('js/live-fighter.js');
    const motion = await load('js/anim/local-motions.js');
    assert(ROSTER.length && new Set(ROSTER.map(def => def.id)).size === ROSTER.length, 'invalid runtime roster');
    for (const def of ROSTER) {
      const result = { fighter: def.id, status: 'asset-error' };
      report.fighters.push(result);
      let pack;
      try {
        const rows = fighters.filter(r => r.id === def.id);
        assert.equal(rows.length, 1, 'need exactly one fighter receipt');
        const row = rows[0];
        result.source = ART + row.file;
        const bytes = file(result.source);
        result.bodySha256 = report.pins[result.source];
        assert.equal(result.bodySha256, row.glb_sha256, 'body bytes disagree with roster receipt');
        const authored = bodyJointNames(bytes);
        result.localMotion = await checkMotion(motion, file, def, row);
        pack = await loadFighters([def]);
        const stock = pack.views[0];
        assert.equal(stock.source, result.source, 'loader selected a different body');
        result.jointNames = inspectNames(stock, authored, T.PropertyBinding.sanitizeNodeName);
        result.status = 'mount-error';
        const view = bridge ? legacyView(stock, result.jointNames) : stock;
        result.renamedJoints = bridge ? result.jointNames.filter(n => n.legacy !== n.runtime).length : 0;
        await stepMatch(T, Match, def, view, result);
        result.status = 'mounted';
      } catch (error) { result.error = error.stack; }
      finally { pack?.dispose(); }
    }
  } catch (error) { report.fatal = error.stack; }
  report.missing = [...missing].sort();
  console.log(JSON.stringify(report, null, 2));
  return report.fatal || missing.size || report.fighters.some(f => f.status !== 'mounted') ? 2 : 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  process.exitCode = await run(process.argv.slice(2));
}
