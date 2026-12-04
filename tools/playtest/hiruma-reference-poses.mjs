// Socketless CPU regression. Run: node --test tools/playtest/hiruma-reference-poses.mjs
// Neutral: one-hand carry GIF (frames 0/15 diagonal, 7–10 near level).
// The four-panel, Day 57 and mannequin references still govern their own actions.
// Exercises Match.render and the installed skinned GLB, not the pose profile or IK targets.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

const repo = new URL('../../', import.meta.url);
const three = new URL('vendor/three.module.js', repo).href;
const modulePins={};
const hash = data => createHash('sha256').update(data).digest('hex');
registerHooks({resolve(spec, context, next) {
  return spec === 'three' ? {url: three, shortCircuit: true} : next(spec, context);
},load(url,context,next) {
  const result=next(url,context);
  if(url.startsWith(new URL('js/',repo).href) && result.source!=null){
    modulePins[url.slice(repo.href.length)]=hash(typeof result.source==='string'?result.source:Buffer.from(result.source));
  }
  return result;
}});
const T = await import(three);
const localRequest = globalThis.Request;
const pins = {};
const networkFetch = globalThis.fetch;
Object.assign(globalThis, {
  self: globalThis, location: {href: new URL('index.html', repo).href},
  Request: class extends localRequest {
    constructor(url, options) { super(typeof url === 'string' ? new URL(url, repo) : url, options); }
  },
  ProgressEvent: class {},
  createImageBitmap: async () => ({width: 1, height: 1, close() {}}),
  document: {createElement: () => ({getContext: () => new Proxy({}, {get: (_, k) => /Gradient$/.test(k) ? () => ({addColorStop() {}}) : () => {}})})},
  async fetch(request) {
    const url = new URL(request?.url ?? request, repo);
    if (url.protocol === 'blob:') return networkFetch(request);
    assert.ok(url.href.startsWith(repo.href), `Unexpected request: ${url}`);
    try { const data=readFileSync(url); pins[url.href.slice(repo.href.length)] = hash(data); return new Response(data); }
    catch (e) { if (e.code !== 'ENOENT') throw e; return new Response(null, {status: 404}); }
  },
});
const {BY_ID} = await import('../../js/roster.js');
const {Match} = await import('../../js/game.js');
const {loadFighters} = await import('../../js/live-fighter.js');
const noop = new Proxy({}, {get: () => () => 0});
const {FX} = await import('../../js/fx.js');
const sides=['Left','Right'], digits=['Thumb','Index','Middle','Ring','Pinky'];
const v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z);
const round=x=>Number(x.toFixed(6));
const def=BY_ID.natsuko, opponent=BY_ID.gendo;
const visuals=await loadFighters([def,opponent]);
assert.equal(pins['art/True3d/natsuko/natsuko_base.glb'],'e76012e2b8237987b7cdb10c0efce0831ffe34f66e3a3c842d33e0481b7512df');
assert.equal(pins['art/True3d/natsuko/weapons/natsuko_yari.glb'],'5270cc5e4cd4de301f63ed17be4a46db3612a1f9bafb5123a992eedc46fcc246');
// Classify skin once, not by where a point happens to land after posing.
function handSamples(skin, side) {
  const {skinIndex,skinWeight,position}=skin.geometry.attributes, seen=new Set(), result=[];
  const names=skin.skeleton.bones.map(b=>b.name===side+'Hand'?'Palm':digits.find(d=>b.name.startsWith(side+'Hand'+d)));
  for(let i=0;i<position.count;i++) {
    const votes={}; let total=0;
    for(let j=0;j<4;j++) {
      const d=names[skinIndex.getComponent(i,j)], w=skinWeight.getComponent(i,j);
      if(d && w){votes[d]=(votes[d]??0)+w;total+=w;}
    }
    if(total<=.8)continue;
    const key=v().fromBufferAttribute(position,i).toArray().join(',');
    if(seen.has(key))continue;
    seen.add(key);result.push([i,Object.keys(votes).sort((a,b)=>votes[b]-votes[a])[0]]);
  }
  assert.deepEqual([...new Set(result.map(([,d])=>d))].sort(),['Palm',...digits].sort()); return result;
}

