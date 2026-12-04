// Node >=24. Run at repo root: node tools/playtest/yasurugi-rib-skin.mjs
// YAS_RIB_STOCK=1: expected red, suppress only the Yasurugi fit in memory.
// YAS_RIB_PREVIEW=1: exercise the exact proposed shared hook prior to integration.
// YAS_RIB_OUT: existing directory outside checkout for hashes, traces and posed skin.
// No WebGL, sockets, stage, image decoding, FX or gameplay modifications.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const repo=new URL('../../',import.meta.url),three=new URL('vendor/three.module.js',repo).href;
const sha=v=>createHash('sha256').update(v).digest('hex'),pins={};
registerHooks({resolve(s,c,next){return s==='three'?{url:three,shortCircuit:true}:next(s,c);},load(u,c,next){const r=next(u,c);if(u.startsWith(repo.href+'js/')&&r.source!=null)pins[u.slice(repo.href.length)]=sha(r.source);
 // Isolate the earlier donor when checking its specific historical red. Later
 // opponent gaze reacts to its club strike; keep it in the installed gates.
 if((process.env.YAS_RIB_ISOLATE==='1'||process.env.YAS_RIB_STOCK==='1') && u===repo.href+'js/game.js')return {...r,source:String(r.source).replace('applyYasurugiChestCap(this);','').replace('applyOpponentGaze(this);','')};
 // The later seated-hand IK follows the corrected ribs. Isolate it too
 // for the original donor's local-arm invariant, not the installed skin gate.
 if((process.env.YAS_RIB_ISOLATE==='1'||process.env.YAS_RIB_STOCK==='1') && u===repo.href+'js/anim/stowed-arm.js')return {...r,source:String(r.source).replace('yasurugi:.17,','')};
 if(u===repo.href+'js/anim/native-motion.js'){const original=String(r.source),call='if (upperBody) fitYasurugiRibTracks(clip, record);',binding="import { fitYasurugiRibTracks } from './yasurugi-rib-fit.js';",stock=process.env.YAS_RIB_STOCK==='1',preview=process.env.YAS_RIB_PREVIEW==='1';let source=original;
   if(stock&&source.includes(call))source=source.replace(call,'');
   if(preview&&!stock&&!source.includes(call)){const token='const clip = THREE.AnimationClip.parse(record.clip);';assert.equal(source.split(token).length,2);source=binding+'\n'+source.replace(token,token+'\n  '+call);}
   return {...r,source};}return r;}});
