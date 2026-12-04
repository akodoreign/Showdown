import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
}});
const T = await import(three);
const localRequest = globalThis.Request;
const networkFetch = globalThis.fetch;
Object.assign(globalThis, {
  self: globalThis, location: {href: new URL('index.html', repo).href},
  Request: class extends localRequest {
    constructor(url, options) { super(typeof url === 'string' ? new URL(url, repo) : url, options); }
  },
  ProgressEvent: class {},
  createImageBitmap: async () => ({width: 1, height: 1, close() {}}),
  document: {createElement: () => ({getContext: () => ({createRadialGradient: () => ({addColorStop() {}}), fillRect() {}})})},
  async fetch(request) {
    const url = new URL(request?.url ?? request, repo);
    if (url.protocol === 'blob:') return networkFetch(request);
    assert.ok(url.href.startsWith(repo.href), `Unexpected request: ${url}`);
    try { return new Response(await readFile(url)); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});
const meshes = obj => { const result = []; obj.traverse(x => { if (x.isMesh) result.push(x.geometry); }); return result; };

for (const [id, objectName] of Object.entries({shizue:'Katana', rensei:'Katana', yasurugi:'Katana', sayo:'Katana', shogen:'Katana',
  chihaya:'Kodachi', mitsue:'Tanto', katsuo:'Nodachi', sachiko:'Tetsubo', gendo:'Bo', haruki:'Bo', natsuko:'Yari', tamotsu:'Scimitar'})) {
  test(`${id}: stock disarm drops the exact held art and pickup restores it`, async () => {
    const def = BY_ID[id];
    const scene = new T.Scene();
    const visuals = await loadFighters([def, def]);
    const match = new Match({p1:def, p2:def, arena:'kakita_garden', training:true, cpu:{}}, {
      scene, camera:new T.PerspectiveCamera(), visuals, input:noop, audio:noop, hud:noop, fx:new Proxy({
        dropWeapon() { assert.fail(`${id} used the generic disarm effect instead of the held model`); },
      }, {get:(obj, key) => obj[key] ?? noop[key]}),
    });
    try {
      for (const [i, fighter] of match.f.entries()) {
        const visual = match.sprites[i];
        const held = visual.model.getObjectByName(`Held_${objectName}`);
        assert.ok(held?.visible);
        const saya = objectName==='Katana' ? visual.model.getObjectByName('Hip_Saya') : null;
        if (objectName==='Katana') {
          assert.ok(saya?.visible && meshes(saya).length, `${id}: missing scabbard`);
          assert.equal(saya.parent.name,'Hips');
        }
        match.disarm(fighter);
        const drop = fighter.weaponDrop;
        for (let frame = 0; frame < 31; frame++) match.render();
        const [prop] = drop.mesh.children;
        assert.equal(drop.mesh.userData.liveWeapon, true);
        assert.ok(meshes(held).length > 0);
        const heldMeshes = meshes(held), droppedMeshes = meshes(prop);
        assert.equal(droppedMeshes.length, heldMeshes.length);
        heldMeshes.forEach((geometry, j) => assert.equal(droppedMeshes[j], geometry));
        assert.deepEqual(prop.scale.toArray(), held.scale.toArray());
        assert.equal(held.visible, false);
        if (saya) assert.equal(saya.visible,true, 'disarm leaves the scabbard on the belt');
        drop.mesh.updateMatrixWorld(true);
        const {min,max} = new T.Box3().setFromObject(prop, true);
        assert.ok(Math.abs(min.y) < .001, `resting prop floor gap: ${min.y}`);
        assert.ok(Math.abs((min.x+max.x)/2-drop.x) < .001, 'art must center on stock pickup point');
        fighter.toNeutral();
        fighter.x = drop.x;
        fighter.z = drop.z;
        fighter.update({x:0}, match.f[1-i]);
        match.render();
        assert.equal(fighter.disarmed, false);
        assert.equal(match.drops.length, 0);
        assert.equal(held.visible, true);
        assert.equal(drop.mesh.parent, null);
      }
    } finally { match.dispose(); }
  });
}
