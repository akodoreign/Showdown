// Installed-checkout CPU regression. Run from the repo root with Node >= 24:
// node --test tools/playtest/haruki-bo-grip.mjs
// HARUKI_TRACE=1 adds machine-readable, hash-pinned samples to stdout (Git Bash).
// Requires the installed local Osanowo record: a fallback-only cast is not a pass.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {test} from 'node:test';

const repo = new URL('../../', import.meta.url), three = new URL('vendor/three.module.js', repo).href;
const hash = data => createHash('sha256').update(data).digest('hex');
const pins = {};
registerHooks({resolve(s, ctx, next) {
  return s === 'three' ? {url:three, shortCircuit:true} : next(s, ctx);
}, load(url, ctx, next) {
  const r = next(url, ctx);
  if (url.startsWith(new URL('js/', repo).href) && r.source != null) pins[url.slice(repo.href.length)] = hash(r.source);
  return r;
}});
const T = await import(three), NativeRequest = globalThis.Request, blobFetch = globalThis.fetch;
Object.assign(globalThis, {
  self:globalThis, location:{href:new URL('index.html', repo).href},
  Request:class extends NativeRequest { constructor(u, opts) { super(typeof u === 'string' ? new URL(u, repo) : u, opts); } },
  ProgressEvent:class {}, createImageBitmap:async () => ({width:1, height:1, close(){}}),
  document:{createElement:() => ({getContext:() => ({createRadialGradient:() => ({addColorStop(){}}), fillRect(){}})})},
  async fetch(req) {
    const u = new URL(req?.url ?? req, repo);
    if (u.protocol === 'blob:') return blobFetch(req);
    assert.ok(u.href.startsWith(repo.href), `Unexpected network request: ${u}`);
    try { const b = readFileSync(u); pins[u.href.slice(repo.href.length)] = hash(b); return new Response(b); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status:404}); }
  }
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const {localMotions, nativeRecord} = await import('../../js/anim/local-motions.js');
const v = () => new T.Vector3(), mm = n => Math.round(n * 10000) / 10;
const digits = ['Thumb','Index','Middle','Ring','Pinky'];
const noop = new Proxy({}, {get:() => () => 0});
const fitPath = 'art/True3d/haruki/weapons/fit.json', fitBytes = readFileSync(new URL(fitPath, repo));
pins[fitPath] = hash(fitBytes);
const fit = JSON.parse(fitBytes).assets.find(a => a.file === 'haruki_bo.glb');
const station = v().fromArray(fit.anchors_m.support_grip);

// Vertex -> triangle distance to the finite, authored support binding; no infinite
// cylinder or nearest-weapon-pivot contact shortcut. Unsigned sampled proximity,
// not proof of nonpenetration, mesh/mesh collision, or visual acceptance.
function makeProbe(model) {
  const skin = model.getObjectByName('Body_Base'), held = model.getObjectByName('Held_Bo');
  assert.ok(skin?.isSkinnedMesh && held?.visible);
  model.parent.updateMatrixWorld(true);
  const binding = held.getObjectByName('support_binding'), shaft = held.getObjectByName('shaft');
  const toHeld = obj => held.matrixWorld.clone().invert().multiply(obj.matrixWorld);
  const surfaces = new Map(), q = v();
  held.traverse(part => {
    if (!part.isMesh) return;
    const geom = part.geometry, attr = geom.attributes.position, toProp = toHeld(part);
    const point = i => v().fromBufferAttribute(attr, geom.index ? geom.index.getX(i) : i).applyMatrix4(toProp);
    const tris = [];
    for (let i=0; i<(geom.index?.count ?? attr.count); i+=3) tris.push(new T.Triangle(point(i), point(i+1), point(i+2)));
    assert.ok(tris.length);
    const box = new T.Box3().setFromPoints(tris.flatMap(t => [t.a,t.b,t.c]));
    surfaces.set(part,{box, nearestSq(p,best) {
      if (box.distanceToPoint(p)**2 < best)
        for (const t of tris) best = Math.min(best,t.closestPointToPoint(p,q).distanceToSquared(p));
      return best;
    }});
  });
  const wrap = surfaces.get(binding), shaftBounds = surfaces.get(shaft).box;
  assert.ok(wrap.box.containsPoint(station), 'authored support coordinate is outside native binding');
  const {position, skinIndex, skinWeight} = skin.geometry.attributes;
  const groups = Object.fromEntries(['Palm',...digits].map(d => [d,[]]));
  const labels = skin.skeleton.bones.map(b => b.name === 'LeftHand' ? 'Palm' : digits.find(d => b.name.startsWith('LeftHand'+d)));
  for (let i=0; i<position.count; i++) {
    const votes = {}; let handWeight = 0;
    for (let j=0; j<4; j++) {
      const label = labels[skinIndex.getComponent(i,j)], w = skinWeight.getComponent(i,j);
      if (label && w) { votes[label] = (votes[label] ?? 0)+w; handWeight += w; }
    }
    if (handWeight > .8) groups[Object.keys(votes).sort((a,b) => votes[b]-votes[a])[0]].push(i);
  }
  for (const [d,ids] of Object.entries(groups)) assert.ok(ids.length, `No native ${d} skin samples`);
  return () => {
    assert.ok(held.visible); model.parent.updateMatrixWorld(true); // Refresh attached-mode skin bind inverse too.
    const mat = toHeld(skin), p = v(), minMm = {};
    let nearestBo = Infinity;
    for (const [d,ids] of Object.entries(groups)) {
      let best = Infinity;
      for (const id of ids) {
        skin.getVertexPosition(id,p).applyMatrix4(mat);
        best = wrap.nearestSq(p,best);
        nearestBo = Math.min(nearestBo,best);
        for (const s of surfaces.values()) if (s!==wrap) nearestBo=s.nearestSq(p,nearestBo);
      }
      minMm[d] = mm(Math.sqrt(best)); assert.ok(Number.isFinite(minMm[d]));
    }
    const bone = n => model.getObjectByName(n).getWorldPosition(v());
    const palm = held.worldToLocal(bone('LeftHand').lerp(bone('LeftHandMiddle1'),.72));
    const radial = Math.hypot(palm.x,palm.z);
    const axialOver = Math.max(shaftBounds.min.y-palm.y,0,palm.y-shaftBounds.max.y);
    return {palmMm:palm.toArray().map(mm), radialMm:mm(radial), finiteAxisMm:mm(Math.hypot(radial,axialOver)),
      stationMm:mm(palm.distanceTo(station)), nearestBoMm:mm(Math.sqrt(nearestBo)), minMm};
  };
}

