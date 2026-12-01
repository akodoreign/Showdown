// Real WebGL match and character-select regression. Pass output directory, game URL,
// then optional actor:costume filters. Requires the same playwright-core as shot.js.
const fs=require('node:fs'),path=require('node:path');
const {createHash}=require('node:crypto');
const {chromium}=require('playwright-core');
const [out='wardrobe-review',url='http://127.0.0.1:8765',...filters]=process.argv.slice(2);
const save=(file,data)=>fs.writeFileSync(path.join(out,file),Buffer.from(data.split(',')[1],'base64'));
const gameRoot=path.resolve(__dirname,'..','..');
const hash=rel=>createHash('sha256').update(fs.readFileSync(path.join(gameRoot,rel))).digest('hex');
const versions=([actor,costume])=>({body:hash(`art/True3d/${actor}/combat-body.glb`),
  clothing:hash(`art/True3d/tailoring/${actor}-${costume}.glb`),renderer:hash('js/live-fighter.js'),
  bind:hash('js/live-skin.js'),garments:hash('js/tailoring.js'),match:hash('js/game.js'),rig:hash('js/showdown-rig.json'),
  scale:hash('js/body-scale.js'),pose:hash('js/fighter-pose.js'),fighter:hash('js/fighter.js'),
  ...Object.fromEntries(fs.readdirSync(path.join(gameRoot,'art','True3d','tailoring')).filter(x=>x.endsWith('.png')).sort()
    .map(x=>[x,hash('art/True3d/tailoring/'+x)]))});