const vecAt=(obj)=>obj.getWorldPosition(v());
const visible=o=>{for(;o;o=o.parent)if(!o.visible)return false;return true;};
// Measured on the asset: the shaft tip protrudes just past the decorative ferrule.
// Only the butt-end rings count, never a bounding-box corner or mount origin.
function endpoints(mesh,end) {
  const attr=mesh.geometry.attributes.position, pts=Array.from({length:attr.count},(_,i)=>v().fromBufferAttribute(attr,i));
  const y=end==='low'?Math.min(...pts.map(p=>p.y)):Math.max(...pts.map(p=>p.y));
  return pts.filter(p=>Math.abs(p.y-y)<1e-5);
}
// A signed separating-plane bound: project every triangle vertex in the bind
// pelvis slab and the finite, mounted shaft + wraps + ferrule onto a horizontal
// outward normal. A positive gap puts the entire shaft outside this hip patch,
// even when the shaft is above or behind it. Never use a wrist as the shaft.
function rightHipEnvelope(skin,model,parts){
  const {position,skinIndex,skinWeight}=skin.geometry.attributes,index=skin.geometry.index;
  const bones=skin.skeleton.bones;
  const bind=n=>v().setFromMatrixPosition(skin.skeleton.boneInverses[bones.findIndex(b=>b.name===n)].clone().invert()).applyMatrix4(skin.bindMatrix.clone().invert());
  const pelvis=bind('Hips'),leg=bind('RightUpLeg'),waist=bind('Spine');
  const core=bones.map(b=>/^(Hips|Spine[0-2]?|RightUpLeg|LeftUpLeg)$/.test(b.name));
  const isCore=Array.from({length:position.count},(_,i)=>[0,1,2,3].reduce((w,j)=>w+(core[skinIndex.getComponent(i,j)]?skinWeight.getComponent(i,j):0),0)>.5);
  const ids=new Set();
  for(let j=0;j<(index?.count??position.count);j+=3){
    const tri=[0,1,2].map(k=>index?index.getX(j+k):j+k);
    if(!tri.some(i=>isCore[i]) || tri.every(i=>position.getX(i)>pelvis.x) ||
       tri.every(i=>position.getY(i)<leg.y-.10) || tri.every(i=>position.getY(i)>waist.y))continue;
    tri.forEach(i=>ids.add(i));
  }
  assert.ok(ids.size>100,'empty or truncated hip surface');
  const left=model.getObjectByName('LeftUpLeg'),right=model.getObjectByName('RightUpLeg');
  return ()=>{
    const shaft=parts[0],axis=shaft.localToWorld(v(0,1,0)).sub(vecAt(shaft)).normalize();
    const n=v(-axis.z,0,axis.x),across=vecAt(right).sub(vecAt(left));
    // The upright shaft has no horizontal heading. Use the arena depth axis,
    // oriented independently from the anatomical hips in each facing.
    if(n.lengthSq()<1e-7)n.set(0,0,1);else n.normalize();
    if(n.dot(across)<0)n.negate();
    let outer=-Infinity,inner=Infinity;
    const p=v();for(const i of ids)outer=Math.max(outer,skin.getVertexPosition(i,p).applyMatrix4(skin.matrixWorld).dot(n));
    for(const part of parts){const attr=part.geometry.attributes.position;
      for(let i=0;i<attr.count;i++)inner=Math.min(inner,p.fromBufferAttribute(attr,i).applyMatrix4(part.matrixWorld).dot(n));}
    return inner-outer;
  };
}
function probe(match){
  const model=match.sprites[0].model, a=match.f[0], held=model.getObjectByName('Held_Yari');
  const skin=model.getObjectByName('Body_Base');assert.ok(skin?.isSkinnedMesh && held);
  const parts=['shaft','primary_wrap','forward_grip'].map(k=>held.getObjectByName(k));
  const butt=held.getObjectByName('butt_ferrule'), steel=held.getObjectByName('steel_leaf');
  const hipGap=rightHipEnvelope(skin,model,[...parts,butt]);
  const rear=[...endpoints(parts[0],'low').map(p=>[parts[0],p]),...endpoints(butt,'low').map(p=>[butt,p])];
  const tip=endpoints(steel,'high')[0];
  const handData=sides.map(side=>({side,ids:handSamples(skin,side),wrist:model.getObjectByName(side+'Hand'),knuckle:model.getObjectByName(side+'HandMiddle1'),arm:model.getObjectByName(side+'Arm')}));
  // Each grip part has a cylindrical mesh in common authored coordinates. Radius
  // is a mesh envelope; near-surface skin vertices are a contact proxy, not collision proof.
  // Exact triangles of the mounted grip surfaces; the radial envelope below
  // screens penetration, but does not by itself count as palm/digit contact.
  const facets=parts.flatMap(mesh=>{const g=mesh.geometry, a=g.attributes.position, k=g.index;
    return Array.from({length:(k?.count??a.count)/3},(_,i)=>new T.Triangle(...[0,1,2].map(j=>v().fromBufferAttribute(a,k?k.getX(3*i+j):3*i+j))));});
  const tubes=parts.map(mesh=>{const attr=mesh.geometry.attributes.position;let lo=Infinity,hi=-Infinity,r=0;
    for(let i=0;i<attr.count;i++){lo=Math.min(lo,attr.getY(i));hi=Math.max(hi,attr.getY(i));r=Math.max(r,Math.hypot(attr.getX(i),attr.getZ(i)));}return {lo,hi,r};});
  return {held,sample(){
    model.parent.updateWorldMatrix(true,true);skin.updateMatrixWorld(true);match.camera.updateMatrixWorld(true);
    const tipWorld=steel.localToWorld(tip.clone()), endPoints=rear.map(([m,p])=>m.localToWorld(p.clone()));
    const rearCenter=endPoints.reduce((c,p)=>c.add(p),v()).divideScalar(endPoints.length);
    const dir=tipWorld.clone().sub(rearCenter).normalize();
    const project=p=>p.clone().project(match.camera).multiply(v(match.camera.aspect,1,0));
    const screen=project(tipWorld).sub(project(rearCenter)).normalize();
    const scale=held.localToWorld(v(0,1,0)).distanceTo(vecAt(held));
    const inv=held.matrixWorld.clone().invert().multiply(skin.matrixWorld);
    const hands=handData.map(({side,ids,wrist,knuckle,arm})=>{
      const palm=vecAt(wrist).lerp(vecAt(knuckle),.76), pos=held.worldToLocal(palm.clone());
      const near=new Set(),touch=new Set(),q=v();let gap=Infinity;
      for(const [id,group] of ids){const p=skin.getVertexPosition(id,v()).applyMatrix4(inv),rho=Math.hypot(p.x,p.z);
        let d=Infinity;for(const {lo,hi,r} of tubes){const dr=rho-r,dy=Math.max(lo-p.y,p.y-hi);
          d=Math.min(d,Math.hypot(Math.max(0,dr),Math.max(0,dy))+Math.min(0,Math.max(dr,dy)));}
        d*=scale;gap=Math.min(gap,d);if(d>=-.003&&d<=.006){near.add(group);
          if(!touch.has(group)&&facets.some(t=>p.y>=Math.min(t.a.y,t.b.y,t.c.y)-.005/scale && p.y<=Math.max(t.a.y,t.b.y,t.c.y)+.005/scale && t.closestPointToPoint(p,q).distanceTo(p)*scale<.004))touch.add(group);
        }
      }
      const shoulder=vecAt(arm), armRay=palm.clone().sub(shoulder);
      const e=vecAt(model.getObjectByName(side+'ForeArm')),w=vecAt(wrist);
      return {side,gap,rotation:wrist.getWorldQuaternion(new T.Quaternion()),wristBend:T.MathUtils.radToDeg(w.clone().sub(e).angleTo(vecAt(knuckle).sub(w))),near:[...near],touch:[...touch],hip:palm.y-vecAt(model.getObjectByName(side+'UpLeg')).y,upperFall:shoulder.y-e.y,foreFall:e.y-w.y,buttGap:palm.clone().sub(rearCenter).dot(dir),elbow:T.MathUtils.radToDeg(shoulder.clone().sub(e).angleTo(w.sub(e))),station:pos.y*scale,back:-a.facing*armRay.x,up:armRay.y};
    });
    return {state:a.state,mf:a.mf,pf:match.pf,active:a.isActive(),visible:[held,steel,butt,...parts].every(visible),
      hipGap:hipGap(),pitch:T.MathUtils.radToDeg(Math.asin(dir.y)),
      rearward:(hands[1].buttGap*dir.x*a.facing),floor:Math.min(...endPoints.map(p=>p.y)),dir,forward:screen.x*a.facing,rise:screen.y,hands,
      feetX:['LeftFoot','RightFoot'].map(n=>vecAt(model.getObjectByName(n)).x*a.facing),
      feetY:['LeftFoot','RightFoot'].map(n=>vecAt(model.getObjectByName(n)).y),
      headX:(vecAt(model.getObjectByName('Head')).x-vecAt(model.getObjectByName('Hips')).x)*a.facing,
      spacing:Math.abs(hands[0].station-hands[1].station)};
  }};
}
// Permit 4 mm depth for the enclosing-cylinder approximation; do not count
// a hand that passes through the shaft just because some vertices touch it.
const near=h=>h.gap>=-.004 && h.near.includes('Palm') && h.near.includes('Thumb') && h.near.some(n=>n!=='Thumb'&&n!=='Palm');
const standing=p=>p.visible && p.rise>.94 && Math.abs(p.floor)<.023;
const single=p=>p.visible && p.hands.filter(near).length===1 && p.hands.some(h=>h.gap>.045);
const pair=p=>p.visible && p.hands.every(near);
const diagonal=p=>p.forward>.50 && p.rise<-.20;
const backPose=p=>single(p) && p.forward<-.45 && p.rise>.18 && p.hands.some(h=>near(h)&&h.back>.15&&h.up>0);
const desc=p=>JSON.stringify({state:p.state,pf:p.pf,mf:p.mf,x:round(p.forward),y:round(p.rise),butt:round(p.floor),spacing:round(p.spacing),pitch:round(p.pitch),hipGap:round(p.hipGap),right:p.hands[1],left:p.hands[0]});
function requirePoses(frames,pred){assert.ok(frames.length);const failed=frames.filter(p=>!pred(p));assert.equal(failed.length,0,failed.slice(0,3).map(desc).join('\n'));}
async function replay(face){
  const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return !!this.cur[p][k]&&!this.prev[p][k];}};
  const scene=new T.Scene(),fx=new Proxy({scene,unitPlane:new T.PlaneGeometry(1,1),projectileMesh:FX.prototype.projectileMesh,dressProjectile:FX.prototype.dressProjectile},{get:(o,k)=>o[k]??noop[k]});input.rumble=()=>{};
  const m=new Match({p1:def,p2:opponent,arena:'kakita_garden',training:true,rounds:1,cpu:{}},{scene,visuals,camera:new T.PerspectiveCamera(32,16/9,.1,100),input,audio:noop,hud:noop,fx});
  const [a,b]=m.f,{sample,held}=probe(m),forward=face===1?'right':'left',back=face===1?'left':'right';
  const data={intro:[],idle:[],walk:[],reverse:[],nearWalk:[],farWalk:[],transition:[],stop:[],block:[],heavy:[],crHeavy:[],lead:[],recovery:[],win:[]};
  const tick=(raw={},other={})=>{input.prev=input.cur;input.cur={1:raw,2:other};m.step();assert.equal(a.facing,face);};
  const place=(half)=>{a.x=-half*face;b.x=half*face;a.facing=face;b.facing=-face;};
  const idleRound=half=>{m.startRound();place(half);for(let i=0;i<130;i++)tick();assert.equal(a.state,'idle');};
  try{
    await new Promise(setImmediate);place(2.2);
    for(let i=1;i<=168;i++){tick();if([8,40,85].includes(i)){assert.equal(a.state,'intro');data.intro.push(sample());}
      if(i>=96&&i<=123)data.transition.push(sample());
      if([124,145,168].includes(i)){assert.equal(a.state,'idle');data.idle.push(sample());}}
    for(const [key,dir] of [['walk',forward],['reverse',back]])for(let i=0;i<52;i++){tick({[dir]:true});assert.equal(a.state,'walk');data[key].push(sample());}
    for(let i=0;i<32;i++){tick();assert.equal(a.state,'idle');data.stop.push(sample());}
    for(const [key,depth] of [['nearWalk',1],['farWalk',-1]]){
      idleRound(2.2);for(let i=0;i<52;i++){tick({depth});assert.equal(a.state,'walk');data[key].push(sample());}
    }
    idleRound(.37);tick({[back]:true},{C:true});
    for(let i=0;i<60;i++){tick({[back]:true});if(a.state==='blockstun'&& !data.block.some(p=>p.pf===m.pf))data.block.push(sample());}assert.ok(data.block.length,'did not block a real hit');
    for(const move of ['heavy','crHeavy']){idleRound(1.9);tick(move==='crHeavy'?{down:true,C:true}:{C:true});assert.equal(a.move?.name,move);
      const {startup,active,total}=a.move;
      for(let i=0;i<total+5&&a.move;i++){tick();if(!a.move)break;
        if(a.mf>startup && a.mf<=startup+active)data[move].push(sample());
        else if(move==='crHeavy'&&a.mf<=startup)data.lead.push(sample());
        else if(move==='crHeavy'&&a.mf>startup+active)data.recovery.push(sample());}
      assert.equal(data[move].length,active);}
    for(const [n,button] of [['light','A'],['medium','B'],['crLight','A'],['crMedium','B']]){
      for(const hit of [false,true]){
        idleRound(hit?.405:1.9);const hp=b.hp,down=n.startsWith('cr');
        if(down)for(let j=0;j<10;j++)tick({down:true});
        tick({down,[button]:true});assert.equal(a.move.name,n);
        const seq=[sample()],last=a.move.startup+a.move.active;
        for(let i=0;a.mf<last&&i<80;i++){tick();seq.push(sample());}
        assert.equal(a.mf,last);assert.equal(b.hp<hp,hit,`${n}: wrong hit/whiff fixture`);
        data[n+(hit?'Hit':'Stab')]=seq;
      }
    }
    // Release a real normal input, follow the full recovery, then sample the settled carry.
    for(const [name,button] of [['light','A'],['medium','B'],['heavy','C']]){
      idleRound(1.9);tick({[button]:true});assert.equal(a.move.name,name);
      let final;while(a.move){if(a.mf===a.move.total-1)final=sample();tick();}assert.ok(final);data[name+'End']=final;const seq=[sample()];for(let j=0;j<22;j++){tick();seq.push(sample());}
      data[name+'Return']=seq;
    }
    idleRound(1.42);tick({down:true});tick({down:true,[forward]:true});tick({[forward]:true,A:true});assert.equal(a.move?.name,'spearthrow');
    const flight=[];let shot;for(let i=0;i<80;i++){tick();const p=m.projectiles.find(x=>x.owner===a);
      assert.equal(visible(held),!p,'duplicate or missing held prop');if(a.move?.name==='spearthrow'&&a.mf===13)data.windup=sample();
      if(p){flight.push(a.mf);shot=p;assert.ok(p.mesh.parent===scene&&p.mesh.visible&&p.returnWeapon);assert.equal(p.dmg,95);assert.ok(Math.abs(p.vx*face-11/60)<1e-9);}}
    assert.deepEqual(flight,[14,15,16,17,18,19,20,21]);assert.equal(shot.mesh.parent,null);assert.ok(visible(held));
    idleRound(.9);const rng=Math.random;try{Math.random=()=>.28;m.disarm(a);}finally{Math.random=rng;}
    const drop=a.weaponDrop.mesh;tick();assert.ok(a.disarmed&&!visible(held)&&drop.parent===scene&&drop.visible);assert.equal(drop.getObjectByName('shaft').geometry,held.getObjectByName('shaft').geometry);
    for(let i=0;i<150&&a.disarmed;i++)tick({[back]:true});assert.ok(!a.disarmed&&visible(held));assert.equal(drop.parent,null);
    // Ordinary round resolution calls koStep, sets state win, then Match.render
    // runs the final wrapper. No fake win flag or sampler-only victory snapshot.
    idleRound(1.9);b.hp=b.maxHp/2;m.timeUp();assert.equal(m.koWinner,a);
    for(let i=1;i<=185;i++){tick();if([130,150,180].includes(m.pf)){assert.equal(a.state,'win');assert.equal(m.phase,'ko');data.win.push(sample());}}
    return data;
  }finally{m.dispose();}
}
for(const face of [1,-1])test(`Hiruma reference poses, facing ${face}`,async t=>{
  const d=await replay(face);
  if(process.env.HIRUMA_TRACE){
    console.log('Hiruma inputs',JSON.stringify({face,modulePins,pins}));
    for(const [k,rows] of Object.entries(d))for(const p of Array.isArray(rows)?rows:[rows])console.log(face,k,desc(p));
  }
  const low=p=>{const [l,r]=p.hands;return p.visible && near(r) && r.touch.includes('Palm') && r.touch.includes('Thumb') && r.touch.length>=4 && l.gap>.12 && l.up<-.40 && r.wristBend<35 && r.upperFall>.19 && r.foreFall>.08 && r.elbow>110 && r.elbow<170 && r.hip<.06 && r.hip>-.30;};
  const carried=p=>low(p)&&p.hipGap>0&&p.floor>.075&&p.rearward>.22;
  const idle=p=>carried(p)&&p.pitch>38&&p.pitch<56&&p.forward>.40;
  await t.test('intro alone plants under the low right fist',()=>requirePoses(d.intro,p=>standing(p)&&low(p)));
  await t.test('intro rolls out of the plant without losing the low grasp',()=>{
    const seq=d.transition;requirePoses(seq,p=>low(p)&&p.floor>-.023);
    assert.ok(seq.some(p=>standing(p))&&seq.some(idle)&&seq.filter(p=>p.pitch>58&&p.pitch<80).length>=2);
    for(let i=1;i<seq.length;i++)assert.ok(seq[i-1].dir.angleTo(seq[i].dir)<.20 && Math.abs(seq[i].floor-seq[i-1].floor)<.09,'intro exit snapped');
  });
  for(const k of ['idle','stop'])await t.test(k+': settled diagonal, butt off stage behind hip',()=>requirePoses(d[k].slice(-3),idle));
  for(const k of ['walk','reverse','nearWalk','farWalk'])await t.test(k+': rock the one-hand carry through diagonal, level, diagonal',()=>{
    const seq=d[k];requirePoses(seq,carried);const dip=seq.findIndex((p,i)=>i>1&&p.pitch<3&&seq.slice(0,i).some(p=>p.pitch>38));
    assert.ok(dip>=0 && seq.slice(dip+1).some(p=>p.pitch>38),'missing the GIF stride dip and recovery');
  });
  await t.test('walk and stop keep the butt airborne and the grip continuous',()=>{
    const seq=[d.idle.at(-1),...d.walk,...d.reverse,...d.stop];requirePoses(seq,carried);
    assert.ok(d.reverse.at(-1).pitch<30 && d.stop.some(p=>p.pitch>d.reverse.at(-1).pitch+3&&p.pitch<40),'stop must recover through intermediate pitches');
    for(let i=1;i<seq.length;i++)assert.ok(seq[i-1].dir.angleTo(seq[i].dir)<.24 && Math.abs(seq[i].floor-seq[i-1].floor)<.12,`carry pop: ${desc(seq[i])}`);
  });
  for(const name of ['light','medium','heavy'])await t.test(name+' return: regain the tucked one-hand carry',()=>{
    const seq=d[name+'Return'],exit=[d[name+'End'],...seq];
    for(let i=1;i<exit.length;i++)assert.ok(exit[i].dir.angleTo(exit[i-1].dir)<.22 && Math.abs(exit[i].floor-exit[i-1].floor)<.13,`shaft jumped at ${name} exit: ${desc(exit[i])}`);
    requirePoses(seq.slice(-6),idle);
    // The action and carry wrap the right hand in opposite directions.
    // At the turnover the guide must really take the shaft, not just hover.
    requirePoses(seq,p=>p.visible && p.hands.some(h=>near(h)&&h.touch.includes('Palm')&&h.touch.includes('Thumb'))&&p.hands.every(h=>h.gap>=-.004));
    for(let i=1;i<exit.length;i++)assert.ok(exit[i].hands[1].rotation.angleTo(exit[i-1].hands[1].rotation)<.95,'right wrist flipped during withdrawal');
  });
  await t.test('blocking: separated contacts and blade-down silhouette',()=>requirePoses(d.block.slice(-3),p=>pair(p)&&p.spacing>.15&&diagonal(p)));
  for(const state of ['heavy','crHeavy'])await t.test(`${state}: active frames have two separated contacts`,()=>requirePoses(d[state],p=>pair(p)&&p.spacing>.20&&(state!=='heavy'||diagonal(p))));
  await t.test('spear sweep ownership: left alone, both hands, then right alone behind',()=>{
    const held=(p,side)=>near(p.hands.find(h=>h.side===side));
    const left=p=>single(p)&&held(p,'Left');
    assert.ok(d.lead.some((p,i)=>i>=2&&d.lead.slice(i-2,i+1).every(left)),'missing sustained left-only lead');
    requirePoses(d.crHeavy,pair);
    assert.ok(d.recovery.some((p,i)=>i>=2&&d.recovery.slice(i-2,i+1).every(q=>backPose(q)&&held(q,'Right'))),'missing right-hand trailing finish');
  });
  for(const n of ['light','medium'])await t.test(n+' stab begins from the low carry and gathers the second hand',()=>{
    const seq=d[n+'Stab'],first=seq[0],last=seq.at(-1);
    assert.ok(idle(first),'stab begins from the one-hand diagonal carry');
    requirePoses(seq,p=>near(p.hands[1])&&p.hands[1].touch.includes('Palm'));
    assert.ok(pair(last)&&last.floor>.30,'stab contact uses both hands');
    assert.ok(last.spacing>.28 && last.hands[0].station>last.hands[1].station,'mannequin strike: show separate forward left and rear right contacts');
    assert.ok(seq.some(p=>p!==first && p.floor>.08 && p.hands[0].gap<first.hands[0].gap-.03 && !pair(p)),'missing approach before two-hand contact');
  });
  for(const n of ['light','medium','crLight','crMedium'])await t.test(n+' mannequin silhouette throughout contact',()=>{
    const seq=d[n+'Stab'],all=[...seq,...d[n+'Hit']]; requirePoses(all.filter(p=>p.active),p=>pair(p)&&p.hands[0].station-p.hands[1].station>.28&&p.forward>.65);
    requirePoses(seq.filter(p=>p.active),p=>p.feetX[0]-seq[0].feetX[0]>.27&&Math.abs(p.feetX[1]-seq[0].feetX[1])<.005&&p.headX>.11);
    requirePoses(all.filter(p=>p.active),p=>p.hands[1].buttGap>.005&&p.hands[1].buttGap<.095&&p.hands[1].elbow>145);
    // Measured on the mounted prop at contact in revision fee0af4021e704ede2f35a99.
    const prior={light:4.482274,medium:-1.401569,crLight:-11.083582,crMedium:-11.083582}[n];
    const active=all.filter(p=>p.active);assert.ok(active.length);
    const minGap=Math.min(...all.map(p=>p.hipGap)), elbow=Math.min(...active.map(p=>p.hands[1].elbow));
    const butt=active.map(p=>p.hands[1].buttGap*1000);
    t.diagnostic(`${n}: contact ${prior.toFixed(3)}° → ${active[0].pitch.toFixed(3)}°; mf${seq[0].mf}–${seq.at(-1).mf} hit/whiff min outer-hip gap ${(1000*minGap).toFixed(2)} mm; contact elbow ≥${elbow.toFixed(2)}°, butt-to-palm ${Math.min(...butt).toFixed(2)}–${Math.max(...butt).toFixed(2)} mm`);
    for(const p of active)assert.ok(Math.abs(p.pitch-prior-20)<.1,`${n} mf${p.mf}: ${p.pitch}°, prior ${prior}°; expected +20°`);
    if(n.startsWith('cr'))assert.ok(active[0].pitch<d[n==='crLight'?'lightStab':'mediumStab'].find(p=>p.active).pitch);
  });
  for(const n of ['light','medium','crLight','crMedium'])await t.test(n+' shaft stays outside the skinned anatomical right hip from entry through strike',()=>{
    for(const p of [...d[n+'Stab'],...d[n+'Hit']])assert.ok(p.hipGap>0,`${n} mf${p.mf}: ${(p.hipGap*1000).toFixed(2)} mm signed outer-hip clearance`);
  });
  await t.test('standing heavy looks wider than blocking',()=>assert.ok(Math.max(...d.heavy.map(p=>p.spacing))>Math.max(...d.block.slice(-3).map(p=>p.spacing))+.025,'no wider heavy grip'));
  await t.test('crHeavy recovery: one-hand backward silhouette persists across frames',()=>{assert.ok(d.recovery.some((p,i)=>i>=2 && d.recovery.slice(i-2,i+1).every(backPose)),d.recovery.filter((_,i)=>i%5===0).map(desc).join('\n'));});
  await t.test('victory: final wrapped pose extends one hand up and behind',()=>requirePoses(d.win,backPose));
  await t.test('throw: free guide before stock spawn; projectile and disarm lifecycle replayed',()=>{assert.ok(single(d.windup),desc(d.windup));});
});