test('Haruki: real mounted bo, both player slots, hydrated stock actions', async t => {
  const def = BY_ID.haruki, visuals = await loadFighters([def,def]);
  assert.equal(pins['art/True3d/haruki/haruki_base.glb'],'d5add07e63f98740e449c8c2ec139800b420c7f44f0123f88a333055e4d4a0fe');
  assert.equal(pins['art/True3d/haruki/weapons/haruki_bo.glb'],fit.sha256);
  const entry = (await localMotions()).find(e => e.gameplay?.fighter === 'haruki' && e.gameplay.move === 'osanowo');
  assert.ok(entry, 'Missing installed Haruki native Osanowo route; refusing fallback');
  const record = await nativeRecord(entry,'haruki');
  const clip = T.AnimationClip.parse(record.clip);
  const input = {cur:{1:{},2:{}}, prev:{}, pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];}, rumble(){}};
  const fx = new Proxy({projectileMesh:() => new T.Group(), dropWeapon:() => assert.fail('generic bo drop')},
    {get:(o,k) => o[k] ?? noop[k]});
  const m = new Match({p1:def,p2:def,training:true,arena:'kakita_garden',cpu:{}},
    {scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,audio:noop,hud:noop,fx});
  const tick = (p1={},p2={}) => {input.prev=input.cur; input.cur={1:p1,2:p2}; m.step();};
  const probes = m.sprites.map(s => makeProbe(s.model)), rows = [];
  function mark(label,phase, indices=[0,1]) {
    for (const i of indices) {
      const f=m.f[i]; assert.equal(f.facing,i===0?1:-1);
      rows.push({label,phase,face:f.facing,pf:m.pf,mf:f.mf,state:f.state,...probes[i]()});
    }
  }
  const neutral = () => {m.f.forEach(f=>f.toNeutral()); m.phase='fight'; m.faceEachOther(); m.render();};
  try {
    await new Promise(setImmediate); // flush the actual Match binding continuations; checked at release below.
    neutral(); mark('first guard','guard');
    for (let i=0;i<18;i++) tick(); mark('settled guard','guard');
    tick({C:true},{C:true});
    for (const f of m.f) {
      const a=f.move; assert.equal(a?.name,'heavy');
      assert.deepEqual([a.startup,a.active,a.recovery,a.total,a.dmg],[16,5,30,51,149.6]);
      assert.ok(Math.abs(a.reach[1]-1.62*1.08*1.6764/1.78)<1e-9);
    }
    for (let frame=1;frame<=51;frame++) {
      tick();
      if (frame===51) {assert.ok(m.f.every(f=>!f.move && f.state==='idle')); break;}
      assert.ok(m.f.every(f=>f.mf===frame && f.move.name==='heavy'));
      if (frame>=17 && frame<=21) {assert.ok(m.f.every(f=>f.isActive())); mark('heavy@'+frame,'strike');}
      if ([22,36,50].includes(frame)) mark('heavy@'+frame,'recovery');
    }
    for (let i=0;i<15;i++) tick(); mark('heavy return','recovery');
    // Actual 236+A from both sides; note both forms relative to the opponent.
    tick({down:true},{down:true}); tick({down:true,right:true},{down:true,left:true});
    tick({right:true,A:true},{left:true,A:true}); assert.ok(m.f.every(f=>f.move?.name==='osanowo'));
    for (let frame=1;frame<=13;frame++) tick();
    await t.test('both hydrated casting arms stay free on the stock fire-release frame',()=>{
      for (const [i,f] of m.f.entries()) {
        assert.equal(f.mf,13); const p=m.projectiles.find(p=>p.owner===f);
        assert.deepEqual([p?.kind,p?.dmg,p?.vx],['fire',85,f.facing*6/60]);
        // An asset request is not proof of playback. Compare the actual free limb
        // to its independent, full-weight source sample on the simulation event.
        for (const name of ['LeftArm','LeftForeArm','LeftHand','LeftHandIndex1']) {
          const tr=clip.tracks.find(track=>track.name===name+'.quaternion');
          const src=new T.Quaternion().fromArray(tr.createInterpolant().evaluate(entry.gameplay.event)).normalize();
          const actual=m.sprites[i].model.getObjectByName(name).quaternion.clone().normalize();
          assert.ok(actual.angleTo(src)<.01, `P${i+1} ${name}: altered/free-hand clip not playing`);
        }
        mark('Osanowo release','free cast',[i]);
        assert.ok(rows.at(-1).nearestBoMm>30, `casting skin within ${rows.at(-1).nearestBoMm} mm of bo`);
      }
    });
    // Guard contact under an actual blocked light (not just the ready stance).
    for (const i of [0,1]) {
      m.startRound(); m.f[0].x=-.37; m.f[1].x=.37; neutral();
      const back=i===0?{left:true}:{right:true};
      for (let k=0;k<20 && m.f[i].state!=='blockstun';k++) {
        const attack=k===0?{A:true}:{}; tick(i===0?back:attack,i===0?attack:back);
      }
      assert.equal(m.f[i].state,'blockstun'); mark('blocked light','guard',[i]);
      // Drain hitstop before setting up the next scenario.
      for(let k=0;k<30 && m.hitstop;k++)tick();
    }
    m.startRound(); neutral();
    await t.test('both stock drops hide the exact bo and proximity pickup restores art and stats',()=>{
      for (const [i,f] of m.f.entries()) {
        assert.deepEqual(f.def.stats,{hp:920,walk:2.4,power:.95,defense:.95});
        const held=m.sprites[i].model.getObjectByName('Held_Bo'), armed=f.weapon;
        assert.deepEqual(armed,{len:1.8,reach:1.62,grip:.5,twoHand:true,speed:0,power:.88,sheath:false});
        m.disarm(f); m.render(); const drop=f.weaponDrop;
        assert.ok(f.disarmed && !held.visible && drop.mesh.parent===m.scene && drop.mesh.userData.liveWeapon);
        held.traverse(part=>{if(part.isMesh)assert.equal(drop.mesh.getObjectByName(part.name)?.geometry,part.geometry);});
        assert.equal(f.weapon.twoHand,false); f.x=drop.x; f.z=drop.z; tick();
        assert.ok(!f.disarmed && held.visible && !f.weaponDrop && !m.drops.length && !drop.mesh.parent);
        assert.equal(f.weapon,armed); assert.equal(f.hp,920);
      }
    });
    if(process.env.HARUKI_TRACE) console.log('HARUKI_JSON '+JSON.stringify({units:'authored prop-local mm',pins,rows}));
    for (const phase of ['guard','strike','recovery']) await t.test(phase+': left palm and opposing digits contact the finite support wrap',()=>{
      // Project screening band, not an anatomical limit: 5 mm from a real triangle
      // for palm, thumb and two non-thumb digits, at the marked support station.
      const bad=rows.filter(r=>r.phase===phase && (r.stationMm>80 || r.minMm.Palm>5 || r.minMm.Thumb>5 ||
        digits.slice(1).filter(d=>r.minMm[d]<=5).length<2));
      assert.equal(bad.length,0,bad.map(r=>`face ${r.face} ${r.label} pf${r.pf}: axis ${r.radialMm}, station ${r.stationMm}, `+
        `wrap min mm ${JSON.stringify(r.minMm)}`).join('\n'));
    });
  } finally {m.dispose();}
});