const T=await import(three),nativeFetch=fetch,Req=Request;
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},Request:class extends Req{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},async fetch(req){assert.ok(freemem()>8.4*2**30,'RAM floor');const u=new URL(req?.url??req,repo);if(u.protocol==='blob:')return nativeFetch(req);assert.ok(u.href.startsWith(repo.href));try{const b=readFileSync(u);pins[u.href.slice(repo.href.length)]=sha(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js'),{loadFighters}=await import('../../js/live-fighter.js');
const v=()=>new T.Vector3(), noop=new Proxy({},{get:()=>()=>0}),q=(a,p)=>a[Math.floor((a.length-1)*p)],out=process.env.YAS_RIB_OUT;
if(out){const rel=relative(fileURLToPath(repo),resolve(out));assert.ok(isAbsolute(rel)||rel.startsWith('..'+sep),'Evidence must be outside checkout');}
const defs=[BY_ID.yasurugi,BY_ID.sachiko],visuals=await loadFighters(defs),rows=[];
function surface(mesh){const g=mesh.geometry,pos=g.attributes.position,h=g.boundingBox.max.y-g.boundingBox.min.y,lo=g.boundingBox.min.y;
 const base=[],posed=[],allow=[],ids=[],edges=[],seen=new Set(),central=[],landmarks=[];for(let i=0;i<pos.count;i++){const p=v().fromBufferAttribute(pos,i);base[i]=p;const y=(p.y-lo)/h;central[i]=y>.55&&y<.73&&Math.abs(p.x+.0066*h)<.092*h;allow[i]=y>.435&&y<.82&&Math.abs(p.x+.0066*h)<.146*h;if(allow[i]){ids.push(i);posed[i]=v();}}
 for(let j=0;j<g.index.count;j+=3)for(let k=0;k<3;k++){const i=g.index.getX(j+k),n=g.index.getX(j+(k+1)%3);if(!allow[i]||!allow[n])continue;const a=Math.min(i,n),b=Math.max(i,n),key=a*pos.count+b;if(seen.has(key))continue;seen.add(key);const d=base[a].distanceTo(base[b]);if(d>.0005*h)edges.push([a,b,d]);}
 for(const x of [-.06,0,.06])for(const sign of [-1,1]){const pair=[];for(const y of [.565,.694]){const near=ids.filter(i=>Math.abs(base[i].x/h+.0066-x)<.017&&Math.abs((base[i].y-lo)/h-y)<.008);assert.ok(near.length);pair.push(near.sort((a,b)=>sign*(base[b].z-base[a].z))[0]);}landmarks.push(pair);}
 return ()=>{for(const i of ids)mesh.getVertexPosition(i,posed[i]).applyMatrix4(mesh.matrixWorld);const ratios=[],vertical=[],collar=[];let worst=0,witness;for(const [a,b,d] of edges){const dist=posed[a].distanceTo(posed[b]),r=dist/d;if(!central[a]||!central[b]){collar.push(r);continue;}ratios.push(r);if(Math.abs(base[a].y-base[b].y)>.7*d)vertical.push(r);if(dist-d>worst){worst=dist-d;witness=[a,b,d,dist];}}
 ratios.sort((a,b)=>a-b);vertical.sort((a,b)=>a-b);collar.sort((a,b)=>a-b);return {edges:ratios.length,collar99:q(collar,.99),collarMax:collar.at(-1),span:landmarks.map(([a,b])=>posed[a].distanceTo(posed[b])/base[a].distanceTo(base[b])),p01:q(ratios,.01),p95:q(ratios,.95),p99:q(ratios,.99),vertical99:q(vertical,.99),worst,witness};};}
// The torso mask is selected in bind space at .55–.73 of standing height.
// Six independent surface pairs span the abdomen and lower ribs at the front
// and back. All comparisons use actual posed GLB vertices, not bone lengths.
for (const face of [1,-1]) {
  const input={cur:{1:{},2:{}},prev:{},pressed(p,b){return !!this.cur[p][b]&&!this.prev[p]?.[b];},rumble(){}};
  const m=new Match({p1:defs[0],p2:defs[1],training:true,cpu:{},rounds:1,timer:0},
    {visuals,input,scene:new T.Scene(),camera:new T.PerspectiveCamera(),audio:noop,hud:noop,fx:noop});
  try {
    for(let i=0;i<5;i++)await new Promise(setImmediate);
    m.phase='fight';m.pf=100;m.f.forEach(f=>f.toNeutral());
    const [a,b]=m.f,vis=m.sprites[0],model=vis.model,mesh=model.getObjectByName('Body_Base');
    const bones=mesh.skeleton.bones,metric=surface(mesh),other=m.sprites[1].model.getObjectByName('Body_Base');
    const gear=['Held_Katana','Hip_Saya'].map(n=>model.getObjectByName(n));
    const localHash=group=>sha(JSON.stringify(group.map(b=>b.matrix.toArray())));
    const worldHash=group=>sha(JSON.stringify(group.map(b=>b.matrixWorld.toArray())));
    const place=d=>{a.x=-face*d;b.x=face*d;a.facing=face;b.facing=-face;};place(.39);m.render();
    const snapshots=new Set();
    function tick(label,k1={},k2={}) {
      input.prev=input.cur;input.cur={1:k1,2:k2};m.step();vis.root.updateMatrixWorld(true);
      m.sprites[1].root.updateMatrixWorld(true);
      const probe=metric();
      rows.push({face,label,state:a.state,sf:a.sf,mf:a.mf,pf:m.pf,role:a.visualHitRole,other:b.move?.name,probe,
        quat:['Spine','Spine1','Spine2'].map(n=>model.getObjectByName(n).quaternion.toArray()),
        wrists:['Left','Right'].map(side=>model.getObjectByName(side+'Hand').getWorldPosition(v()).toArray()),
        joints:worldHash(bones),otherJoints:worldHash(other.skeleton.bones),otherCore:worldHash(other.skeleton.bones.filter(b=>!/Arm|Hand|Shoulder/.test(b.name))),
        limbLocal:localHash(bones.filter(b=>/Arm|Hand/.test(b.name))),
        feet:worldHash(bones.filter(b=>/UpLeg|Leg|Foot|Toe|Hips/.test(b.name))),
        gear:gear.map(o=>o.matrixWorld.toArray()),visible:gear.map(o=>o.visible),
        combat:sha(JSON.stringify([m.hitstop,m.pf,...m.f.map(f=>[f.state,f.sf,f.mf,f.hp,f.stun,f.x,f.y,f.z,f.facing,f.hurtbox(),f.isActive()?f.hitbox():null])]))});
      if(out && !snapshots.has(label) && (label==='idle'?a.sf===23:a.state==='hitstun'&&a.sf===6)) {
        snapshots.add(label);
        // World-relative coordinates at one common scale, not a reconstructed pose.
        const vertices=new Float32Array(3*mesh.geometry.attributes.position.count),at=v();
        for(let i=0;i<vertices.length/3;i++){mesh.getVertexPosition(i,at).applyMatrix4(mesh.matrixWorld);at.x-=a.x;at.z-=a.z;at.toArray(vertices,3*i);}
        writeFileSync(join(out,`${label}-${face}.f32`),Buffer.from(vertices.buffer));
      }
    }
    for(let i=0;i<24;i++)tick('idle');
    for(const [label,keys] of [['standing',{B:true}],['side',{C:true}],['low',{down:true,B:true}]]) {
      place(.39);tick(label,{},keys);for(let i=0;i<75;i++)tick(label);
    }
    place(2.2);
    for(const [label,keys] of [['crouch',{down:true}],['walk',{[face>0?'right':'left']:true}],['own-heavy',{C:true}],['kick',{D:true}]]) {
      const hold=label==='crouch'||label==='walk';tick(label,keys);for(let i=0;i<(hold?8:60);i++)tick(label,hold?keys:{});
    }
  } finally {m.dispose();}
}
visuals.dispose();
// Key-level guarantee, independent of Mixer's interpolation and Match blending.
const {fitYasurugiRibTracks}=await import('../../js/anim/yasurugi-rib-fit.js');
for(const folder of ['great-sword--great-sword-idle','big-side-hit','kick-to-the-groin','reaction','fighting-idle']) {
  const rec=JSON.parse(readFileSync(new URL(`js/anim/local-motions-pack/${folder}/yasurugi.json`,repo)));
  const before=T.AnimationClip.parse(rec.clip),after=T.AnimationClip.parse(rec.clip),allowed=folder!=='fighting-idle';
  assert.equal(fitYasurugiRibTracks(after,rec),allowed);
  const spine=/^Spine[12]?\.quaternion$/;
  for(let i=0;i<after.tracks.length;i++) {
    const a=after.tracks[i],b=before.tracks[i];assert.deepEqual(a.times,b.times);
    if(!allowed||!spine.test(a.name))assert.deepEqual(a.values,b.values);
  }
  const chain=clip=>['Spine','Spine1','Spine2'].map(n=>clip.tracks.find(t=>t.name===n+'.quaternion'));
  const product=(tracks,i)=>tracks.reduce((p,t)=>p.multiply(new T.Quaternion().fromArray(t.values,4*i).normalize()),new T.Quaternion());
  const old=chain(before),fitted=chain(after);
  for(let i=0;i<old[0].times.length;i++)assert.ok(product(old,i).angleTo(product(fitted,i))<1e-6,'changed keyed chest orientation');
}
assert.equal(pins['art/True3d/yasurugi/yasurugi_base.glb'],'2a8d062e2fd43479be4e323cc14c479076e9fe8faa84b1858ae5139aa3d48faf');
const digest=r=>[r.face,r.label,r.state,r.sf,r.mf,r.pf,r.other??null,r.role??null,r.feet,r.otherCore,r.combat,...r.visible];
const slim=r=>({d:digest(r),gear:r.gear.flat(),joints:r.joints,opponent:r.otherJoints,limb:r.limbLocal,wrists:r.wrists,probe:r.probe});
if(out)writeFileSync(join(out,'trace.json'),JSON.stringify({pins,rows}));
const inspect=(face,label)=>rows.filter(r=>r.face===face&&r.label===label&&(label==='idle'?r.sf>=10:r.state==='hitstun'));
if(process.env.YAS_RIB_CHILD==='1'){
  for(const face of [1,-1])for(const label of ['idle','standing','side','low'])assert.ok(Math.max(...inspect(face,label).map(r=>r.probe.span[3]))>1.68,'lost stock red');
  console.log('STOCK '+JSON.stringify(rows.map(slim)));
} else {
  const gates=[];
  for(const face of [1,-1])for(const label of ['idle','standing','side','low']) {
    const rr=inspect(face,label),peak=field=>Math.max(...rr.map(field));assert.ok(rr.length>10);
    if(label!=='idle')assert.ok(rr.some(r=>r.sf===6) && rr.every(r=>r.role===(label==='standing'?'standing-reaction':label+'-reaction')));
    const span=peak(r=>r.probe.span[3]),p99=peak(r=>r.probe.p99);
    console.log(`face ${face} ${label}: peak front span ${span.toFixed(3)}x bind, p99 triangle edge ${p99.toFixed(3)}x`);
    if(span>=1.35||p99>=2.6)gates.push(`${face} ${label}: span=${span} p99=${p99}`);
  }
  assert.deepEqual(gates,[],'front abdomen-to-rib skin is stretching');
  if(!process.env.YAS_RIB_ISOLATE && !process.env.YAS_RIB_STOCK){
    // Installed gates above include the newer Match cap. Run the donor A/B
    // with only that final layer omitted on BOTH arms so it cannot mask red.
    const donor=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{stdio:'inherit',env:{...process.env,YAS_RIB_ISOLATE:'1',YAS_RIB_OUT:''}});
    assert.equal(donor.status,0,'isolated donor A/B');process.exit(0);
  }
  const baseline=spawnSync(process.execPath,[fileURLToPath(import.meta.url)],{encoding:'utf8',maxBuffer:8*1024*1024,
    env:{...process.env,YAS_RIB_STOCK:'1',YAS_RIB_PREVIEW:'',YAS_RIB_CHILD:'1',YAS_RIB_OUT:''}});
  assert.equal(baseline.status,0,baseline.stderr||baseline.stdout.slice(-500));
  const stock=JSON.parse(baseline.stdout.slice(baseline.stdout.indexOf('STOCK ')+6));assert.equal(rows.length,stock.length);
  let gearDelta=0,handDelta=0,sameLocal=0;
  rows.forEach((r,i)=>{const s=stock[i],d=slim(r);assert.deepEqual(d.d,s.d,'combat, lower body, opponent core, equipment visibility');
    gearDelta=Math.max(gearDelta,...d.gear.map((v,j)=>Math.abs(v-s.gear[j])));
    handDelta=Math.max(handDelta,...d.wrists.map((v,j)=>Math.hypot(...v.map((x,k)=>x-s.wrists[j][k]))));
    assert.equal(d.limb,s.limb,'Yasurugi local arm/hand poses');sameLocal++;
    // Sachiko aims her club at the actual opponent chest. Her arm world transforms
    // may change while that fitting is active, not the remaining skeleton or combat.
    if(!['standing','side'].includes(r.label))assert.equal(d.opponent,s.opponent,'unaffected opponent');
    if((r.label==='own-heavy'&&r.state==='attack')||r.state==='walk'||(r.state==='crouch'&&rows[i+1]?.state!=='crouch'))assert.equal(d.joints,s.joints,'unaffected settled pose');
  });
  assert.ok(gearDelta<1e-6,`equipment moved: ${gearDelta}`);
  console.log(`${rows.length} matched rendered CPU steps; maximum gear matrix delta ${gearDelta}, hand world delta ${handDelta.toFixed(4)}m, identical local arm matrices ${sameLocal}/${rows.length}`);
}