(async()=>{
  fs.mkdirSync(out,{recursive:true});
  const browser=await chromium.launch({channel:'chrome',headless:true,args:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--mute-audio']});
  try {
    const errors=[];
    async function page() {
      const p=await browser.newPage({viewport:{width:1280,height:720}});
      p.on('pageerror',e=>errors.push(String(e)));
      p.on('console',m=>{if (/sprite fallback|Live fighter index unavailable|VALIDATE_STATUS/.test(m.text())) errors.push(m.text());});
      return p;
    }
    if(filters.includes('--arena-bout')){
      // Separate native-camera evidence: preserve the scene, HUD and opposing fighter.
      const p=await page();
      await p.goto(url+'/index.html?fighters=live&p1=mitsue&p1Outfit=default&p2=natsuko&p2Outfit=miko&cpu=&timer=0&arena=kakita_garden');
      await p.waitForFunction(()=>window.RokuganShowdown?.app?.match,null,{timeout:180000});
      await p.evaluate(()=>{
        const app=window.RokuganShowdown.app,m=app.match;app.loop=()=>{};
        m.readHumans=()=>[{x:0},{x:0}];
        for(let i=0;i<800 && m.phase!=='fight';i++)m.step();
        if(m.phase!=='fight' || m.sprites.some(v=>!v.pattern?.length))throw Error('Missing live bout');
      });
      for(const [stage,label] of ['intact','torn','shredded','wraps'].entries()){
        await p.evaluate(stage=>{
          const a=window.RokuganShowdown.app,m=a.match;
          function play(inputs,n){
            m.readHumans=()=>inputs;
            for(let i=0;i<n;i++){m.step();a.fx.update(1/60);a.arena.update(1/60,m.time);}
          }
          if(stage){
            for(let target=0;target<2;target++){
              play([{x:0},{x:0}],90);
              m.f[0].x=-.39;m.f[1].x=.39;
              play(m.f.map((_,i)=>({x:0,btn:i!==target?'C':undefined})),1);
              for(let i=0;i<60 && m.sprites[target].garmentStage!==stage;i++)play([{x:0},{x:0}],1);
              if(m.sprites[target].garmentStage!==stage)throw Error('Heavy did not land');
            }
          }
          play([{x:0},{x:0}],80);
          m.f[0].x=-1.05;m.f[1].x=1.05;
          play(m.f.map((_,i)=>({x:0,btn:i===stage%2?'C':undefined})),1);
          play([{x:0},{x:0}],8);
          a.renderer.render(a.scene,a.camera);
        },stage);
        await p.waitForTimeout(1000);  // let the normal HUD announcements finish fading
        await p.screenshot({path:path.join(out,'bout-'+label+'.png')});
      }
      if(errors.length)throw Error(errors.join('\n'));
      console.log('Mixed live-camera bout: both combatants reached wraps by actual landed heavy attacks.');
      return;
    }
    const menu=await page();
    await menu.goto(url+'/index.html?fighters=live');
    await menu.getByText('Versus CPU',{exact:true}).dispatchEvent('click');
    await menu.locator('.cell').filter({hasText:'Gendo'}).dispatchEvent('click');
    await menu.locator('.p1 .outfit-cycle').dispatchEvent('click');
    await menu.waitForFunction(()=>window.RokuganShowdown.app.showcase.slots[0]?.key==='gendo|field',null,{timeout:120000});
    await menu.screenshot({path:path.join(out,'selection.png')});
    const choices=await menu.evaluate(async()=>{
      const rs=window.RokuganShowdown, all=[];
      for (const {id} of rs.roster) {
        const options=await rs.outfits(id);
        if (!options.length) throw Error(`No choices for ${id}`);
        for (const c of ['default',...options.map(x=>x.id)]) all.push([id,c]);
      }
      return all;
    });
    await menu.close();
    const selected=choices.filter(x=>!filters.length || filters.includes(x.join(':')) || filters.includes(x[0]));
    if(!selected.length) throw Error('No matching catalog rows');
    const report=[];
    for (let k=0;k<selected.length;k+=2) {
      const pair=[selected[k],selected[k+1] ?? selected[k]];
      const inputs=pair.map(versions);
      const p=await page(), params=new URLSearchParams({p1:pair[0][0],p1Outfit:pair[0][1],p2:pair[1][0],p2Outfit:pair[1][1],cpu:'',timer:'0',arena:'kakita_garden'});
      await p.goto(url+'/index.html?fighters=live&'+params);
      await p.waitForFunction(()=>window.RokuganShowdown?.app?.match,null,{timeout:180000});
      if (!k) await p.screenshot({path:path.join(out,'match.png')});
      const result=await p.evaluate(async pair=>{
        const THREE=await import('three');
        const {samplePose,retarget}=await import(new URL('js/fighter-pose.js',document.baseURI));
        const app=window.RokuganShowdown.app, m=app.match, views=m.sprites;
        app.loop=()=>{};
        if (views.some((s,i)=>!s.pattern?.length || s.f.def.costume!==pair[i][1])) throw Error('Wrong outfit or fallback: '+JSON.stringify(pair));
        m.phase='fight'; m.hitstop=m.slow=m.freeze=0;
        const neutral=()=>{for(const f of m.f){f.y=0;f.toNeutral();f.invuln=0;f.flash=0;f.rageT=0;f.vx=f.vy=0;}};
        const strike=(target,name,blocked=false)=>{
          neutral();const att=m.f[1-target],def=m.f[target];att.startNormal(name);att.mf=att.move.startup;
          def.intent={x:blocked?-1:0};att.hitDoneFrame=-1;
          m.hit(att,def,att.move);
          m.hitstop=m.freeze=m.slow=0;
        };
        const assert=(cond,msg)=>{if(!cond) throw Error(msg);};
        const landHeavy=target=>{
          neutral();m.phase='fight';m.f[0].x=-.37;m.f[1].x=.37;m.hitstop=m.slow=m.freeze=0;
          const before=m.f[target].hp,stage=views[target].garmentStage;
          for(let frame=0;frame<55 && views[target].garmentStage===stage;frame++){
            m.readHumans=()=>m.f.map((_,i)=>({x:0,btn:i!==target && frame===0?'C':undefined}));
            m.step();
          }
          assert(views[target].garmentStage===stage+1 && m.f[target].hp<before,'In-range heavy input did not damage defender and cloth');
        };
        for (const [i,v] of views.entries()) {
          strike(i,'heavy',true);assert(v.garmentStage===0,'Blocked heavy advanced');
          strike(i,'light');assert(v.garmentStage===0,'Light hit advanced');
        }
        const cards=views.map(()=>document.createElement('canvas'));
        const w=225,h=256, headings=['Idle / front','Walk / side','Heavy / front','Kick / rear'];
        const rgb=new THREE.Color(0x303a44);
        for(const c of cards){c.width=4*w;c.height=5*(h+20)+27;}
        const cam=new THREE.PerspectiveCamera(32,app.camera.aspect,.05,30);
        const oldbg=app.scene.background;
        const named=['Intact','Torn','Shredded','Wraps'];
        const counts=views.map(()=>[]), actualFrames=[],reference=[], extraFrames=views.map(()=>[]);
        let mikoRear;
        const audit=pair.some(([actor,id])=>(actor==='natsuko' && id==='miko') || (actor==='mitsue' && id==='default'));
        const wrapPixels=views.map(()=>[]), masks=[0x000000,0xff00ff].map(color=>new THREE.MeshBasicMaterial({color,side:THREE.DoubleSide,toneMapped:false}));
        const maskCanvas=document.createElement('canvas');maskCanvas.width=w;maskCanvas.height=h;
        const readMask=maskCanvas.getContext('2d',{willReadFrequently:true});
        function referencePose(stage) {
          const v=views.find(view=>view.f.def.id==='mitsue' && view.f.def.costume==='default');
          if(!v)return;
          // A separate controlled comparison on the installed actor. The
          // contact sheets below still run the real armed Match.step animation.
          const {renderer:r,scene}=app, size=r.getSize(new THREE.Vector2()),prevBg=scene.background;
          const pos=v.root.position.clone(),rot=v.model.quaternion.clone(),scale=v.root.scale.clone();
          v.root.position.set(0,0,0);v.model.quaternion.identity();v.root.scale.setScalar(1);
          const f={def:{weapon:'fists'},state:'pose',frame:'heavy_s',sf:0,side:1,facing:1,intent:{x:1}};
          v.skin.apply(retarget(v.skin.rest,v.assets.rig.height,samplePose(v.assets.bank,v.assets.classes,f),'fists'),1);
          const layer=17, camera=new THREE.PerspectiveCamera(28,800/700,.01,100);
          camera.position.set(0,.87,4.6);camera.lookAt(0,.87,0);camera.layers.set(layer);
          const lights=[new THREE.HemisphereLight(0xffffff,0x776b75,2),new THREE.DirectionalLight(0xffffff,2)];
          lights[1].position.set(-2,3,4);
          for(const l of lights){scene.add(l);l.layers.set(layer);}
          const surfaces=[...v.pattern,...v.skin.sections.get('body').children];
          for(const m of surfaces)m.layers.enable(layer);
          scene.background=new THREE.Color(0x30353b);r.setSize(800,700,false);r.render(scene,camera);
          reference.push(r.domElement.toDataURL('image/webp',.94));
          for(const m of surfaces)m.layers.disable(layer);
          scene.remove(...lights);scene.background=prevBg;r.setSize(size.x,size.y,false);
          v.root.scale.copy(scale);v.root.position.copy(pos);v.model.quaternion.copy(rot);
        }
        function snapshot(stage,pose,only=null) {
          app.scene.background=rgb;
          for (const [side,v] of views.entries()) {
            if(only!==null && only!==side)continue;
            const c=cards[side],ctx=c.getContext('2d'), x=pose*w, y=27+stage*(h+20);
            if(!stage && !pose){
              ctx.fillStyle='#19212a';ctx.fillRect(0,0,c.width,c.height);ctx.fillStyle='#f6eadb';ctx.font='bold 17px sans-serif';
              ctx.fillText(pair[side].join(' / ')+'  ·  live match',9,20);
            }
            const bit=15;
            cam.layers.set(bit);
            app.scene.traverse(o=>{if(o.isLight)o.layers.enable(bit);});
            v.root.traverse(o=>o.layers.enable(bit));
            const angle=(stage===4?[.75,Math.PI-.4,1.1,Math.PI-.6]:[.1,1.3,.28,Math.PI-.30])[pose];
            const dir=new THREE.Vector3(Math.sin(angle),0,Math.cos(angle));
            dir.transformDirection(v.model.matrixWorld);
            const height=v.assets.rig.height*v.root.scale.y;
            const target=new THREE.Vector3(v.root.position.x,v.root.position.y+height*.48,0);
            cam.position.copy(target).addScaledVector(dir,height*1.98);cam.position.y=target.y+.02;
            cam.lookAt(target);app.renderer.render(app.scene,cam);
            const src=app.renderer.domElement, sh=src.height, sw=sh*w/h;
            ctx.drawImage(src,(src.width-sw)/2,0,sw,sh,x,y,w,h);
            const label=stage===4?['Guard / ¾','Crouch / rear','Jump / side','Heavy windup / rear'][pose]:headings[pose];
            ctx.fillStyle='#d9e2df';ctx.font='13px sans-serif';ctx.fillText((named[stage]??'Intact')+' · '+label,x+5,y+h+15);
            if(audit && stage!==4){
              const originals=[];
              v.root.traverse(o=>{if(o.isMesh){originals.push([o,o.material]);o.material=masks[Number(o.material.name==='wrap')];}});
              app.renderer.render(app.scene,cam);readMask.drawImage(src,(src.width-sw)/2,0,sw,sh,0,0,w,h);
              const pixels=readMask.getImageData(0,0,w,h).data;let count=0;
              for(let i=0;i<pixels.length;i+=4) if(pixels[i]>150 && pixels[i+1]<65 && pixels[i+2]>150)count++;
              wrapPixels[side].push(count);
              for(const [o,mat] of originals)o.material=mat;
            }
            if(stage===0 && pose===3 && pair[side][0]==='natsuko' && pair[side][1]==='miko'){
              const close=new THREE.PerspectiveCamera(26,720/740,.02,55),aim=new THREE.Vector3(v.root.position.x,1.10,0);
              close.position.copy(aim).addScaledVector(new THREE.Vector3(0,0,-1).transformDirection(v.model.matrixWorld),2.1);
              close.lookAt(aim);close.layers.set(bit);
              const sz=app.renderer.getSize(new THREE.Vector2());
              app.renderer.setSize(720,740,false);app.renderer.render(app.scene,close);
              mikoRear=app.renderer.domElement.toDataURL('image/webp',.94);app.renderer.setSize(sz.x,sz.y,false);
            }
            v.root.traverse(o=>o.layers.disable(bit));
          }
          app.scene.background=oldbg;
        }
        for (let stage=0;stage<4;stage++) {
          if(stage===1)for(let i=0;i<2;i++)landHeavy(i);
          if(stage===2)for(let i=0;i<2;i++){
            strike(i,'heavy');const att=m.f[1-i];m.hit(att,m.f[i],att.move);
            assert(views[i].garmentStage===stage,'One landed impact counted twice');
          }
          if (stage===2) {
            m.timeUp();m.pf=220;m.koStep();
            assert(m.round===2 && views.every(v=>v.garmentStage===2),'Damage lost between rounds');
            m.phase='fight';
          }
          if(stage===3) {
            strike(0,'heavy');assert(views[0].garmentStage===3,'Third landed heavy did not reveal wraps');
            if(audit){m.f[1].hp=1;strike(1,'light');assert(m.phase==='ko','KO hit did not end round');}
            else m.timeUp();
            assert(views.every(v=>v.garmentStage===3),'End of round two did not force both to wraps');
          }
          assert(views.every(v=>v.garmentStage===stage),'Wrong damage stage');
          for(const [i,v] of views.entries()) counts[i].push(v.pattern.reduce((a,g)=>a+(g.visible?(g.geometry.drawRange.count===Infinity?g.geometry.index.count:g.geometry.drawRange.count):0),0)/3);
          if(stage===3) for (const v of views) {
            assert(!v.pattern.some(o=>o.visible),'Garment leaked through final stage');
            assert(v.skin.sections.get('body')?.children.every(o=>!o.material.transparent),'Base wraps not opaque');
          }
          referencePose(stage);
          for (let pose=0;pose<4;pose++) {
            neutral();m.phase='fight';m.f[0].x=-2.3;m.f[1].x=2.3;m.hitstop=m.freeze=m.slow=0;
            for(let frame=0;frame<(pose<2?17:24);frame++) {
              const inputs=m.f.map(()=>({x:pose===1?1:0,btn:frame===0 && pose===2?'C':frame===0 && pose===3?'D':undefined}));
              m.readHumans=()=>inputs;
              m.step();
              if(pose>=2 && m.f.every(f=>f.move && f.mf>=f.move.startup+1))break;
            }
            actualFrames.push(m.f.map(f=>f.frame));snapshot(stage,pose);
          }
          if(stage===0){
            for(let pose=0;pose<4;pose++)for(let side=0;side<2;side++){
              neutral();m.phase='fight';m.f[0].x=-2.3;m.f[1].x=2.3;m.hitstop=m.freeze=m.slow=0;
              if(!pose)strike(side,'heavy',true);
              for(let frame=0;frame<[4,12,16,6][pose];frame++){
                m.readHumans=()=>m.f.map((_,i)=>({x:!pose && i===side?-1:0,down:pose===1,up:pose===2 && frame===0,btn:pose===3 && frame===0?'C':undefined}));
                m.step();
              }
              extraFrames[side].push(m.f[side].frame);
              snapshot(4,pose,side);
            }
          }
        }
        for(const c of counts)assert(c[0]>c[1] && c[1]>c[2] && c[2]>0 && c[3]===0,'Missing damage geometry');
        if(audit){
          assert(views.every(v=>v.skin.sections.get('body').children.some(m=>m.material.name==='wrap')),'No mounted opaque wrap surface');
          await app.startMatch(app.lastOpts);
          assert(app.match.sprites.every((v,i)=>v.garmentStage===0 && v.f.def.costume===pair[i][1]),'Rematch lost outfit or carried damage');
          const miko=app.match.sprites.find(v=>v.f.def.id==='natsuko' && v.f.def.costume==='miko');
          if(miko){
            for(const state of ['intro','idle','win']){
              miko.f.state=state;miko.update(0);
              const ceremony=state!=='idle';
              assert(miko.stageProps.length && miko.stageProps.every(p=>p.visible===ceremony) &&
                miko.primaryMesh.visible===!ceremony,'Miko ceremony/weapon switch failed in '+state);
            }
          }
        }
        return {images:cards.map(c=>c.toDataURL('image/webp',.91)),counts,actualFrames,extraFrames,reference,wrapPixels,mikoRear};
      },pair);
      for(let i=0;i<(selected[k+1]?2:1);i++){
        if(JSON.stringify(versions(pair[i]))!==JSON.stringify(inputs[i])) throw Error('Input changed during capture: '+pair[i].join(':'));
        save(pair[i].join('-')+'.webp',result.images[i]);
        report.push({actor:pair[i][0],costume:pair[i][1],triangles:result.counts[i],frames:result.actualFrames.map(a=>a[i]),
          rangeOfMotion:result.extraFrames[i],sha256:inputs[i],
          ...(result.wrapPixels[i].length?{visibleOpaqueWrapPixels:result.wrapPixels[i]}:{})});
      }
      result.reference.forEach((img,i)=>save('mitsue-reference-heavy-'+['intact','torn','shredded','wraps'][i]+'.webp',img));
      if(result.mikoRear)save('miko-rear-kick.webp',result.mikoRear);
      fs.writeFileSync(path.join(out,'report.json'),JSON.stringify({results:report,errors},null,2)+'\n');
      console.log(pair.map(x=>x.join(':')).join(', '),'OK');
      await p.close();
    }
    if(errors.length) throw Error(errors.join('\n'));
  } finally {await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
