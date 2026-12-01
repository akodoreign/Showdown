// node atlas-fighters.js <game-url> [screenshot-directory]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright-core');

async function run() {
  const [base = 'http://127.0.0.1:8765', out] = process.argv.slice(2);
  if (out) await fs.mkdir(out, { recursive: true });
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=d3d11', '--ignore-gpu-blocklist', '--mute-audio'] });
  try {
    const page = await browser.newPage({ viewport: { width: 900, height: 680 } });
    page.setDefaultTimeout(45000);
    const errors = [];
    page.on('pageerror', e => { errors.push(e.message); console.error(e); });
    page.on('console', m => { if (m.type() === 'error' && /shader|WebGLProgram/i.test(m.text())) errors.push(m.text()); });
    await page.goto(base + '/index.html');
    await page.getByText('Versus — 2 Players', { exact: true }).dispatchEvent('click');
    const cell = name => page.locator('.cell').filter({ hasText: name });
    await cell('Sachiko').click();
    await page.waitForFunction(() => window.RokuganShowdown.app.showcase.slots[0]?.f.def.id === 'sachiko');
    const preview = await page.evaluate(() => {
      const { lf } = window.RokuganShowdown.app.showcase.slots[0];
      return { file: lf.sheet.tex.idle.t.name, fitted: lf.sheet.tex.idle.t.image instanceof HTMLCanvasElement };
    });
    assert.match(preview.file, /\/sprites3d\/sachiko\/atlas_\d+\.webp$/);
    assert.equal(preview.fitted, true);
    if (out) await page.screenshot({ path: path.join(out, 'select.png') });
    await cell('Sachiko').click();
    await cell('Mitsue').click();
    await cell('Mitsue').click();
    await page.locator('.st').filter({ hasText: 'Plains of Thunder' }).click();
    await page.waitForFunction(() => window.RokuganShowdown.app.match?.phase === 'fight', null, { timeout: 90000 }).catch(async error => {
      console.error(await page.evaluate(() => ({
        screen: document.querySelector('.screen')?.className, hud: document.body.innerText.slice(0,200),
        progress: document.querySelector('.loading i')?.style.width, match: window.RokuganShowdown.app.match?.phase,
      })));
      throw error;
    });

    const result = await page.evaluate(() => {
      const app = window.RokuganShowdown.app, fighters = app.match.sprites;
      const render = app.renderer, canvas = render.domElement;
      const copy = document.createElement('canvas'); copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext('2d', { willReadFrequently: true });
      const frame = () => {
        render.render(app.scene, app.camera);
        ctx.drawImage(canvas, 0, 0);
        return ctx.getImageData(0, 0, copy.width, copy.height).data;
      };
      const lit = frame();
      const rects = fighters.map(({ mesh }) => {
        const positions = mesh.geometry.attributes.position;
        const xy = Array.from({ length: positions.count }, (_, i) => {
          const v = mesh.position.clone().fromBufferAttribute(positions, i).applyMatrix4(mesh.matrixWorld).project(app.camera);
          return [(1 + v.x) * canvas.width / 2, (1 - v.y) * canvas.height / 2];
        });
        return [Math.floor(Math.min(...xy.map(p => p[0]))) - 1, Math.ceil(Math.max(...xy.map(p => p[0]))) + 1,
          Math.floor(Math.min(...xy.map(p => p[1]))) - 1, Math.ceil(Math.max(...xy.map(p => p[1]))) + 1];
      });
      const colors = fighters.map(f => f.mat.color.clone());
      fighters.forEach(f => f.mat.color.setRGB(1, 1, 1));
      const unlit = frame();
      fighters.forEach((f, i) => f.mat.color.copy(colors[i]));
      let stageChanges = 0;
      const brighterPixels = [0, 0];
      for (let i = 0; i < lit.length; i += 4) {
        const delta = lit[i] + lit[i+1] + lit[i+2] - unlit[i] - unlit[i+1] - unlit[i+2];
        if (!delta) continue;
        const x = i / 4 % canvas.width, y = Math.floor(i / 4 / canvas.width);
        const side = rects.findIndex(([l,r,t,b]) => x >= l && x <= r && y >= t && y <= b);
        if (side === -1) stageChanges++;
        else if (delta > 0) brighterPixels[side]++;
      }
      return {
        sachiko: { file: fighters[0].sheet.tex.idle.t.name,
          fitted: fighters[0].sheet.tex.idle.t.image instanceof HTMLCanvasElement },
        mitsueSource: fighters[1].sheet.tex.idle.t.name,
        mitsueCoveredFit: fighters[1].sheet.tex.idle.b.image instanceof HTMLCanvasElement,
        brighterPixels, stageChanges,
      };
    });
    assert.deepEqual(result.sachiko, preview);
    assert.match(result.mitsueSource, /\/sprites3d\/mitsue\/atlas_\d+\.webp$/);
    assert.equal(result.mitsueCoveredFit, true);
    assert.equal(result.stageChanges, 0);
    assert(result.brighterPixels.every(n => n > 250), JSON.stringify(result));
    if (out) await page.screenshot({ path: path.join(out, 'fight.png') });
    const { garment, card } = await page.evaluate(wantCard => {
      const { match: m, renderer, scene, camera } = window.RokuganShowdown.app;
      const [att, def] = m.f, victim = m.sprites[1];
      const layers = victim.frameEntry, canvas = renderer.domElement;
      const view = camera.clone(), center = victim.mesh.getWorldPosition(victim.mesh.position.clone());
      view.position.copy(center).addScaledVector(view.getWorldDirection(center.clone()), -camera.position.z);
      view.zoom = 2.4; view.updateProjectionMatrix(); view.updateMatrixWorld();
      victim.mesh.updateWorldMatrix(true, false);
      const corners = [[-.5,-.5],[-.5,.5],[.5,-.5],[.5,.5]].map(([x,y]) =>
        victim.mesh.position.clone().set(x,y,0).applyMatrix4(victim.mesh.matrixWorld).project(view));
      const left = Math.max(0, Math.floor((1+Math.min(...corners.map(v => v.x)))*canvas.width/2)-5);
      const right = Math.min(canvas.width, Math.ceil((1+Math.max(...corners.map(v => v.x)))*canvas.width/2)+5);
      const top = Math.max(0, Math.floor((1-Math.max(...corners.map(v => v.y)))*canvas.height/2)-5);
      const bottom = Math.min(canvas.height, Math.ceil((1-Math.min(...corners.map(v => v.y)))*canvas.height/2)+5);
      const w = right-left, h = bottom-top, strip = document.createElement('canvas');
      strip.width = w*4; strip.height = h+26;
      const ctx = strip.getContext('2d', { willReadFrequently:true });
      const render = () => {
        renderer.render(scene, view);
      };
      const stages = ['Intact', 'Torn', 'Shredded', 'Covered'].map((name, i) => {
        victim.u.uGarmentStage.value = i; render();
        ctx.drawImage(canvas, left,top,w,h, i*w,0,w,h);
        ctx.fillStyle = '#18131a'; ctx.fillRect(i*w,h,w,26);
        ctx.font = '15px sans-serif'; ctx.fillStyle = '#fff'; ctx.fillText(name,i*w+8,h+18);
        return ctx.getImageData(i*w,0,w,h).data;
      });
      const card = wantCard ? strip.toDataURL('image/png') : null;
      victim.u.uGarmentStage.value = 0;
      victim.mat.map = layers.b;
      render();
      ctx.drawImage(canvas,left,top,w,h, 0,0,w,h);
      const authoredBase = ctx.getImageData(0,0,w,h).data;
      victim.mat.map = layers.t; victim.u.uGarmentStage.value = victim.garmentStage;
      const changes = stages.map(px => px.reduce((n, c, i) => n + (c !== stages[0][i]), 0));
      const stage = () => victim.u.uGarmentStage.value;
      att.startNormal('light'); m.hit(att, def, att.move);
      const light = stage();
      att.startNormal('heavy'); const first = att.move;
      def.intent = { x: -1 }; def.toNeutral(); att.mf++; m.hit(att, def, first);
      const guard = stage();
      def.intent.x = 0; def.toNeutral(); att.mf++; m.hit(att, def, first);
      const heavy = stage();
      att.mf++; m.hit(att, def, first);
      const repeat = stage();
      att.startNormal('heavy'); att.mf += 3; m.hit(att, def, att.move);
      const second = stage();
      m.startRound(); const carry = stage();
      m.round = 2; m.finishRoundClothes();
      def.afterimage = 20;
      for (let i=0; i<12; i++) victim.update(m.time);
      render();
      const coveredTrails = victim.ghosts.every(({ m: ghost, u, hist }) => ghost.visible &&
        u.uGarmentStage.value === 3 && u.uBase.value === hist.at(-1).fr.b);
      return { card, garment: { light, guard, heavy, repeat, second, carry, end: stage(),
        coveredTrails,
        matchesBase: stages[3].every((c,i) => c === authoredBase[i]),
        progressive: changes.every((n,i) => i === 0 || n > changes[i-1]) } };
    }, !!out);
    assert.deepEqual(garment, { light: 0, guard: 0, heavy: 1, repeat: 1, second: 2, carry: 2, end: 3,
      matchesBase: true, progressive: true, coveredTrails: true });
    if (out) await fs.writeFile(path.join(out, 'garment.png'), Buffer.from(card.split(',')[1], 'base64'));
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ ...result, garment }));
  } finally { await browser.close(); }
}
run().catch(e => { console.error(e); process.exitCode = 1; });
