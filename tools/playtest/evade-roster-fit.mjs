// Run at repo root: node tools/playtest/evade-roster-fit.mjs [actor-id]
// Optional: EVADE_QA_OUT=<new directory outside checkout> for per-actor JSON and labeled vertex-projection SVG sheets.
// Node 24+; socketless installed native playback. Drives Fighter.update intents; no physical input, AI, pixels, texture decode or GPU.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import {registerHooks} from 'node:module';
import {freemem} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {setImmediate as yieldTurn} from 'node:timers/promises';

const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
const sha=b=>createHash('sha256').update(b).digest('hex');
const out=process.env.EVADE_QA_OUT && path.resolve(process.env.EVADE_QA_OUT);
if(out){
  const rel=path.relative(fileURLToPath(repo),out);
  assert.ok(path.isAbsolute(rel) || rel==='..' || rel.startsWith('..'+path.sep),'Evidence must be outside checkout');
  await mkdir(out,{recursive:true});
}
let leastRAM=Infinity;
function ram(reserve=0){const gb=freemem()/2**30;leastRAM=Math.min(leastRAM,gb);assert.ok(gb>=8+reserve,`RAM gate: ${gb.toFixed(2)} GiB free`);}
ram(.5);
const moduleHashes={}, assets={}, targetFor=new WeakMap();
registerHooks({resolve(spec,ctx,next){return spec==='three'?{url:three,shortCircuit:true}:next(spec,ctx);},
  load(url,ctx,next){const m=next(url,ctx);if(url.startsWith(repo.href+'js/') && m.source!=null)moduleHashes[url.slice(repo.href.length)]=sha(m.source);return m;}});
const T=await import(three), NativeRequest=globalThis.Request, nativeFetch=globalThis.fetch;
let pending=0,revision=0,observed=null;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},ProgressEvent:class{},
  Request:class extends NativeRequest{constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  async fetch(req){const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return nativeFetch(req);
    assert.ok(url.href.startsWith(repo.href));const key=decodeURIComponent(url.href.slice(repo.href.length));pending++;revision++;
    try{const buf=await readFile(url);assets[key]=sha(buf);const response=new Response(buf);
      if(key.endsWith('.json'))response.json=async()=>{const row=JSON.parse(buf);if(row.clip && row.targetSha256){targetFor.set(row.clip,key);for(const t of row.clip.tracks)targetFor.set(t,key);}return row;};
      return response;
    }catch(e){if(e.code==='ENOENT')return new Response(null,{status:404});throw e;}finally{pending--;}
  }});
// Passive observation: run the original Three interpolant and return its exact value.
// Only record actual sample calls, not just fetches or successful bindings.
const parse=T.AnimationClip.parse;
T.AnimationClip.parse=function(json){const clip=parse.call(this,json),key=targetFor.get(json)??targetFor.get(json.tracks?.[0]);
  const track=clip.tracks.find(t=>t.name==='Spine.quaternion');
  if(key && track){const create=track.createInterpolant;track.createInterpolant=function(...args){const i=create.apply(this,args),evalAt=i.evaluate;
    i.evaluate=function(t){observed?.push([key,t]);return evalAt.call(this,t);};return i;};}return clip;};
