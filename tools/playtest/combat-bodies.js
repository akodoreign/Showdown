// node combat-bodies.js <game-url> <output-directory> [fighter ids...]
// Drives real Match/Fighter/LiveFighter updates. Only the inspection camera and lighting are replaced.
const fs=require('node:fs');
const path=require('node:path');
const assert=require('node:assert/strict');
const {createHash}=require('node:crypto');
const {chromium}=require('playwright-core');

async function run() {
  const [url,out,...requested]=process.argv.slice(2);
  assert(url&&out,'supply the game URL and output directory');
  fs.mkdirSync(out,{recursive:true});
  const browser=await chromium.launch({channel:'chrome',headless:true,args:['--use-angle=d3d11','--ignore-gpu-blocklist','--mute-audio']});
  try {
    let page=await browser.newPage({viewport:{width:960,height:600}});
    const responses=new Map();
    page.on('response',r=>{
      const m=new URL(r.url()).pathname.match(/\/True3d\/([^/]+)\/combat-body\.glb$/);
      if (m && r.ok()) responses.set(m[1],r.body().then(b=>createHash('sha256').update(b).digest('hex')));
    });
    page.on('pageerror',err=>console.error('page:',err.message));
    page.on('console',m=>{if (m.type()==='warning' && /fallback|unavailable/i.test(m.text())) console.error(m.text());});
    const liveURL=new URL(url); liveURL.searchParams.set('fighters','live');
    await page.goto(liveURL.href);
    await page.waitForFunction(()=>window.RokuganShowdown?.app);
    const roster=await page.evaluate(()=>window.RokuganShowdown.roster.map(x=>x.id));
    const ids=requested.length?requested:roster;
    for (let k=0;k<ids.length;k+=2) {
      const pair=[ids[k],ids[k+1]??ids[k]];
      if (k) {
        await page.reload();
        await page.waitForFunction(()=>window.RokuganShowdown?.app);
      }
      const shots=await page.evaluate(async pair=>{
        const app=window.RokuganShowdown.app;
        app.loop=()=>{};
        await app.startMatch({p1:pair[0],p2:pair[1],arena:'kakita_garden',cpu:{},rounds:1,timer:0});
        const match=app.match,THREE=await import('three');
        if (match.sprites.some(s=>!s.skin?.bodyFit)) throw Error('A fighter fell back to sprites or lost the body fit');
        const W=440,H=490, render=app.renderer;
        const studio=new THREE.Scene();studio.background=new THREE.Color(0x424957);
        studio.add(new THREE.HemisphereLight(0xfffaf4,0xb6b8bf,1.55));
        const key=new THREE.DirectionalLight(0xffefe0,1.65);key.position.set(-2,3,3);studio.add(key);
        const back=new THREE.DirectionalLight(0xa6c9e8,.7);back.position.set(1,2,-3);studio.add(back);
        const result=Object.fromEntries(pair.map(id=>[id,{}]));
        for (const f of match.f) f.toNeutral();
        match.phase='fight';match.f[0].x=-2.4;match.f[1].x=2.4;
        const step=n=>{for(let i=0;i<n;i++){app.input.poll();match.step();}};
        step(18);
        render.render(app.scene,app.camera);
        const arena=render.domElement.toDataURL('image/png').split(',')[1];
        for (const s of match.sprites) s.wearDamage(3);
        render.setPixelRatio(1);render.setSize(W,H,false);
        function capture(label,dir) {
          for(let index=0;index<2;index++) {
            const s=match.sprites[index],f=match.f[index],body=s.skin.sections.get('body'),vis=[];
            for(const o of s.model.children) if(o!==body&&!o.isBone) {vis.push([o,o.visible]);o.visible=false;}
            studio.add(s.root);
            s.root.updateMatrixWorld(true);
            const box=new THREE.Box3();
            for (const m of body.children) {m.computeBoundingBox();box.union(m.boundingBox.clone().applyMatrix4(m.matrixWorld));}
            const center=box.getCenter(new THREE.Vector3()), rest=label==='rest-lineup';
            const tall=rest?2.04:Math.max(1.86,box.max.y-box.min.y+.12);
            if (rest) center.y=.97;
            const wide=rest?tall*W/H:Math.max(tall*W/H,box.max.x-box.min.x+.12);
            const cam=new THREE.OrthographicCamera(-wide/2,wide/2,tall/2,-tall/2,.01,12);
            const v=new THREE.Vector3(...dir).transformDirection(s.model.matrixWorld);
            cam.position.copy(center).addScaledVector(v,4);
            cam.lookAt(center);render.render(studio,cam);
            const images=result[f.def.id];
            const stretch=[];
            if (label==='front-heavy' || label==='kick') for (const mesh of body.children) {
              const geo=mesh.geometry, pos=geo.getAttribute('position'), ix=geo.index.array;
              const p=pos.array, posed=new Float32Array(p.length), vec=new THREE.Vector3();
              for (let i=0;i<pos.count;i++) mesh.applyBoneTransform(i,vec.fromBufferAttribute(pos,i)).toArray(posed,i*3);
              let worst=null, over=0, measured=0;
              for (let t=0;t<ix.length;t+=3) for (let k=0;k<3;k++) {
                const a=ix[t+k]*3,b=ix[t+(k+1)%3]*3;
                const before=Math.hypot(p[a]-p[b],p[a+1]-p[b+1],p[a+2]-p[b+2]);
                if (before<.002) continue;
                const after=Math.hypot(posed[a]-posed[b],posed[a+1]-posed[b+1],posed[a+2]-posed[b+2]);
                measured++;if (after-before>.015 && after/before>2.5) over++;
                if (!worst || after-before>worst.added) worst={added:after-before,before,after,rest:[...p.slice(a,a+3)]};
              }
              stretch.push({material:mesh.material.name,worst,over,measured});
            }
            images[label]={image:render.domElement.toDataURL('image/png').split(',')[1],state:f.state,frame:f.mf,stretch,
              restHeight:s.assets.rig.height,scale:s.root.scale.y,bounds:[box.min.toArray(),box.max.toArray()]};
            app.scene.add(s.root);
            for(const [o,visible] of vis) o.visible=visible;
          }
        }
        const saved=match.sprites.map(s=>Object.entries(s.skin.bones).map(([name,b])=>{
          const rec=[b,b.position.clone(),b.quaternion.clone()];
          b.position.copy(s.skin.rest[name]);b.quaternion.identity();return rec;
        }));
        capture('rest-lineup',[0,0,1]);
        for(const actor of saved)for(const [b,pos,q] of actor){b.position.copy(pos);b.quaternion.copy(q);}
        capture('front-guard',[0,0,1]);
        const realRead=match.readHumans.bind(match);
        match.readHumans=()=>match.f.map(f=>({x:f.facing,down:false,up:false,btn:null}));
        step(13); capture('rear-walk',[.16,.06,-1]);
        match.readHumans=realRead;
        for(const f of match.f){f.toNeutral();f.startNormal('kick');}
        step(Math.max(7,match.f[0].move.startup));
        capture('kick',[.72,.05,.82]);capture('rear-kick',[-.27,.09,-1]);
        for(const f of match.f){f.toNeutral();f.startNormal('heavy');}
        step(Math.max(5,Math.round(match.f[0].move.startup*.74)));
        capture('raised-shoulder',[.92,.06,-.55]);capture('front-heavy',[-.49,.03,.87]);
        match.readHumans=()=>match.f.map(()=>({x:0,down:true,up:false,btn:null}));
        for (const f of match.f)f.toNeutral();
        step(14);capture('crouch',[.84,.04,.62]);
        return {result,arena};
      },pair);
      const save=(name,image)=>fs.writeFileSync(path.join(out,name+'.png'),Buffer.from(image,'base64'));
      save(pair.join('-')+'-arena',shots.arena);
      for (const [id,poses] of Object.entries(shots.result)) {
        assert.equal(poses.kick.state,'attack');
        assert.equal(poses['rear-walk'].state,'walk');
        assert.equal(poses.crouch.state,'crouch');
        const rest=poses['rest-lineup'];
        assert(Math.abs(rest.bounds[1][1]-rest.bounds[0][1]-rest.restHeight*rest.scale)<.002,id+' was scaled twice');
        for(const [name,rec] of Object.entries(poses)) {
          assert(rec.bounds.flat().every(Number.isFinite),id+' has nonfinite posed bounds');
          save(id+'-'+name,rec.image);delete rec.image;
        }
        poses.loadedSha256=await responses.get(id);
        assert(poses.loadedSha256,id+' has no native body response');
        fs.writeFileSync(path.join(out,id+'.json'),JSON.stringify(poses,null,2));
      }
      console.log('Captured',pair.join(' / '));
    }
  } finally {await browser.close();}
}
run().catch(e=>{console.error(e);process.exitCode=1;});
