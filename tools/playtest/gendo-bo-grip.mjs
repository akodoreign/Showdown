// CPU only, installed native meshes + local records. Run with Node >=24:
// node --test tools/playtest/gendo-bo-grip.mjs
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {test} from 'node:test';
import {freemem} from 'node:os';

const repo = new URL('../../', import.meta.url), three = new URL('vendor/three.module.js', repo).href;
const hash = data => createHash('sha256').update(data).digest('hex');
const pins = {};
registerHooks({resolve(s, ctx, next) {
  if (ctx.parentURL?.endsWith('/game.js?stock-grip') && s==='./live-fighter.js') return {url:new URL('js/live-fighter.js?stock-grip',repo).href,shortCircuit:true};
  return s === 'three' ? {url:three, shortCircuit:true} : next(s, ctx);
}, load(url, ctx, next) {
  const r = next(url, ctx);
  if (url.startsWith(new URL('js/', repo).href) && r.source != null) pins[url.slice(repo.href.length)] = hash(r.source);
  if (url.endsWith('/live-fighter.js?stock-grip')) {
    const source=String(r.source), pattern=/  const grip = gendoBoGrip\(staff\);[\s\S]*?(?=  visual\.dropped = \(\) => dropNativeWeapon\(scene, staff\);)/g;
    assert.equal([...source.matchAll(pattern)].length,1,'stock control not isolated');
    return {...r,source:source.replace(pattern,'  visual.syncEquipment = () => { staff.visible = truncheon.visible = !f.disarmed; };\n')};
  }return r;
}});
const T = await import(three), NativeRequest = globalThis.Request, blobFetch = globalThis.fetch;
Object.assign(globalThis, {
  self:globalThis, location:{href:new URL('index.html', repo).href},
  Request:class extends NativeRequest { constructor(u, opts) { super(typeof u === 'string' ? new URL(u, repo) : u, opts); } },
  ProgressEvent:class {}, createImageBitmap:async () => ({width:1, height:1, close(){}}),
  document:{createElement:() => ({getContext:() => ({createRadialGradient:() => ({addColorStop(){}}), fillRect(){}})})},
  async fetch(req) {
    assert.ok(freemem()>8.3*2**30, 'stop before the 8 GiB RAM floor');
    const u = new URL(req?.url ?? req, repo);
    if (u.protocol === 'blob:') return blobFetch(req);
    assert.ok(u.href.startsWith(repo.href), `Unexpected network request: ${u}`);
    try { const b = readFileSync(u); pins[u.href.slice(repo.href.length)] = hash(b); return new Response(b); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status:404}); }
  }
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {Match:StockMatch}=await import('../../js/game.js?stock-grip');
const {loadFighters} = await import('../../js/live-fighter.js');
const {localMotions, nativeRecord} = await import('../../js/anim/local-motions.js');
const vec=()=>new T.Vector3(), noop=new Proxy({}, {get:()=>()=>0});