async function hydrate(){for(let stable=0;stable<3;){const r=revision;await yieldTurn();stable=(!pending && r===revision)?stable+1:0;}}
const {ROSTER}=await import('../../js/roster.js');
const {Fighter}=await import('../../js/fighter.js');
const {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const {EVADE}=await import('../../js/evasion.js');
const rnd=n=>Math.round(n*1e5)/1e5;
const gear={natsuko:['Held_Yari'],gendo:['Held_Bo','Held_Jitte'],haruki:['Held_Bo'],sachiko:['Held_Tetsubo'],katsuo:['Held_Nodachi'],mitsue:['Held_Tanto','Hip_Saya'],chihaya:['Held_Kodachi','Hip_Saya']};
for(const id of ['shizue','yasurugi','sayo','shogen'])gear[id]=['Held_Katana','Hip_Saya'];
const landmarks=['Hips','Head','Spine2',...['Left','Right'].flatMap(s=>['Arm','ForeArm','Hand','UpLeg','Leg','Foot','ToeBase'].map(n=>s+n))];
const v=new T.Vector3(),w=new T.Vector3();
const rms=(a,b)=>Math.sqrt(a.reduce((n,x,i)=>n+(x-b[i])**2,0)/(a.length/3));
function drawable(o){for(let n=o;n;n=n.parent)if(!n.visible)return false;return true;}
function propFloor(objects){let min=Infinity;for(const o of objects)o.traverseVisible(mesh=>{if(!mesh.isMesh || !drawable(mesh))return;
  const pos=mesh.geometry.attributes.position;for(let i=0;i<pos.count;i++){mesh.getVertexPosition(i,v).applyMatrix4(mesh.matrixWorld);min=Math.min(min,v.y);}});assert.ok(Number.isFinite(min),'nonfinite or empty prop');return min;}
function makeProbe(mesh,idleMax,learning=false){const pos=mesh.geometry.attributes.position,idx=mesh.geometry.index,verts=new Float64Array(3*pos.count);
  const edges=[],seen=new Set();for(let t=0;t<(idx?.count??pos.count);t+=3)for(let j=0;j<3;j++){
    const a=idx?idx.getX(t+j):t+j,b=idx?idx.getX(t+(j+1)%3):t+(j+1)%3,k=Math.min(a,b)*pos.count+Math.max(a,b);if(seen.has(k))continue;seen.add(k);
    const len=v.fromBufferAttribute(pos,a).distanceTo(w.fromBufferAttribute(pos,b));edges.push([a,b,len]);}
  return function sample(f,full){let min=Infinity,lowVertex=-1,max=-Infinity,off=0,excess=0,added=0,witness=null,idleWitness=null;const stride=full?1:Math.max(1,Math.floor(pos.count/400));
    for(let i=0;i<pos.count;i+=stride){mesh.getVertexPosition(i,v).applyMatrix4(mesh.matrixWorld);assert.ok(Number.isFinite(v.x+v.y+v.z),`nonfinite Body_Base vertex ${i}`);
      if(v.y<min){min=v.y;lowVertex=i;}max=Math.max(max,v.y);off=Math.max(off,Math.hypot(v.x-f.x,v.z-f.z));if(full)v.toArray(verts,i*3);}
    const joint=i=>{const {skinWeight:wt,skinIndex:ix}=mesh.geometry.attributes;let best=0;for(let j=1;j<4;j++)if(wt.getComponent(i,j)>wt.getComponent(i,best))best=j;return mesh.skeleton.bones[ix.getComponent(i,best)].name;};
    if(full)for(let j=0;j<edges.length;j++){const [a,b,rest]=edges[j],d=v.fromArray(verts,3*a).distanceTo(w.fromArray(verts,3*b));
      if(learning)idleMax[j]=Math.max(idleMax[j]??0,d);
      if(d>3*rest && d-rest>excess){excess=d-rest;witness=[a,b,rnd(rest),rnd(d),joint(a),joint(b)];}
      if(d>3*rest && d-Math.max(rest,idleMax[j])>added){added=d-Math.max(rest,idleMax[j]);idleWitness=[a,b,rnd(rest),rnd(idleMax[j]),rnd(d),joint(a),joint(b)];}}
    return {full,min:rnd(min),floorWitness:[lowVertex,joint(lowVertex)],max:rnd(max),offset:rnd(off),stretch:rnd(excess),edge:witness,addedStretch:rnd(added),vsStockEdge:idleWitness};};}
// Diagnostic sheet, not framebuffer evidence: project the actual deformed vertex cloud
// (body cyan, mounted art amber, >1 cm below floor red) in a fixed arena-side view.
function silhouette(a,h,label,col,row){
  const W=178,H=145,scale=78/h,floor=102,pix=new Uint8Array(W*H),depth=new Float32Array(W*H).fill(-Infinity);
  function draw(mesh,gear){const pos=mesh.geometry.attributes.position;for(let n=0;n<pos.count;n++){
    mesh.getVertexPosition(n,v).applyMatrix4(mesh.matrixWorld);const x=Math.round(W/2+scale*(v.x-a.f.x)),y=Math.round(floor-scale*v.y);
    if(x<0 || y<0 || x>=W || y>=H)continue;const p=y*W+x;if(v.z<depth[p])continue;
    depth[p]=v.z;pix[p]=v.y<-.01?3:gear?2:1;
  }}draw(a.mesh,false);for(const obj of a.props)obj.traverseVisible(m=>{if(m.isMesh)draw(m,true);});
  const strokes=['','','',''];for(let y=0;y<H;y++)for(let x=0;x<W;){const k=pix[y*W+x];let end=x+1;while(end<W && pix[y*W+end]===k)end++;
    if(k)strokes[k]+=`M${x} ${y}h${end-x}`;x=end;}
  return `<g transform="translate(${col*(W+2)} ${row*(H+2)+25})"><path d="M0 ${floor}h${W}" stroke="#617084"/>`+
    [1,2,3].map((k,i)=>`<path d="${strokes[k]}" stroke="${['#89cedb','#ffc46b','#ff5e69'][i]}"/>`).join('')+
    `<text x="4" y="14">${label}</text></g>`;
}
function expected(kind,dir){return kind==='roll'?'downloads--running-dive-roll-b46b9a1f49':`pro-longbow--standing-dodge-${dir>0?'right':'left'}`;}
const roster=ROSTER.filter(f=>!process.argv[2]||f.id===process.argv[2]);assert.equal(ROSTER.length,15);assert.ok(roster.length,'unknown actor');
const summary=[];
for(const def of roster){ram(.5);const sheet=[];const result={id:def.id,cases:[],issues:[],idle:{},equipment:{rosterWeapon:def.weapon,expected:gear[def.id]??[],baselineMissing:!gear[def.id] && def.weapon!=='fists'}};const fail=(k,msg)=>result.issues.push(`${k}: ${msg}`);
  const pack=await loadFighters([def]);const view=pack.views[0];try{
    const h=view.height;assert.ok(view.bindPose && h>0);const receipt=JSON.parse(await readFile(new URL('art/True3d/roster-receipt.json',repo))).fighters.find(f=>f.id===def.id);
    assert.equal(assets[view.source],receipt.glb_sha256);result.body={path:view.source,sha256:assets[view.source],height:h};
    for(const face of [1,-1]){
      const newActor=async()=>{const game={phase:'fight',pf:0,f:[],projectiles:[]},f=new Fighter(def,face>0?1:2,game);game.f=[f];f.toNeutral();f.x=.32*face;f.z=-.24;
        const visual=createFighterVisual(f,new T.Scene(),view);await hydrate();const mesh=visual.model.getObjectByName('Body_Base');assert.ok(mesh?.isSkinnedMesh && drawable(mesh));
        const bone=landmarks.map(n=>{const b=visual.model.getObjectByName(n);assert.ok(b?.isBone,n);return b;});const expectedGear=[...(gear[def.id]??[]),...(receipt.armor?[path.basename(receipt.armor.file,'.glb')]:[])];const props=expectedGear.map(n=>{const o=visual.model.getObjectByName(n);assert.ok(o,`missing ${n}`);return o;});
        assert.equal(visual.root.scale.x,face);return {f,visual,mesh,props,pose:()=>bone.flatMap(b=>{v.setFromMatrixPosition(b.matrixWorld);return [(v.x-f.x)*face,v.y-f.y,v.z-f.z];}),
          tick(state,sf,dir=0){const start=dir!==0 && sf===0;f.update({evade:start,x:start && state==='roll'?dir:0,depth:start && state==='dodge'?dir:0},{x:3*face,z:0});assert.equal(f.state,state);if(dir){assert.equal(f.sf,sf);assert.equal(f.evadeDir,dir);}game.pf++;observed=[];visual.update();visual.root.updateMatrixWorld(true);
            const donors=observed;observed=null;for(const m of mesh.skeleton.bones)assert.ok(m.matrixWorld.elements.every(Number.isFinite),m.name);
            assert.ok(drawable(mesh) && props.every(p=>{let count=0;p.traverseVisible(o=>{if(o.isMesh && drawable(o))count++;});return count>0;}),'body/gear not drawable');return donors;}};};
      // Separate, never-evading stock visual. Capture breathing/guard variation rather than assuming bind/zero is guard.
      const idle=[],idleMax=[],idleSamples=[],idleDonors=new Set();{const a=await newActor();const probe=makeProbe(a.mesh,idleMax,true);try{for(let tick=0;tick<100;tick++){
        const d=a.tick('idle',tick);if([20,28,40,55,70,85,99].includes(tick))idleSamples.push({tick,...probe(a.f,true)});if(tick>=20){idle.push(a.pose());for(const [p] of d)idleDonors.add(p);}}
        result.idle[face]={samples:idleSamples,donors:[...idleDonors],propFloor:a.props.length?rnd(propFloor(a.props)):null};}finally{a.visual.dispose();}}
      const distance=p=>Math.min(...idle.map(g=>rms(p,g)));
      for(const kind of ['dodge','roll'])for(const dir of [-1,1]){ram();const key=`${kind}/${dir}/${face}`,a=await newActor();
        const frames=[],donors=new Set(),times=new Set(),duration=EVADE[kind].frames??EVADE[kind].duration,expectedPath=`js/anim/local-motions-pack/${expected(kind,dir)}/${def.id}.json`;
        assert.ok(Number.isInteger(duration)&&duration>2);
        const probe=makeProbe(a.mesh,idleMax);try{for(let t=0;t<28;t++)a.tick('idle',t);
          const shots=[Math.round((duration-1)/4),Math.round((duration-1)/2),Math.round(3*(duration-1)/4),duration-1,'idle+30'];
          const row=result.cases.length,capture=(label,col)=>{if(out)sheet.push(silhouette(a,h,`${kind} ${dir>0?'+':''}${dir} / face ${face} / ${label}`,col,row));};capture('guard',0);
          let prev=a.pose(),peak=0;const check=(sf,full,d)=>{const p=a.pose(),err=distance(p);peak=Math.max(peak,err);const body=probe(a.f,full);
            const propMeters=Object.fromEntries(a.props.map(o=>[o.name,rnd(propFloor([o]))]));const py=a.props.length?Math.min(...Object.values(propMeters)):null;if(shots.includes(sf))capture(sf,1+shots.indexOf(sf));frames.push({sf,x:rnd(a.f.x),z:rnd(a.f.z),...body,guardRms:rnd(err),stepRms:rnd(rms(prev,p)),propMeters,propMin:py===null?null:rnd(py),donors:d});prev=p;};
          for(let t=0;t<duration;t++){const samples=a.tick(kind,t,dir);for(const [p,time] of samples){donors.add(p);if(p===expectedPath)times.add(time);}check(t,true,samples);}
          const activePeak=peak;for(let t=0;t<=30;t++){const d=a.tick('idle',t);if([0,1,4,12,30].includes(t))check(`idle+${t}`,true,d);else prev=a.pose();}
          const last=frames.at(-1),worst=(attr,asc=false)=>frames.reduce((r,f)=>(asc?f[attr]<r[attr]:f[attr]>r[attr])?f:r);
          const metrics={peakGuardRms:rnd(activePeak),recoveredGuardRms:last.guardRms,bodyMin:worst('min',true).min,fullMaxFloorGap:Math.max(...frames.filter(f=>f.full).map(f=>f.min)),maxOffset:worst('offset').offset,maxStretch:worst('stretch').stretch,maxAddedStretch:worst('addedStretch').addedStretch,propMin:a.props.length?worst('propMin',true).propMin:null};
          if(times.size<2)fail(key,`expected sampled ${expectedPath}, saw ${[...donors].join(', ')||'none'}`);
          const tt=[...times],sign=kind==='roll'?dir:1;
          if(tt.length>1 && tt.some((t,i)=>i && (t-tt[i-1])*sign<=0))fail(key,'donor playhead ran in the wrong direction');
          if(activePeak<h*.035)fail(key,`not distinct from stock guard: ${rnd(activePeak)} m RMS`);
          if(last.guardRms>h*.065)fail(key,`failed to recover stock guard: ${last.guardRms} m RMS`);
          if(metrics.bodyMin<-.04 || metrics.fullMaxFloorGap>.18)fail(key,`body floor [${metrics.bodyMin},${metrics.fullMaxFloorGap}] m`);
          if(metrics.maxOffset>1.05*h || worst('max').max>1.35*h)fail(key,`gross body offset/height: ${metrics.maxOffset}/${worst('max').max} m`);
          if(metrics.maxAddedStretch>.065*h)fail(key,`triangle edge over stock +${metrics.maxAddedStretch} m, sf=${worst('addedStretch').sf}, [vertices,bind,idle,posed,joints]=${JSON.stringify(worst('addedStretch').vsStockEdge)}`);
          if(metrics.propMin!==null && metrics.propMin<-.04)fail(key,`prop below floor at sf=${worst('propMin',true).sf}: ${metrics.propMin} m (idle ${result.idle[face].propFloor})`);
          result.cases.push({kind,dir,face,expectedPath,nativeSampleTimes:times.size,metrics,frames});
        }finally{a.visual.dispose();}}
    }
  }finally{pack.dispose();}
  result.runtime=moduleHashes;result.assets=Object.fromEntries(Object.entries(assets).filter(([p])=>!p.includes('local-motions-pack/') || p.endsWith(`/${def.id}.json`)||p.endsWith('/manifest.json')));
  result.minFreeGiB=rnd(leastRAM);assert.equal(result.cases.length,8);
  if(out){await writeFile(path.join(out,def.id+'.json'),JSON.stringify(result));
    await writeFile(path.join(out,def.id+'.svg'),`<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1201" viewBox="0 0 1080 1201"><rect width="100%" height="100%" fill="#132332"/><g font-family="monospace" font-size="10" fill="#eee"><text x="8" y="17">${def.id} | posed GLB vertices | body: cyan, mounted art: gold, below floor: red | orthographic CPU diagnostic, not game rendering</text>${sheet.join('')}</g></svg>`);}

  if(result.equipment.baselineMissing)console.log(`${def.id}: stock native visual lacks roster ${def.weapon}; no mounted primary was verified`);
  console.log(`${def.id}: ${result.cases.length} cases; ${result.issues.length} issues`,...result.issues.map(s=>'\n  '+s));summary.push({id:def.id,cases:result.cases.length,issues:result.issues});
}
const total=summary.reduce((n,r)=>n+r.cases,0),issues=summary.reduce((n,r)=>n+r.issues.length,0);
console.log(`${roster.length} actors / ${total} cases / ${issues} findings; min observed free RAM ${leastRAM.toFixed(2)} GiB`);
if(out)await writeFile(path.join(out,'summary.json'),JSON.stringify({summary,total,issues},null,2));if(issues)process.exitCode=1;
