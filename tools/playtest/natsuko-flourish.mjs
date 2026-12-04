// CPU only: actual installed actor, equipment callbacks and deformed skeleton; no renderer.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {registerHooks} from 'node:module';
import {existsSync, readFileSync} from 'node:fs';
import {freemem} from 'node:os';
const repo=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve:(s,c,next)=>s==='three'?{url:three,shortCircuit:true}:next(s,c)});
const T=await import(three), Base=globalThis.Request, fetchBlob=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:new URL('index.html',repo).href},
  Request:class extends Base{constructor(url,opts){super(typeof url==='string'?new URL(url,repo):url,opts);}},ProgressEvent:class{},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),document:{createElement:()=>({getContext:()=>({createRadialGradient:()=>({addColorStop(){}}),fillRect(){}})})},
  fetch:async req=>{const url=new URL(req?.url??req,repo);if(url.protocol==='blob:')return fetchBlob(req);
    assert.ok(url.href.startsWith(repo.href));if(process.env.FLOURISH_PUBLIC && url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    return existsSync(url)?new Response(readFileSync(url)):new Response(null,{status:404});}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js');
const {loadFighters}=await import('../../js/live-fighter.js');
assert.ok(freemem()>8.5*2**30,'8 GiB reserve');
const def=BY_ID.natsuko, assets=await loadFighters([def]),v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z);
const quiet=new Proxy({},{get:()=>()=>0});
function match(audio=quiet){
  const input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(){return false;},rumble(){}};
  return new Match({p1:def,p2:def,timer:0,rounds:2},{input,audio,hud:quiet,fx:quiet,scene:new T.Scene(),
    camera:new T.PerspectiveCamera(),visuals:{views:[assets.views[0],assets.views[0]],dispose(){}}});
}
function rig(s){
  const get=n=>s.model.getObjectByName(n), prop=get('Held_Yari'),root=s.root;
  const lane=p=>root.worldToLocal(p), at=n=>lane(get(n).getWorldPosition(v()));
  const point=p=>lane(prop.localToWorld(p));
  const axis=()=>point(v(0,1)).sub(point(v())).normalize();
  return {root,get,prop,at,point,axis};
}
function travel(a){return a.slice(1).reduce((sum,x,i)=>sum+x.angleTo(a[i]),0);}
test('muted first speaker rolls the mounted yari before the 16-tick handoff',async t=>{
  t.mock.method(Math,'random',()=>.01);const m=match(),a=rig(m.sprites[0]),rows=[];
  try{await new Promise(setImmediate);m.render();assert.equal(m.replyFrame,16);assert.equal(m.fightFrame,100);
    for(let i=0;i<=16;i++){
      if(i)m.step();rows.push(a.axis());

    }
    assert.equal(m.f[0].emoteCue,null);assert.equal(m.f[1].emoteCue.kind,'intro');
    assert.ok(travel(rows)>5.8,`actual shaft swept only ${travel(rows)} rad`);
    assert.ok(rows[16].y>.995,'grounded stock carry at handoff');
  }finally{m.dispose();}
});
test('second intro reverses the wheel and returns to the planted shaft before Fight',async t=>{
  t.mock.method(Math,'random',()=>.99);const m=match(),first=rig(m.sprites[0]),reply=rig(m.sprites[1]);
  try{await new Promise(setImmediate);m.render();const short=[],long=[];
    for(let pf=0;pf<100;pf++){
      if(pf)m.step();if(pf<16)short.push(first.axis());else long.push(reply.axis());
      if(pf>=80)assert.ok(reply.axis().y>.999,'stock carry after the cue');
    }
    for(const series of [short,long]){
      const sweep=series.slice(1).reduce((sum,d,i)=>sum+Math.atan2(d.x*series[i].y-d.y*series[i].x,d.x*series[i].x+d.y*series[i].y),0);
      assert.ok(sweep < -5.8,`second line should reverse the first wheel, got ${sweep}`);
      assert.ok(Math.max(...series.map(d=>Math.abs(d.z)))>.15,'second line uses a distinct tilted plane');
    }
    m.step();assert.equal(m.phase,'fight');assert.equal(m.f[1].emoteCue,null);
  }finally{m.dispose();}
});
function ko(m,side){while(m.phase!=='fight')m.step();m.f[1-side].hp=1;m.timeUp();}
function toPF(m,pf){while(m.pf<pf)m.step();}
test('intermediate KO: the mounted shaft keeps turning through the last visible round-win tick',async()=>{
  for(const side of [0,1]){const m=match();try{await new Promise(setImmediate);ko(m,side);toPF(m,110);
    const r=rig(m.sprites[side]),hand=r.get('RightHand'),series=[],world=[];assert.equal(m.f[side].emoteCue.kind,'roundWin');
    for(let age=0;age<110;age++){
      if(age)m.step();const transform=hand.matrixWorld.clone().invert().multiply(r.prop.matrixWorld);
      const axis=v(0,1).transformDirection(transform);series.push(Math.atan2(axis.y,axis.x));world.push(r.axis());
      if(age===50){m.hitstop=2;m.step();m.step();assert.ok(r.axis().angleTo(world.at(-1))<1e-6,'spin advanced in hitstop');}
    }
    const worldSteps=world.slice(1).map((a,i)=>a.angleTo(world[i]));
    assert.ok(worldSteps.every(d=>d>.015&&d<.50),'visible spear paused or snapped between ticks');
    const steps=series.slice(1).map((x,i)=>Math.atan2(Math.sin(x-series[i]),Math.cos(x-series[i])));
    assert.ok(steps.slice(8).every(d=>d<-.12&&d>-.30),'shaft stalled, reversed or jumped during the reach or end pose');
    assert.ok(-steps.slice(8).reduce((a,b)=>a+b,0)>Math.PI*5.8,'fewer than about three continuous turns');
  }finally{m.dispose();}}
});
test('displayed quote: quick two-lobed blade path, catch, then three distinct hip finishes in both facings',async t=>{
  let index=0;t.mock.method(Math,'random',()=>(index+.5)/3);
  for(const side of [0,1]){const catches=[];
    for(index=0;index<3;index++){const m=match();try{await new Promise(setImmediate);ko(m,side);const f=m.f[side],r=rig(m.sprites[side]);
      f.wins=1;toPF(m,140);assert.equal(f.emoteCue.startFrame,30);assert.equal(m.quote,def.quotes[index]);
      const rows=[];let counterpoise;for(let age=0;age<=90;age++){
        if(age)m.step();rows.push(r.axis());
        const arm=r.at('LeftHand').sub(r.at('LeftArm'));if(age===50)counterpoise=arm;
        if(age>=50&&age<=63)assert.ok(arm.distanceTo(counterpoise)<.001,'free hand moved to hip before the catch');
        if(age===31){const p=r.at('RightHand');m.hitstop=2;m.step();m.step();assert.ok(rows[age].distanceTo(r.axis())<1e-6 && p.distanceTo(r.at('RightHand'))<1e-6);}
      }
      // Signed areas of the real blade direction as seen in the arena side view.
      // Two windmills retracing the same disk do not qualify as a figure eight.
      function area(part){return part.reduce((a,d,i)=>{const next=part[(i+1)%part.length];return a+(d.x*next.y-d.y*next.x)/2;},0);}
      const lobe=[area(rows.slice(10,31)),area(rows.slice(30,51))];
      assert.ok(lobe[0]*lobe[1]<-.04,`opposed projected lobes: ${lobe}`);
      assert.ok(rows[10].distanceTo(rows[30])<.14&&rows[30].distanceTo(rows[50])<.14,'lobes miss their crossing');
      assert.ok(travel(rows.slice(65))<.05,'blade still moving after catch');
      const hip=r.at('LeftUpLeg'),palm=r.at('LeftHandMiddle1');
      const seat=hipContact(r);if(process.env.FLOURISH_TRACE)console.log('hip finish',index,side,seat);
      assert.ok(seat.palm<.008 && seat.deepest>-.006,'free hand should rest against, not through, the hip');
      assert.ok(palm.distanceTo(hip)<.23,`free palm ${palm.distanceTo(hip)} m from hip`);
      assert.ok(r.at('LeftForeArm').z<palm.z-.045,'elbow must read outside the hip');
      for(const prev of catches)assert.ok(r.axis().angleTo(prev)>.3,'different line, same catch attitude');
      catches.push(r.axis());
    }finally{m.dispose();}}
  }
});
// Pose every Body_Base triangle. Conservative finite cylinders enclosing each
// actual prop part (not a zero-radius line). A triangle spanning an end plane
// is tested without clipping its radial projection, i.e. errs toward failure.
function surface(r){
  const mesh=r.get('Body_Base'),g=mesh.geometry,pos=g.attributes.position,ix=g.index.array;
  const names=Array.from({length:pos.count},(_,i)=>{let best=0;for(let j=1;j<4;j++)if(g.attributes.skinWeight.getComponent(i,j)>g.attributes.skinWeight.getComponent(i,best))best=j;
    return mesh.skeleton.bones[g.attributes.skinIndex.getComponent(i,best)].name;});const name=i=>names[i];
  const verts=Array.from({length:pos.count},()=>v()),tris=[],edges=[],unique=new Set(),part=[];
  for(let i=0;i<ix.length;i+=3){const a=ix[i],b=ix[i+1],c=ix[i+2],names=[a,b,c].map(name);
    if(!names.every(n=>n.startsWith('RightHand')))tris.push([a,b,c,names[0]]);
    if(names.some(n=>/Arm|Hand|Shoulder/.test(n)))for(const [u,w] of [[a,b],[b,c],[c,a]]){
      const key=Math.min(u,w)*pos.count+Math.max(u,w);if(unique.has(key))continue;unique.add(key);
      edges.push([u,w,v().fromBufferAttribute(pos,u).distanceTo(v().fromBufferAttribute(pos,w))]);
    }
  }
  const props=[];r.prop.traverse(o=>{if(!o.isMesh)return;const p=o.geometry.attributes.position;
    let lo=Infinity,hi=-Infinity,radius=0;for(let i=0;i<p.count;i++){const vertex=v().fromBufferAttribute(p,i);props.push([o,vertex]);
      const q=r.prop.worldToLocal(o.localToWorld(vertex.clone()));lo=Math.min(lo,q.y);hi=Math.max(hi,q.y);radius=Math.max(radius,Math.hypot(q.x,q.z));}
    part.push({lo,hi,radius});});
  const scale=r.point(v(1)).distanceTo(r.point(v()));
  const handSkin=names.flatMap((n,i)=>n.startsWith('RightHand')?[[i,n.slice(9).replace(/\d+$/,'')||'Palm']]:[]);
  const shaft=part.filter(p=>p.lo<.32&&p.hi>-.32);
  const inv=new T.Matrix4(),q=v();
  function radial(a,b){const x=b.x-a.x,z=b.z-a.z,t=T.MathUtils.clamp(-(a.x*x+a.z*z)/(x*x+z*z||1),0,1);return Math.hypot(a.x+t*x,a.z+t*z);}
  return ()=>{
    r.root.updateMatrixWorld(true);inv.copy(r.prop.matrixWorld).invert().multiply(mesh.matrixWorld);
    verts.forEach((p,i)=>mesh.getVertexPosition(i,p).applyMatrix4(inv));
    let gap=.10,owner,excess=0,edge,floor=Infinity;
    for(const [o,p] of props)floor=Math.min(floor,q.copy(p).applyMatrix4(o.matrixWorld).y);
    for(const [i,j,k,n] of tris){const a=verts[i],b=verts[j],c=verts[k];
      if(Math.min(a.x,b.x,c.x)>.18||Math.max(a.x,b.x,c.x)<-.18||Math.min(a.z,b.z,c.z)>.18||Math.max(a.z,b.z,c.z)<-.18)continue;
      const lo=Math.min(a.y,b.y,c.y),hi=Math.max(a.y,b.y,c.y);let rad=0;
      const ab=a.x*b.z-a.z*b.x,bc=b.x*c.z-b.z*c.x,ca=c.x*a.z-c.z*a.x;
      if(Math.min(ab,bc,ca)<0&&Math.max(ab,bc,ca)>0)rad=Math.min(radial(a,b),radial(b,c),radial(c,a));
      for(const p of part)if(p.lo<=hi&&p.hi>=lo){const d=(rad-p.radius)*scale;if(d<gap){gap=d;owner=n;}}
    }
    for(const [i,j,rest] of edges){const delta=verts[i].distanceTo(verts[j])*scale-rest;if(delta>excess){excess=delta;edge=[i,j,name(i),name(j)];}}
    const hand=r.get('RightHand'),grip=r.prop.worldToLocal(hand.localToWorld(v(-.024,-.11681,.03238)));
    let palm=Infinity,nearest=Infinity,digit=Infinity,finger;const byDigit={},touch=new Set();for(const [i,n] of handSkin){const p=verts[i];for(const tube of shaft){
      if(p.y<tube.lo||p.y>tube.hi)continue;const gap=(Math.hypot(p.x,p.z)-tube.radius)*scale;
      byDigit[n]=Math.min(byDigit[n]??Infinity,gap);if(n!=='Palm'){nearest=Math.min(nearest,Math.abs(gap));if(gap<digit){digit=gap;finger=n;}}if(n==='Palm')palm=Math.min(palm,gap);if(gap>-.002&&gap<.004)touch.add(n);
    }}
    const bend=r.at('RightHandMiddle1').sub(r.at('RightHand')).angleTo(r.at('RightHand').sub(r.at('RightForeArm')));
    return {bend,digit,finger,nearest,palm,byDigit,touch:[...touch],gap,owner,excess,edge,floor,grip:Math.hypot(grip.x,grip.z)*scale,station:grip.y};
  };
}
test('finite shaft, tassels and blade clear the posed body and floor on both sides',async t=>{
  const failures=[];let index=0,variants=3;t.mock.method(Math,'random',()=>(index+.05)/variants);
  for(const kind of ['intro','roundWin','win'])for(index=0;index<(kind==='win'?3:kind==='intro'?2:1);index++){
    variants=kind==='intro'?2:3;
    for(const side of [0,1]){const m=match();try{await new Promise(setImmediate);m.render();
      const f=m.f[side],r=rig(m.sprites[side]),sample=surface(r);
      if(kind==='intro'){if(side)toPF(m,16);}else{ko(m,side);if(kind==='win')f.wins=1;toPF(m,kind==='win'?140:110);}
      const cue=f.emoteCue;assert.equal(cue.kind,kind);if(kind!=='roundWin')assert.equal(cue.index,index);
      const max=kind==='intro'?(side?83:15):kind==='roundWin'?109:179;
      const worst={gap:[Infinity],excess:[-Infinity],nearest:[0],digit:[Infinity],bend:[0],floor:[Infinity],palm:[Infinity],grip:[0]};
      for(let age=0;age<=max;age++){
        if(age)m.step();const row=sample();for(const k of Object.keys(worst)){
          if((['gap','floor','palm','digit'].includes(k)?row[k]<worst[k][0]:row[k]>worst[k][0]))worst[k]=[row[k],age,k==='digit'?row.finger:row.owner,row.edge];
        }
        if(process.env.FLOURISH_TRACE&&kind==='win'&&age===63)console.log('catch mm',index,side,Object.fromEntries(Object.entries(row.byDigit).map(([k,d])=>[k,+(1000*d).toFixed(2)])));
        if(kind==='win'&&age>=63&&!(['Thumb','Index','Middle'].every(n=>row.touch.includes(n))))failures.push(['open catch',index,side,row.touch]);
        assert.ok(Math.abs(row.station)<.42,'fitted socket slid off the finite shaft');
      }
      if(process.env.FLOURISH_TRACE)console.log(kind,index,side,JSON.stringify(worst));
      if(worst.digit[0]<-.006||worst.nearest[0]>.003||worst.palm[0]<-.004||worst.gap[0]<=0||worst.floor[0]<-.002||worst.bend[0]>1.32||worst.excess[0]>.067||worst.grip[0]>.007)failures.push([kind,index,side,worst]);
    }finally{m.dispose();}}

  }assert.equal(failures.length,0,JSON.stringify(failures));
});
// Signed near-side depth of hand skin against projected hip/waist triangles.
// Positive = air between surfaces. This is the far anatomical hip (−lane Z).
function hipContact(r){
  r.root.updateMatrixWorld(true);const mesh=r.get('Body_Base'),g=mesh.geometry,verts=[],names=[];
  const toLane=r.root.matrixWorld.clone().invert().multiply(mesh.matrixWorld);
  for(let i=0;i<g.attributes.position.count;i++){
    verts.push(mesh.getVertexPosition(i,v()).applyMatrix4(toLane));let best=0;
    for(let j=1;j<4;j++)if(g.attributes.skinWeight.getComponent(i,j)>g.attributes.skinWeight.getComponent(i,best))best=j;
    names.push(mesh.skeleton.bones[g.attributes.skinIndex.getComponent(i,best)].name);
  }
  const ix=g.index.array,skin=verts.flatMap((p,i)=>names[i].startsWith('LeftHand')?[[p,names[i]]]:[]),
    faces=[],ray=new T.Ray(v(),v(0,0,1)),hit=v();
  for(let i=0;i<ix.length;i+=3)if([ix[i],ix[i+1],ix[i+2]].every(j=>/^(Hips|Spine[12]?|LeftUpLeg)$/.test(names[j])))faces.push([verts[ix[i]],verts[ix[i+1]],verts[ix[i+2]]]);
  let deepest=Infinity,palm=Infinity;for(const [p,n] of skin){
    ray.origin.set(p.x,p.y,-3);let z=Infinity;for(const [a,b,c] of faces){
      if(p.x<Math.min(a.x,b.x,c.x)||p.x>Math.max(a.x,b.x,c.x)||p.y<Math.min(a.y,b.y,c.y)||p.y>Math.max(a.y,b.y,c.y))continue;
      if(ray.intersectTriangle(a,b,c,false,hit))z=Math.min(z,hit.z);
    }if(z<Infinity){deepest=Math.min(deepest,z-p.z);if(n==='LeftHand')palm=Math.min(palm,z-p.z);}
  }return {deepest,palm};
}
test('wrist-relative pivot: continuous mid-shaft turns, no wrist windup, seated catch',async t=>{
  t.mock.method(Math,'random',()=>.25);const m=match();try{await new Promise(setImmediate);m.render();
    const r=rig(m.sprites[1]),f=m.f[1],hand=r.get('RightHand'),pivot=r.get('Natsuko_YariSpinPivot');
    assert.ok(pivot?.parent===hand,'spin needs a dedicated right-hand-relative pivot');
    const shaft=r.get('shaft'),wrap=r.get('primary_wrap');shaft.geometry.computeBoundingBox();wrap.geometry.computeBoundingBox();
    const mid=r.prop.worldToLocal(shaft.localToWorld(shaft.geometry.boundingBox.getCenter(v()))).y;
    const measure=()=>{r.root.updateMatrixWorld(true);const grip=r.prop.worldToLocal(pivot.getWorldPosition(v()));
      const rel=hand.matrixWorld.clone().invert().multiply(r.prop.matrixWorld),rot=new T.Quaternion().setFromRotationMatrix(rel.extractRotation(rel));
      return {grip,rot,wrist:hand.quaternion.clone(),axis:v(0,1).applyQuaternion(rot),face:v(1).applyQuaternion(rot)};};
    let last,roll=0,peakWrist=0,wristTravel=0;toPF(m,16);const steps=[],plateau=[];
    for(let i=0;i<64;i++){if(i)m.step();const age=f.sf-f.emoteCue.startFrame,s=measure();
      if(age>=16&&age<=48){assert.ok(s.grip.distanceTo(v(0,mid,0))<.001,'wheel not balanced on wooden shaft midpoint');
        if(last){steps.push(last.axis.angleTo(s.axis));roll+=steps.at(-1);const w=last.wrist.angleTo(s.wrist);peakWrist=Math.max(peakWrist,w);wristTravel+=w;
          if(age>=22&&age<=42)plateau.push(Math.atan2(last.axis.x*s.axis.y-last.axis.y*s.axis.x,last.axis.x*s.axis.x+last.axis.y*s.axis.y));}
        last=s;
      }
    }
    assert.ok(roll>3.1&&peakWrist<.35,`wrist ${peakWrist} vs spinning shaft ${roll}`);
    assert.ok(Math.min(...steps)>.035,'local wheel stopped mid-turn');
    assert.ok(Math.max(...plateau)-Math.min(...plateau)<.001,'interior turn speed is not constant');
    assert.ok(wristTravel<roll*.80,`wrist wound with shaft: ${wristTravel} vs ${roll}`);
    if(process.env.FLOURISH_TRACE)console.log('spin rad',roll,wristTravel,Math.min(...plateau),Math.max(...plateau));
    ko(m,1);f.wins=1;toPF(m,140);last=null;let around=0;
    for(let age=0;age<80;age++){if(age)m.step();const s=measure();if(age>=10&&age<=50){
      assert.ok(s.grip.distanceTo(v(0,mid,0))<.001,'figure-eight pivot not mid-shaft');
      if(last){const x=last.face.clone().applyQuaternion(new T.Quaternion().setFromUnitVectors(last.axis,s.axis));
        around+=Math.atan2(x.clone().cross(s.face).dot(s.axis),x.dot(s.face));}last=s;
    }else if(age>=64){assert.ok(s.grip.y<-.02&&s.grip.y>wrap.geometry.boundingBox.min.y && Math.hypot(s.grip.x,s.grip.z)<.001,'catch missed fitted primary wrap');}}
    assert.ok(Math.abs(around)>5.8,`shaft rolled ${around} rad relative to wrist in figure eight`);
  }finally{m.dispose();}
});
// Counterfactual is the very same live loader without the new outer wrapper.
// No files or pack records are substituted, and both actors consume one clock.
test('stock comparison: no body spin; neutral, attacks, combat taunt and disarmed gestures unchanged',async()=>{
  const live=new URL('js/live-fighter.js?flourishControl',repo).href;
  const h=registerHooks({resolve(s,c,next){if(c.parentURL===live&&s.endsWith('/natsuko-flourish.js'))return {
    url:'data:text/javascript,export const natsukoFlourish=(m,p,f,play)=>play;',shortCircuit:true};return next(s,c);}});
  let stock;try{stock=(await import(live)).createFighterVisual;}finally{h.deregister();}
  const m=match(),f=m.f[0],s=m.sprites[0],ref=stock(f,new T.Scene(),assets.views[0]);
  const bone=s.model.getObjectByName('Body_Base').skeleton.bones,names=bone.map(b=>b.name),
    legs=names.filter(n=>/Hips|Spine|UpLeg|Leg|Foot|Toe/.test(n));
  const {restoreOpponentGaze}=await import('../../js/anim/opponent-gaze.js');
  function compare(full){restoreOpponentGaze(m);s.root.updateMatrixWorld(true);ref.root.updateMatrixWorld(true);
    for(const n of full?[...names,'Held_Yari']:legs){const a=s.model.getObjectByName(n),b=ref.model.getObjectByName(n);
      assert.equal(a.visible,b.visible);if(!a.visible)continue;
      assert.ok(a.matrixWorld.elements.every((x,i)=>Math.abs(x-b.matrixWorld.elements[i])<1e-5),`${f.state} sf${f.sf} ${n}`);}
  }
  try{await new Promise(setImmediate);for(let i=0;i<105;i++){m.step();ref.update();compare(!f.emoteCue);}
    for(const action of ['taunt','light','medium','heavy']){
      if(action==='taunt'){f.state='taunt';f.sf=0;}else f.startNormal(action);
      assert.equal(action==='taunt'?f.state:f.move?.name,action);for(let i=0;i<65;i++){m.step();ref.update();compare(true);}
    }
    // Grounded winner keeps stock hips, core and both foot chains in both
    // signature states: the prop, rather than the fighter, turns.
    for(const final of [false,true]){m.f[1].hp=1;f.wins=+final;m.timeUp();
      while(m.pf<200){m.step();ref.update();compare(!f.emoteCue);}
      m.startRound();while(m.phase!=='fight'){m.step();ref.update();compare(!f.emoteCue);}
    }
    // Empty-handed actors retain the existing cue-specific speech poses.
    m.round=1;m.startRound();f.disarmed=true;
    for(let i=0;i<18;i++){m.step();ref.update();compare(true);}
    while(m.phase!=='fight'){m.step();ref.update();}
    m.f[1].hp=1;f.wins=1;m.timeUp();while(m.pf<140){m.step();ref.update();compare(true);}
    for(let index=0;index<3;index++){f.emoteCue={kind:'win',index,startFrame:0};
      for(let i=0;i<10;i++){m.step();ref.update();if(i>=8)compare(true);}}
  }finally{ref.dispose();m.dispose();}
});
test('the reverse intro fans high; it is not just the low wheel played backward',async t=>{
  let take=0;t.mock.method(Math,'random',()=>(take+.2)/2);const crests=[];
  for(take=0;take<2;take++){const m=match();try{await new Promise(setImmediate);toPF(m,47);const r=rig(m.sprites[1]);
    assert.equal(m.f[1].sf-m.f[1].emoteCue.startFrame,32);crests.push(r.point(v(0,.0475)).y);
  }finally{m.dispose();}}
  assert.ok(crests[1]-crests[0]>.075,`the high fan did not rise: ${crests}`);
});
test('feature does not claim a future non-Natsuko yari mount',async()=>{
  const {natsukoFlourish}=await import('../../js/anim/natsuko-flourish.js');
  const f={def:BY_ID.rensei},play=()=>42;
  assert.equal(natsukoFlourish(new T.Group(),new T.Group(),f,play),play);
});
test('voiced first round retains both speakers, handoff and fight stamps',async t=>{
  t.mock.method(Math,'random',()=>.25);
  const audio=new Proxy({voice:(_id,kind,side)=>kind==='intro'?(side===1?1.5:1.2):0},{get:(o,k)=>o[k]??quiet[k]});
  const m=match(audio);try{await new Promise(setImmediate);m.render();const first=rig(m.sprites[0]),second=rig(m.sprites[1]);
    assert.equal(m.replyFrame,99);toPF(m,32);assert.ok(first.axis().y<-.99&&second.axis().y>.99);
    toPF(m,70);assert.ok(first.axis().y>.999,'early speaker returned to planted carry');
    toPF(m,99);assert.equal(m.f[0].emoteCue,null);assert.equal(m.f[1].sf-m.f[1].emoteCue.startFrame,1);assert.equal(m.fightFrame,206);
    toPF(m,130);assert.ok(first.axis().y>.999&&second.axis().y<-.99);toPF(m,205);assert.equal(m.phase,'intro');assert.ok(second.axis().y>.999);
    m.step();assert.equal(m.phase,'fight');assert.equal(m.f[1].emoteCue,null);
  }finally{m.dispose();}
});
test('round win extends forward and slightly across; the hand follows the forearm',async()=>{
  for(const side of [0,1]){const m=match();try{await new Promise(setImmediate);ko(m,side);toPF(m,110);
    const r=rig(m.sprites[side]),rows=[];
    for(let age=0;age<110;age++){
      if(age)m.step();const s=r.at('RightArm'), e=r.at('RightForeArm'), w=r.at('RightHand'), knuckle=r.at('RightHandMiddle1');
      const arm=w.clone().sub(s), fore=w.clone().sub(e);
      rows.push({arm, wrist:fore.angleTo(knuckle.sub(w)), elbow:s.clone().sub(e).angleTo(fore), q:r.get('RightHand').quaternion.clone()});
    }
    const end=rows.slice(65);assert.ok(end.every(p=>p.arm.x>.44 && p.arm.y<-.04 && p.arm.y>-.20 && p.arm.z<-.025 && p.arm.z>-.17),'missed the forward, slightly down and cross-body line');
    assert.ok(rows[55].arm.x-rows[12].arm.x>.21,'no visible extension during the spin');
    assert.ok(end.every(p=>p.elbow>2.25 && p.elbow<3.05 && p.wrist<.55),'locked elbow or bent wrist at extension');
    assert.ok(rows.slice(18).every(p=>p.q.angleTo(rows[18].q)<.012),'hand orientation drifted relative to the forearm');
  }finally{m.dispose();}}
});
