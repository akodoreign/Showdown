// NODE_PATH=<playwright-core parent> node tools/playtest/fighter-noon.cjs <served checkout> [screenshots dir]
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path');
(async () => {
  const browser = await chromium.launch({channel:'chrome', headless:true, args:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--mute-audio']});
  try {
    const page = await browser.newPage({viewport:{width:800,height:450}});
    const errors=[]; page.on('pageerror',e=>errors.push(String(e)));
    page.on('console',m=>{if(/Shader Error|VALIDATE_STATUS/.test(m.text())) errors.push(m.text());});
    for (const mode of ['paint','3d']) {
      const url=new URL(process.argv[2]);
      url.search=new URLSearchParams({p1:'natsuko',p2:'gendo',training:'1',arena:'scorpion_rooftops',stage:mode});
      await page.goto(url.href,{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.RokuganShowdown?.app.match,null,{timeout:120000});
      await page.evaluate(()=>{const a=RokuganShowdown.app;a.loop=()=>{};a.camera.position.set(0,2,9);a.camera.lookAt(0,1,0);});
      for(const id of ['scorpion_rooftops','plains_of_thunder','kaiu_wall','phoenix_temple','kakita_garden','scorpion_rooftops']) {
        const result=await page.evaluate(async id=>{
          const a=RokuganShowdown.app, T=await import('three'), {ARENA_BY_ID}=await import('./js/arena.js');
          if(a.arena.def.id!==id) await a.arena.load(ARENA_BY_ID[id]);
          const {renderer:r,scene,camera}=a, actors=a.match.sprites;
          const target=new T.WebGLRenderTarget(360,200);target.texture.colorSpace=T.SRGBColorSpace;
          const pixels=()=>{r.render(scene,camera);const p=new Uint8Array(target.width*target.height*4);r.readRenderTargetPixels(target,0,0,target.width,target.height,p);return p;};
          r.setRenderTarget(target);
          const hidden=[], lights=[];
          scene.traverse(o=>{if(o.isLight) lights.push(o);else if((o.isMesh||o.isPoints||o.isSprite||o.isLine)&&o.visible){let n=o;while(n&&!actors.some(s=>s.root===n))n=n.parent;if(!n){hidden.push(o);o.visible=false;}}});
          const before=pixels(), saved=lights.map(l=>[l.color.clone(),l.groundColor?.clone()]);
          for(const l of lights){l.color.set(0xff0000);l.groundColor?.set(0xff0000);}
          const after=pixels();
          lights.forEach((l,i)=>{l.color.copy(saved[i][0]);if(l.groundColor)l.groundColor.copy(saved[i][1]);});
          hidden.forEach(o=>o.visible=true); r.setRenderTarget(null);target.dispose();r.render(scene,camera);
          const sides=[{n:0,delta:0,mid:0},{n:0,delta:0,mid:0}];
          for(let i=0;i<before.length;i+=4){if(before[i]+before[i+1]+before[i+2]<45)continue;
            const side=sides[(i/4)%360<180?0:1];side.n++;side.mid+=before[i+1];for(let c=0;c<3;c++)side.delta+=Math.abs(before[i+c]-after[i+c]);}
          return {painted:a.arena.painted,sides:sides.map(s=>({pixels:s.n,meanGreen:s.mid/s.n,delta:s.delta}))};
        },id);
        console.log(mode,id,JSON.stringify(result));assert.equal(result.painted,mode==='paint');
        if(process.argv[3]){fs.mkdirSync(process.argv[3],{recursive:true});await page.locator('#view').screenshot({path:path.join(process.argv[3],`${mode}-${id}.png`)});}
        for(const side of result.sides){assert(side.pixels>200,'missing visible fighter');assert(side.meanGreen>24,'fighter too dark');
          if(id==='kakita_garden')assert(side.delta>side.pixels,'daytime still responds to stage lights');
          else assert.equal(side.delta,0,'dark-stage light leaked onto fighter');}
      }
    }
    assert.deepEqual(errors,[]);
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
