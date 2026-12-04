import test from 'node:test';
import assert from 'node:assert/strict';
import {existsSync, readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

const base = new URL('../../art/True3d/decal-v2/character/', import.meta.url);
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
test('32 distinct original character choices are bound to native body projections', () => {
  assert.ok(existsSync(new URL('placements.json', base)), 'Missing character decal placements');
  const {actors} = JSON.parse(readFileSync(new URL('placements.json', base)));
  const ids = new Set();
  for (const [fighter, a] of Object.entries(actors)) {
    assert.match(a.body, /^[a-f0-9]{64}$/);
    const glb=readFileSync(new URL(`../../${a.file}`,base));
    assert.equal(hash(glb), a.body);
    const gltf=JSON.parse(glb.subarray(20,20+glb.readUInt32LE(12)));
    const body=gltf.nodes.find(n=>n.name==='Body_Base');
    assert.ok(body.skin>=0);
    const primitives=gltf.meshes[body.mesh].primitives;
    assert.ok(a.default === 'off' || Object.hasOwn(a.options,a.default));
    for (const [id, o] of Object.entries(a.options)) {
      assert.ok(id.includes(`-${fighter}-`) && !ids.has(id), id); ids.add(id);
      assert.equal(hash(readFileSync(new URL(o.atlas, base))), o.atlasSha256);
      assert.ok(o.meshes.length && o.width>0 && o.height>0 && o.opacity>0, id);
      assert.ok(o.coverage>.45 && o.coverage<=1, id);
      assert.deepEqual(o.meshes,['Body_Base']);
      assert.equal(primitives[o.primitive].material,o.material);
      assert.match(o.cellSha256,/^[a-f0-9]{64}$/);
      assert.equal(hash(readFileSync(new URL(o.field,base))),o.fieldSha256,id);
      assert.ok(o.eligibleCoverage>0 && o.eligibleCoverage<=o.coverage,id);
      const axes=[o.right,o.down,o.front], dot=(a,b)=>a.reduce((n,v,i)=>n+v*b[i],0);
      axes.forEach((x,i)=>axes.forEach((y,j)=>assert.ok(Math.abs(dot(x,y)-(i===j))<1e-9,id)));
    }
  }
  assert.equal(ids.size,32);
});
