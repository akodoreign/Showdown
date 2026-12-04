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

const {Animator} = await import('../../js/anim/animator.js');

// Compare the actual hand goals to the mounted sheath in bind space, not to a
// hardcoded hilt height. This covers both hip-origin and floor-origin bodies.
for (const id of ['rensei','sayo','shizue','shogen','mitsue','yasurugi','chihaya']) {
  test(`${id}: crouching hands aim at the floor-relative sheathed hilt`, async t => {
    const def = BY_ID[id], visuals = await loadFighters([def, def]);
    const original = Animator.prototype.hiltHands;
    const samples = new Map();
    t.mock.method(Animator.prototype, 'hiltHands', function(p) {
      const goals = original.call(this,p);
      if(this.f.state === 'crouch') samples.set(this.f, [goals.wh[1], goals.oh[1]]);
      return goals;
    });
    const match = new Match({p1:def, p2:def, arena:'kakita_garden', training:true,cpu:{}}, {
      scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input:noop,audio:noop,hud:noop,fx:noop,
    });
    try {
      match.f.forEach((f,i) => { f.state='crouch'; f.sf=20; f.facing=i ? -1 : 1; });
      match.render();
      for (const [i,f] of match.f.entries()) {
        const view=visuals.views[i], body=view.body, saya=match.sprites[i].model.getObjectByName('Hip_Saya');
        const bindHip=body.getObjectByName('Hips'), bindChest=body.getObjectByName('Spine2');
        const mount=body.worldToLocal(bindHip.localToWorld(saya.position.clone()));
        const chest=body.worldToLocal(bindChest.getWorldPosition(new T.Vector3()));
        const goals=samples.get(f); assert.ok(goals, 'crouch must sample both hilt hand targets');
        for (const [j,offset] of [.01,-.05].entries()) {
          const handY=chest.y+(goals[j]-1.24)*(view.height/1.78);
          assert.ok(Math.abs(handY-mount.y-offset)<1e-5, `facing ${f.facing}, hand ${j}: vertical miss ${handY-mount.y-offset} m`);
        }
      }
    } finally { match.dispose(); }
  });
}