// GENDO_GRIP_OUT=<new directory> also saves hashes, phase markers and mesh plates.
// The in-memory control removes only the Gendo grip integration, not the rib fix.
const digits=['Thumb','Index','Middle','Ring','Pinky'];
const out=process.env.GENDO_GRIP_OUT;
if(out)mkdirSync(out,{recursive:true});
const mm=1000, round=x=>Math.round(x*100)/100;
const bodyHash='3ae027c8b0c08cdf625f41f989c0d4918e6366da11bd89228c5e4934827e5204';
function triangles(obj,point,accept=()=>true){
  const geom=obj.geometry, ix=geom.index, result=[];
  for(let k=0;k<(ix?.count??geom.attributes.position.count);k+=3){
    const ids=[0,1,2].map(j=>ix?ix.getX(k+j):k+j);
    if(accept(ids))result.push(new T.Triangle(...ids.map(point)));
  }return result;
}
function build(model){
  const skin=model.getObjectByName('Body_Base'),hand=model.getObjectByName('RightHand'),bo=model.getObjectByName('Held_Bo');
  assert.ok(skin.isSkinnedMesh && bo.parent===hand);
  const bones=skin.skeleton.bones, {position,skinIndex,skinWeight}=skin.geometry.attributes;
  const weights=i=>[0,1,2,3].map(j=>({k:skinIndex.getComponent(i,j),w:skinWeight.getComponent(i,j)})).filter(e=>e.w>0);
  const isFinger=b=>/^RightHand(Thumb|Index|Middle|Ring|Pinky)[1-4]$/.test(b.name);
  const witness=8089, influences=weights(witness),palm=influences.find(({k})=>bones[k]===hand);
  assert.ok(palm.w>.91 && influences.every(({k})=>bones[k]===hand || isFinger(bones[k])));
  const handIds=new Uint8Array(position.count);
  for(let i=0;i<position.count;i++)handIds[i]=weights(i).some(({k,w})=>(bones[k]===hand||isFinger(bones[k])||bones[k].name==='RightForeArm')&&w>.04);
  const toBo=()=>bo.matrixWorld.clone().invert();
  function nativeTris(name){const obj=bo.getObjectByName(name), mat=toBo().multiply(obj.matrixWorld);
    return triangles(obj,i=>vec().fromBufferAttribute(obj.geometry.attributes.position,i).applyMatrix4(mat).multiplyScalar(mm));}
  model.parent.updateMatrixWorld(true);const grip=nativeTris('staff_grip'),shaft=nativeTris('shaft');
  function signed(tris,p){ // Odd/even against finite native triangles, not an enclosing cylinder.
    const ray=new T.Ray(p,vec().set(.938,.091,.334).normalize()),hits=[],q=vec();let dist=Infinity;
    for(const tri of tris){dist=Math.min(dist,tri.closestPointToPoint(p,q).distanceTo(p));
      if(ray.intersectTriangle(tri.a,tri.b,tri.c,false,q))hits.push(p.distanceTo(q));}
    hits.sort((a,b)=>a-b);return hits.filter((d,i)=>!i||d-hits[i-1]>1e-5).length%2?-dist:dist;
  }
  const palmIds=Array.from(handIds.keys()).filter(i=>weights(i).some(({k,w})=>bones[k]===hand&&w>.78));
  const pads=Object.fromEntries(digits.map(d=>[d,[]]));
  for(let i=0;i<position.count;i++)for(const d of digits){
    if(weights(i).reduce((s,{k,w})=>s+(new RegExp('^RightHand'+d+'[234]$').test(bones[k].name)?w:0),0)>.45)pads[d].push(i);
  }
  const tris=triangles(skin,i=>i,ids=>ids.every(i=>handIds[i])).map(t=>[t.a,t.b,t.c]);
  const vertices=[...new Set(tris.flat())], points=[];
  const envelope=tri=>{const pts=tri.flatMap(t=>[t.a,t.b,t.c]);return {low:Math.min(...pts.map(p=>p.y)),high:Math.max(...pts.map(p=>p.y)),r:Math.max(...pts.map(p=>Math.hypot(p.x,p.z)))};};
  const core=envelope(shaft),binding=envelope(grip);
  // Clip to the finite axial extent, project the polygon, test the axis against
  // its interior AND every edge. Positive distance clears all native facets
  // (the polygonal shaft lies inside this strictly conservative cylinder).
  function slice(poly,y,side){const next=[];for(let i=0;i<poly.length;i++){
    const p=poly[i],q=poly[(i+1)%poly.length],a=side*(p.y-y)>=0,b=side*(q.y-y)>=0;
    if(a)next.push(p);if(a!==b)next.push(p.clone().lerp(q,(y-p.y)/(q.y-p.y)));
  }return next;}
  function wholeHand(skinM){
    for(const i of vertices)points[i]=skin.getVertexPosition(i,vec()).applyMatrix4(skinM).multiplyScalar(mm);
    let wood=Infinity,wrap=Infinity;for(const ids of tris){const p=ids.map(i=>points[i]),lo=Math.min(...p.map(v=>v.y)),hi=Math.max(...p.map(v=>v.y));
      for(const shape of [core,binding]){if(hi<shape.low||lo>shape.high)continue;
        let poly=p;if(lo<shape.low)poly=slice(poly,shape.low,1);if(hi>shape.high)poly=slice(poly,shape.high,-1);
        let plus=false,minus=false,rad=Infinity;
        for(let i=0;i<poly.length;i++){
          const a=poly[i],b=poly[(i+1)%poly.length],dx=b.x-a.x,dz=b.z-a.z,cross=a.x*b.z-a.z*b.x;
          plus ||= cross>1e-8;minus ||= cross< -1e-8;
          const u=T.MathUtils.clamp(-(a.x*dx+a.z*dz)/(dx*dx+dz*dz||1),0,1);rad=Math.min(rad,Math.hypot(a.x+u*dx,a.z+u*dz));
        }const gap=(plus&&minus?rad:0)-shape.r;if(shape===core)wood=Math.min(wood,gap);else wrap=Math.min(wrap,gap);
      }
    }return {wood:round(wood),binding:round(wrap),triangles:tris.length};
  }
  function measure(inspectPads=false){
    model.parent.updateMatrixWorld(true);const inv=toBo(), skinM=inv.clone().multiply(skin.matrixWorld);
    const actual=skin.getVertexPosition(witness,vec()).applyMatrix4(skinM).multiplyScalar(mm);
    const bind=vec().fromBufferAttribute(position,witness).applyMatrix4(skin.bindMatrix);
    const center=vec(),reconstructed=vec();let radius=0;
    for(const {k,w} of influences){
      const b=bones[k],local=bind.clone().applyMatrix4(skin.skeleton.boneInverses[k]);
      const mat=inv.clone().multiply(b.matrixWorld),posed=local.clone().applyMatrix4(mat).multiplyScalar(mm);
      reconstructed.addScaledVector(posed,w);
      if(b===hand){center.addScaledVector(posed,w);continue;}
      // With fixed segment translations, any sequence of finger rotations keeps
      // this influence inside a sphere about its proximal knuckle. The weighted
      // sum is enclosed by the sum of these balls (even allowing impossible curls).
      let root=b,length=local.length();while(root.parent!==hand){assert.ok(root.scale.distanceTo(vec().setScalar(1))<1e-6);length+=root.position.length();root=root.parent;}
      assert.ok(root.scale.distanceTo(vec().setScalar(1))<1e-6);
      const s=vec().setFromMatrixScale(mat);assert.ok(Math.abs(s.x-s.y)+Math.abs(s.y-s.z)<1e-7);
      radius+=w*length*s.x*mm;center.addScaledVector(root.getWorldPosition(vec()).applyMatrix4(inv),mm*w);
    }
    assert.ok(actual.distanceTo(reconstructed)<.001,'independent skin sum differs from visible native mesh: '+actual.distanceTo(reconstructed)+' mm');
    assert.ok(center.distanceTo(actual)<=radius+1e-4,'reach bound excludes actual skin');
    const point=o=>o.getWorldPosition(vec()).applyMatrix4(inv).multiplyScalar(mm);
    const tips=Object.fromEntries(digits.map(d=>[d,round(signed(grip,point(hand.getObjectByName('RightHand'+d+'4'))))]));
    let padSurface;
    if(inspectPads){
      const contacts={},stats={};for(const [d,ids] of Object.entries(pads)){
        assert.ok(ids.length,'missing distal '+d+' samples');let nearest=Infinity,deepest=Infinity;contacts[d]=[];
        for(const i of ids){const p=skin.getVertexPosition(i,vec()).applyMatrix4(skinM).multiplyScalar(mm),gap=signed(grip,p);
          nearest=Math.min(nearest,Math.abs(gap));deepest=Math.min(deepest,gap);
          if(gap>=-2&&gap<=5)contacts[d].push(vec().set(p.x,0,p.z).normalize());}
        stats[d]={nearestMm:round(nearest),minimumSignedMm:round(deepest),nearSamples:contacts[d].length};
      }
      const opposed=digits.slice(1).filter(d=>contacts[d].some(n=>contacts.Thumb.some(t=>n.dot(t)<-.35)));
      const palmNearest=Math.min(...palmIds.map(i=>Math.abs(signed(grip,skin.getVertexPosition(i,vec()).applyMatrix4(skinM).multiplyScalar(mm)))));
      padSurface={stats,opposed,palmNearestMm:round(palmNearest)};
    }
    return {wholeHandMm:wholeHand(skinM),...padSurface?{padSurface}:{},palmGripMm:round(signed(grip,actual)),palmWoodMm:round(signed(shaft,actual)),fingerReachRadiusMm:round(radius),
      bestPossibleWoodClearanceUpperMm:round(signed(shaft,center)+radius),bestPossibleGripClearanceUpperMm:round(signed(grip,center)+radius),
      primaryGripTipMm:tips,palmMm:actual.toArray().map(round),unitToWorld:vec().setFromMatrixScale(bo.matrixWorld).x};
  }
  function photo(label){if(!out)return;model.parent.updateMatrixWorld(true);const mat=toBo().multiply(skin.matrixWorld), cache=new Map();
    const skinTriangles=triangles(skin,i=>{if(!cache.has(i))cache.set(i,skin.getVertexPosition(i,vec()).applyMatrix4(mat).multiplyScalar(mm));return cache.get(i);},ids=>ids.every(i=>handIds[i]));
    // Wrist-local matched cameras; actual triangle depth, untextured skin + staff.
    const views=[[.15,.22,1],[-.46,.16,-1]], w=420,h=420, buffer=Buffer.alloc(2*w*h*3);
    for(const [i,view] of views.entries()){
      const eye=vec().fromArray(view).normalize(),right=vec().set(0,1,0).cross(eye).normalize(),up=eye.clone().cross(right);
      const depth=new Float32Array(w*h).fill(-Infinity),project=p=>[w/2+p.dot(right)*1.74,h/2-p.dot(up)*1.74,p.dot(eye)];
      for(let y=0;y<h;y++)for(let x=0;x<w;x++){const o=(y*w*2+i*w+x)*3;buffer.set([29,34,42],o);}
      const surfaces=[[skinTriangles,[215,155,122]]];if(bo.visible)surfaces.push([shaft,[151,105,60]],[grip,[101,135,150]]);
      for(const [tris,color] of surfaces)for(const tri of tris){
        const [a,b,c]=[tri.a,tri.b,tri.c].map(project),cross=(x,y,u,v)=>x*v-y*u;
        const den=cross(b[0]-a[0],b[1]-a[1],c[0]-a[0],c[1]-a[1]);if(Math.abs(den)<1e-8)continue;
        const norm=tri.getNormal(vec());const light=.42+.58*Math.abs(norm.dot(vec().set(.28,.49,1).normalize()));
        const rgb=color.map(v=>Math.round(v*light));
        for(let y=Math.max(0,Math.floor(Math.min(a[1],b[1],c[1])));y<=Math.min(h-1,Math.ceil(Math.max(a[1],b[1],c[1])));y++)for(let x=Math.max(0,Math.floor(Math.min(a[0],b[0],c[0])));x<=Math.min(w-1,Math.ceil(Math.max(a[0],b[0],c[0])));x++){
          const dx=x+.5-a[0],dy=y+.5-a[1],u=cross(dx,dy,c[0]-a[0],c[1]-a[1])/den,v=cross(b[0]-a[0],b[1]-a[1],dx,dy)/den;
          if(u<0||v<0||u+v>1)continue;const z=a[2]+u*(b[2]-a[2])+v*(c[2]-a[2]);if(z<=depth[y*w+x])continue;
          depth[y*w+x]=z;buffer.set(rgb,(y*w*2+i*w+x)*3);
        }
      }
    }writeFileSync(out+'/'+label+'.ppm',Buffer.concat([Buffer.from(`P6\n${2*w} ${h}\n255\n`),buffer]));
  }
  return {bo,hand,measure,photo};
}

