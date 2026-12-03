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

const def = BY_ID.natsuko;
const V = () => new T.Vector3();
const input = {cur: {1:{},2:{}}, pressed(p,b) {return !!this.cur[p][b];}};
const visuals = await loadFighters([def, BY_ID.gendo]);
for (const face of [1,-1]) test(`Natsuko mounted guard faces opponent (${face})`, () => {
  const match = new Match({p1:def,p2:BY_ID.gendo,training:true,cpu:{}}, {scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,audio:noop,fx:noop,hud:noop});
  const [a,b] = match.f;
  try {
    a.x=-face; b.x=face;
    for(let i=0;i<130;i++) match.step();
    const model=match.sprites[0].model, held=model.getObjectByName('Held_Yari');
    const axis=held.localToWorld(V().set(0,1,0)).sub(held.getWorldPosition(V())).normalize();
    const palm = side => model.getObjectByName(side+'Hand').getWorldPosition(V()).lerp(model.getObjectByName(side+'HandMiddle1').getWorldPosition(V()),.76);
    const left=held.worldToLocal(palm('Left'));
    const wrap=held.getObjectByName('forward_grip'); wrap.geometry.computeBoundingBox();
    const {min,max}=wrap.geometry.boundingBox;
    assert.ok(left.y >= min.y-.025 && left.y <= max.y+.025, `left palm at prop y=${left.y}; forward wrap [${min.y},${max.y}], face=${face}, axis=${axis.toArray()}`);
    assert.ok(axis.x*face > .35 && axis.y > 0, `guard faces ${face}; shaft axis ${axis.toArray()}`);
  } finally {match.dispose();}
});