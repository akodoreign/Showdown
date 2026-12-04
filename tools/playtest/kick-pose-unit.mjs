import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
// Run normally for the installed native records; KICK_PUBLIC=1 forces manifest 404.
// KICK_ACTORS=comma,separated limits the full roster run.
const repo = new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',repo).href;
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);}});
const realFetch=globalThis.fetch, OriginalRequest=globalThis.Request;
const noPack=process.env.KICK_PUBLIC==='1';
Object.assign(globalThis,{self:globalThis,location:{href:repo.href},ProgressEvent:class{},
  Request:class extends OriginalRequest {constructor(u,o){super(typeof u==='string'?new URL(u,repo):u,o);}},
  createImageBitmap:async()=>({width:1,height:1,close(){}}),
  document:{createElement:()=>({getContext:()=>new Proxy({},{get:(_,k)=>/Gradient$/.test(k)?()=>({addColorStop(){}}):()=>{}})})},
  async fetch(request){const url=new URL(request?.url??request,repo); if(url.protocol==='blob:')return realFetch(request);
    assert.ok(url.href.startsWith(repo.href));if(noPack&&url.pathname.includes('/local-motions-pack/'))return new Response(null,{status:404});
    try{return new Response(readFileSync(url));}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}
});
const T=await import(three), {loadFighters,createFighterVisual}=await import('../../js/live-fighter.js');
const {BY_ID}=await import('../../js/roster.js'), {Fighter}=await import('../../js/fighter.js');
const v=()=>new T.Vector3();
const actors=process.env.KICK_ACTORS?.split(',')??Object.keys(BY_ID);
for(const id of actors)test(`${id} fitted combat kicks (${noPack?'public':'installed'})`,async()=>{
  const game={phase:'fight',pf:0,f:[],projectiles:[],audio:{voice(){}}}, f=new Fighter(BY_ID[id],1,game);game.f.push(f);
  f.state='idle';const source=await loadFighters([f.def]), visual=createFighterVisual(f,new T.Scene(),source.views[0]);
  const {model,root}=visual,body=model.getObjectByName('Body_Base');assert.ok(body.isSkinnedMesh);
  const h=body.geometry.boundingBox.getSize(v()).y;
  const at=n=>{const w=model.getObjectByName(n).getWorldPosition(v());return w.set((w.x-f.x)*f.facing,w.y-f.y,w.z-f.z);};
  const ankles=()=>['Left','Right'].map(s=>at(s+'Foot'));
  const skinPos=body.geometry.attributes.position,pt=v();
  const skinFloor=()=>{let low=Infinity;for(let i=0;i<skinPos.count;i++){
    body.getVertexPosition(i,pt);low=Math.min(low,pt.applyMatrix4(body.matrixWorld).y-f.y);}return low;};
  const palms=()=>at('LeftHandMiddle1').distanceTo(at('RightHandMiddle1'));
  const poleParts=[];
  const held=[];model.traverse(n=>{if(n.name.startsWith('Held_'))held.push(n);});
  held.filter(n=>/^Held_(Bo|Yari|Tetsubo)$/.test(n.name)).forEach(n=>n.traverse(m=>{if(m.isMesh)poleParts.push([n,m]);}));
  // Use the deformed sole, not only the ankle proxy, for floor contact.
  const sole=[],positions=body.geometry.attributes.position,point=v();
  for(let i=0;i<positions.count;i++)if(positions.getY(i)<body.geometry.boundingBox.min.y+.04*h)sole.push(i);
  function soleHeight(){let low=Infinity;for(const i of sole){body.getVertexPosition(i,point);low=Math.min(low,point.applyMatrix4(body.matrixWorld).y);}return low-f.y;}
  // Actual triangle edges at the hip crease (not joint-to-joint lengths).
  const crease={shogen:[2215,2214],tamotsu:[10968,10970]}[id];
  const length=()=>body.getVertexPosition(crease[0],v()).distanceTo(body.getVertexPosition(crease[1],v()));
  const rest=crease?v().fromBufferAttribute(positions,crease[0]).distanceTo(v().fromBufferAttribute(positions,crease[1])):0;
  const tick=()=>{game.pf++;visual.update();root.updateMatrixWorld(true);};
  try{await new Promise(setImmediate);
    const {localMotions,nativeRecord}=await import('../../js/anim/local-motions.js');
    const manifest=await localMotions();
    const installed=manifest.length>0;
    if(installed)for(const folder of ['mma-kick','downloads--kicking-2-97f5df12d5','downloads--kicking-1a57d8c175','downloads--leg-sweep-1e185c8609']){
      assert.ok(await nativeRecord(manifest.find(e=>e.folder===folder),id),`${id}: missing fitted record ${folder}`);
    }
    for(const facing of [1,-1])for(const disarmed of [false,true])for(const name of ['sweep','kick','crKick','heavyKick']){
      Object.assign(f,{state:['sweep','crKick'].includes(name)?'crouch':'idle',facing,disarmed,x:.32,z:-.12,move:null});for(let j=0;j<8;j++){f.sf=j;tick();}
      const neutral=ankles(),grip=palms(),toeStart=['Left','Right'].map(side=>at(side+'ToeBase'));
      const guardEdge=crease?length():0;
      f.startNormal(name);
      const {startup,active,total}=f.move,feet=[],turn=[],torso=[],handFloor=[],balls=[],extension=[],reach=[];let lastKnees;
      for(let i=0;i<total;i++){
        f.mf=f.sf=i;tick();feet.push(ankles());
        if(name==='heavyKick'){
          balls.push(['Left','Right'].map(side=>at(side+'ToeBase')));
          const hipLine=at('LeftUpLeg').sub(at('RightUpLeg'));
          turn.push(Math.atan2(hipLine.x,hipLine.z));
        }
        if(name==='sweep'){
          const side=at('LeftUpLeg').sub(at('RightUpLeg'));
          for(const [prop,m] of poleParts)if(prop.visible){const p=m.geometry.attributes.position,e=m.matrixWorld.elements;let y=Infinity;
            for(let k=0;k<p.count;k++)y=Math.min(y,e[1]*p.getX(k)+e[5]*p.getY(k)+e[9]*p.getZ(k)+e[13]);
            assert.ok(y>=-.005,`${id} ${facing} ${disarmed}: sweep put ${prop.name} below floor (${y}) at ${i}`);}
          const min=skinFloor();assert.ok(min>-.006,`${id} ${facing} ${disarmed} sweep: skin under floor ${min} at ${i}`);
          balls.push(at('LeftToeBase'));
          const thigh=at('RightUpLeg'),knee=at('RightLeg'),foot=at('RightFoot');
          reach.push(at('RightToeBase').x-at('Hips').x);
          extension.push(thigh.distanceTo(foot)/(thigh.distanceTo(knee)+knee.distanceTo(foot)));
          turn.push(Math.atan2(side.x,side.z));torso.push(at('Head').sub(at('Hips')).normalize().y);
          handFloor.push(Math.min(at('LeftHand').y,at('RightHand').y)/h);
        }
        const knees=['Left','Right'].map(s=>at(s+'Leg'));
        if(lastKnees && name==='sweep')assert.ok(knees.every((k,j)=>k.distanceTo(lastKnees[j])<.17*h),`${id} sweep: discontinuous knee path at ${i}`);
        lastKnees=knees;
        if(crease && name==='heavyKick'){
          const posed=length();assert.ok(posed<=3*rest || posed-Math.max(rest,guardEdge)<=.065*h,
            `${id} ${name} ${facing} frame ${i}: hip crease ${crease} stretched to ${posed}`);
        }
        if(f.isActive()){
          const b=f.hitbox();const side=feet[i][0].x>feet[i][1].x?'Left':'Right';
          assert.ok(['Foot','ToeBase'].some(n=>{const {x,y}=model.getObjectByName(side+n).getWorldPosition(v());return x>=b.x0 && x<=b.x1 && y>=b.y0 && y<=b.y1;}),`${id} ${name} active limb outside hitbox at ${i} ${JSON.stringify(b)} ${JSON.stringify(at(side+'Foot'))}`);
        }
        if(i===startup+1 || i===startup+active || i===total-2)
          assert.ok(Math.abs(soleHeight())<.004*h,`${id} ${name}: sole lost ground contact at ${i}`);
        if(i===startup+1 && !disarmed && model.getObjectByName('Hip_Saya')){
          const sheath=model.getObjectByName('Hip_Saya');
          const blade=held.find(n=>/^Held_(Katana|Kodachi|Tanto)$/.test(n.name));
          assert.ok(blade && blade.getWorldPosition(v()).distanceTo(sheath.getWorldPosition(v()))<.008,`${id} ${name}: unrequested unsheathing`);
        }
        if(i===startup+1){
          const before=feet[i];visual.update();
          assert.ok(ankles().every((a,j)=>a.distanceTo(before[j])<1e-5),`${id} ${name}: hitstop drift`);
          if(!disarmed && ['bo','yari','tetsubo'].includes(f.def.weapon))assert.ok(Math.abs(palms()-grip)<.055,`${id} ${name}: lost two-handed carry ${palms()-grip}`);
          if(disarmed)assert.ok(held.every(n=>!n.visible),`${id} ${name}: revived a dropped weapon`);
        }
      }
      const first=startup+1,last=startup+active;
      const swing=feet[first][0].x>feet[first][1].x?0:1, support=1-swing;
      const contact=feet[first][swing],other=feet[first][support];
      const why=`${id} ${name} face=${facing} disarmed=${disarmed}`;
      assert.ok(contact.x-other.x>h*.24,`${why}: no forward strike: ${(contact.x-other.x)/h}`);
      for(let i=first;i<=last;i++){
        assert.ok(name==='sweep'?Math.hypot(balls[i].x-balls[first].x,balls[i].z-balls[first].z)<.001:feet[i][support].distanceTo(other)<h*.018,`${why}: support slipped`);
        const height=feet[i][swing].y/h;
        const [min,max]={kick:[.32,.63],crKick:[.07,.22],heavyKick:[.51,.83],sweep:[.02,.14]}[name];
        assert.ok(height>=min && height<=max,`${why}: ankle height ${height} at ${i}`);
      }
      const expected=installed?{sweep:1,kick:1,crKick:1,heavyKick:0}:{sweep:1,kick:0,crKick:0,heavyKick:1};
      assert.equal(swing,expected[name],`${why}: wrong donor leg`);
      if(name==='sweep'){
        for(const b of balls.slice(0,last+1))assert.ok(Math.hypot(b.x-balls[0].x,b.z-balls[0].z)<.002,`${why}: left forefoot slipped when loading`);
        if(id==='akuro'){
          // Before the full-body fit the active toe averaged .682 m ahead of the hips.
          assert.ok(reach.slice(first,last+1).reduce((a,b)=>a+b,0)/active>.72,`${why}: inadequate forward reach`);
        }
        assert.ok(Math.min(...extension.slice(first,last+1))>.97,`${why}: right leg tucked during contact`);
        const angle=turn.slice(1).reduce((sum,t,i)=>sum+Math.atan2(Math.sin(t-turn[i]),Math.cos(t-turn[i])),0);
        assert.ok(Math.abs(angle)>1.68*Math.PI&&Math.abs(angle)<2.32*Math.PI,`${why}: not one full hip turn: ${angle}`);
        assert.ok(Math.min(...torso.slice(first,last+1))<.44,`${why}: torso remained upright`);
        if(disarmed||!held.length)assert.ok(Math.min(...handFloor.slice(first-3,last+3))<.18,`${why}: free hand did not reach low`);
      }
      if(name==='heavyKick'){
        const sign=swing===1?1:-1, delta=turn[last]-turn[0];
        const setback=toeStart[support].x-balls[first][support].x;
        assert.ok(setback>.010*h && setback<.026*h,`${why}: expected a small rearward plant, got ${setback/h}`);
        for(let i=first;i<=last;i++)assert.ok(balls[i][support].distanceTo(balls[first][support])<.009*h,`${why}: support toe slid during contact`);
        if(id==='yosai' && installed)assert.ok(sign*(contact.z-feet[last][swing].z)>.265*h,`${why}: missing extra follow-through`);
        assert.ok(sign*Math.atan2(Math.sin(delta),Math.cos(delta))>.48,`${why}: hips did not turn into roundhouse`);
        assert.ok(sign*(contact.z-feet[last][swing].z)>.12*h,`${why}: striking ankle did not arc across the lane`);
      }
      if(name==='sweep')assert.ok((installed?1:-1)*(feet[last][swing].z-contact.z)>.09*h,`${why}: wrong or missing donor arc`);
      assert.ok(other.distanceTo(neutral[support])<.04*h,`${why}: lost planted ankle`);
      assert.ok(feet.at(-1)[swing].y<.17*h,`${why}: foot did not land during recovery`);
      f.toNeutral();tick();
      assert.ok(ankles().every((a,i)=>a.distanceTo(feet.at(-1)[i])<.10*h),`${why}: return pop`);
    }
    // Interrupt a real traveling stride, not an idle fixture with a walk flag.
    for(const facing of [-1,1]){
      const lifted=new Set();
      for(const name of ['kick','sweep'])for(const target of [0,1]){
        Object.assign(f,{state:'idle',sf:0,move:null,disarmed:false,facing,x:0,z:0});
        for(let j=0;j<8;j++){f.sf=j;tick();}const flat=ankles();
        f.state='walk';let before;
        for(let j=0;j<100;j++){
          f.sf=j;f.x+=.027*facing;tick();const a=ankles();
          if(a[target].y-flat[target].y>.018*h && a[target].y-a[1-target].y>.018*h){before=a;break;}
        }
        assert.ok(before,`${id}: missing traveling step`);lifted.add(target);
        const leftBall=at('LeftToeBase');f.startNormal(name);
        for(let i=0;i<=f.move.startup+1;i++){f.mf=f.sf=i;tick();}
        const a=ankles();if(name==='kick')assert.ok(a[target].y>.30*h && a[1-target].distanceTo(before[1-target])<.025*h,`${id}: replanted swing leg from walk`);
        else {const ball=at('LeftToeBase');assert.ok(a[1].x-a[0].x>.24*h,`${id}: changed sweep leg on walk entry`);
          assert.ok(Math.hypot(leftBall.x-ball.x,leftBall.z-ball.z)<.002,`${id}: walk-entry sweep slid its left ball`);}
      }
      assert.equal(lifted.size,2);
    }
  }finally{visual.dispose();source.dispose();}
});