test('Gendo guard, Heavy, disarm and pickup: right hand on finite primary grip',async()=>{
  assert.ok(freemem()>9*2**30);const defs=[BY_ID.gendo,BY_ID.yasurugi],visuals=await loadFighters(defs),rows=[];
  assert.equal(pins['art/True3d/gendo/gendo_base.glb'],bodyHash);
  assert.equal(pins['art/True3d/gendo/weapons/gendo_bo.glb'],'f87bb70eeb99351ef5c8c7e1c176d14931c34ee2f0a68d1b12caab43f63abc69');
  for(const version of ['stock','installed'])for(const face of [1,-1])for(const hit of [false,true]){
    const random=Math.random;let seed=0x17123;Math.random=()=>((seed=(Math.imul(1664525,seed)+1013904223)>>>0)/4294967296); // stock drop X/Z uses random spread
    const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
    const NativeMatch=version==='stock'?StockMatch:Match;const m=new NativeMatch({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},{scene:new T.Scene(),camera:new T.PerspectiveCamera(),visuals,input,fx:noop,audio:noop,hud:noop});
    try{
      const intro=(await localMotions()).find(e=>e.role==='elder-intro');assert.equal((await nativeRecord(intro,'gendo')).targetSha256,bodyHash);await new Promise(setImmediate);
      const [a,b]=m.f,tick=(heavy=false)=>{input.prev=input.cur;input.cur={1:{C:heavy},2:{}};m.step();};
      m.startRound();m.phase='fight';m.pf=100;m.hitstop=m.slow=m.freeze=m.time=0;m.f.forEach(f=>f.toNeutral());
      a.x=-face*(hit?.39:2.2);b.x=face*(hit?.39:2.2);a.facing=face;b.facing=-face;m.render();
      const {bo,hand,measure,photo}=build(m.sprites[0].model);
      const model=m.sprites[0].model,protectedBones=[];model.traverse(n=>{if(n.isBone&&!n.name.startsWith('RightHand'))protectedBones.push(n);});
      const free=[];hand.traverse(n=>{if(n.isBone)free.push(n);});
      const mark=phase=>{assert.equal(a.facing,face);model.parent.updateMatrixWorld(true);
        const marks={bo:bo.matrixWorld.toArray(),jitte:model.getObjectByName('Held_Jitte').matrixWorld.toArray(),wrist:hand.matrixWorld.toArray(),
          // All untouched bones, including the entire left arm/digit chain.
          protected:hash(JSON.stringify(protectedBones.map(n=>n.matrixWorld.toArray()))),
          free:!bo.visible?hash(JSON.stringify(free.map(n=>n.matrixWorld.toArray()))):null};
        rows.push({version,hit,phase,face,pf:m.pf,mf:a.mf,state:a.state,held:bo.visible,hp:[a.hp,b.hp],stop:m.hitstop,marks,...bo.visible?measure(true):{}});};
      mark('first guard');for(let i=0;i<23;i++)tick();mark('guard');if(!hit)photo(`guard-${face}-${version}`);
      tick(true);assert.equal(a.move?.name,'heavy');const mdata=a.move;
      while(a.move){mark(a.isActive()?'heavy active':a.mf>mdata.startup+mdata.active?'heavy recovery':'heavy startup');if(!hit&&(a.mf===19||a.mf===36))photo(`heavy-mf${a.mf}-${face}-${version}`);tick();}
      assert.equal(b.hp<1000,hit);assert.equal(a.state,'idle');mark('return');
      const original=a.weapon;m.disarm(a);m.render();assert.ok(a.disarmed&&!bo.visible&&a.weaponDrop.mesh.userData.liveWeapon);mark('disarm');
      const drop=a.weaponDrop;a.x=-face*2.4;b.x=face*2.4;
      for(let t=0;t<12;t++){tick();assert.ok(a.disarmed&&!bo.visible);mark('empty');}
      if(!hit)photo(`disarmed-${face}-${version}`);a.toNeutral();a.x=drop.x;a.z=drop.z;tick();assert.ok(!a.disarmed&&bo.visible&&!drop.mesh.parent&&a.weapon===original);mark('pickup');if(!hit)photo(`pickup-${face}-${version}`);
      // Back input against a real light; neutral ready stance alone is not blockstun.
      a.x=-face*.37;b.x=face*.37;a.toNeutral();b.toNeutral();
      for(let i=0;i<25 && a.state!=='blockstun';i++){
        input.prev=input.cur;input.cur={1:face===1?{left:true}:{right:true},2:i===0?{A:true}:{}};m.step();}
      assert.equal(a.state,'blockstun');mark('blocked light');
    }finally{m.dispose();Math.random=random;}
  }
  if(out)writeFileSync(out+'/trace.json',JSON.stringify({units:'authored bo-local mm; negative is inside; distal joints are not skin',witness:'Body_Base vertex 8089',pins,rows},null,2));
  const stock=rows.filter(r=>r.version==='stock'),installed=rows.filter(r=>r.version==='installed'),held=installed.filter(r=>r.held);
  assert.equal(stock.length,installed.length);let maxTipM=0,maxMatrix=0,maxWristM=0;
  for(let i=0;i<stock.length;i++){
    const {marks:a, ...s}=stock[i],{marks:b,...c}=installed[i];
    for(const k of ['phase','face','hit','pf','mf','state','held','hp','stop'])assert.deepEqual(c[k],s[k],k);
    assert.equal(b.protected,a.protected,'unrelated bone moved');assert.deepEqual(b.jitte,a.jitte);assert.equal(b.free,a.free,'disarmed hand differs from native');
    const A=new T.Matrix4().fromArray(a.bo),B=new T.Matrix4().fromArray(b.bo);
    for(const y of [-.66,0,1.14])maxTipM=Math.max(maxTipM,vec().set(0,y,0).applyMatrix4(A).distanceTo(vec().set(0,y,0).applyMatrix4(B)));
    maxMatrix=Math.max(maxMatrix,...a.bo.map((v,k)=>Math.abs(v-b.bo[k])));
    maxWristM=Math.max(maxWristM,vec().fromArray(a.wrist,12).distanceTo(vec().fromArray(b.wrist,12)));
  }
  console.log({compared:stock.length,maxTipM,maxMatrix,maxWristM});assert.ok(maxTipM<1e-9&&maxMatrix<1e-9&&maxWristM<1e-9,'native staff path or wrist position changed');
  assert.ok(stock.filter(r=>r.held).every(r=>r.bestPossibleWoodClearanceUpperMm< -1),'stock palm obstruction not reproduced');
  for(const face of [1,-1])for(const hit of [true,false])assert.equal(new Set(held.filter(r=>r.face===face&&r.hit===hit&&r.phase.startsWith('heavy')).map(r=>r.mf)).size,51);
  for(const r of held){const tag=`${r.phase}, mf ${r.mf}, facing ${r.face} hit ${r.hit}`;
    assert.ok(r.palmWoodMm>=-1,`palm crosses shaft: ${tag}`);
    assert.ok(r.padSurface.palmNearestMm<=5,`palm lost the binding: ${tag} ${r.padSurface.palmNearestMm}`);
    assert.ok(r.padSurface.opposed.length>=2,`thumb must oppose at least two distal fingers: ${tag}`);
    assert.ok(Object.values(r.padSurface.stats).every(s=>s.minimumSignedMm>=-3),`distal skin penetrates binding: ${tag}`);
    assert.ok(r.wholeHandMm.wood>0 && r.wholeHandMm.binding>0,`continuous hand surface intersects staff: ${tag}; ${JSON.stringify(r.wholeHandMm)}`);
  }
});

