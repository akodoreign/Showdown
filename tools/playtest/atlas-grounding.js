// node atlas-grounding.js [game-url]
const assert = require('node:assert/strict');
const { chromium } = require('playwright-core');

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=d3d11', '--ignore-gpu-blocklist', '--mute-audio'] });
  try {
    const page = await browser.newPage({ viewport: { width: 900, height: 680 } });
    const errors = [];
    page.on('pageerror', e => { errors.push(e.message); console.error(e.message); });
    await page.goto((process.argv[2] || 'http://127.0.0.1:8765') + '/index.html?p1=sachiko&p2=yosai&arena=plains_of_thunder&cpu=');
    await page.waitForFunction(() => window.RokuganShowdown?.app.match?.phase === 'fight', null, { timeout: 90000 });
    const results = await page.evaluate(() => {
      const app = window.RokuganShowdown.app, m = app.match;
      app.loop = () => {}; // advance only by explicit Match.step calls
      function lowestPixel(s) {
        const { t, crop: [, , w, h] } = s.frameEntry, im = t.image;
        const c = document.createElement('canvas'); c.width = w; c.height = h;
        const ctx = c.getContext('2d');
        ctx.drawImage(im, Math.round(t.offset.x * im.width), Math.round((1 - t.offset.y - t.repeat.y) * im.height), w, h, 0, 0, w, h);
        const alpha = ctx.getImageData(0, 0, w, h).data;
        s.mesh.updateWorldMatrix(true, false);
        const world = s.mesh.matrixWorld.elements;
        let min = Infinity;
        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
          if (alpha[(y*w+x)*4+3] >= 128)
            min = Math.min(min, world[13] + world[1]*((x+.5)/w-.5) + world[5]*(.5-(y+.5)/h));
        }
        return min;
      }
      return m.sprites.map((s, side) => {
        m.f.forEach((f,i) => { f.reset(i ? .42 : -.42); f.toNeutral(); f.hitDoneFrame = null; });
        const f = s.f, attacker = m.f[1-side];
        const step = (def = {}, att = {}) => {
          const inputs = [{ x: 0, ...def }, { x: 0, ...att }];
          m.readHumans = () => side ? [inputs[1], inputs[0]] : inputs;
          m.step();
        };
        step({}, { btn: 'A' });
        while (attacker.mf < attacker.move.startup) step();
        step({ up: true }); // airborne light hit knocks down without tearing the outfit
        if (f.state !== 'knockdown') throw Error('missed airborne contact');
        const hit = s.frameEntry, roll = s.pivot.rotation.z;
        for (let n=m.hitstop; n>0; n--) {
          step();
          if (s.frameEntry !== hit || s.pivot.rotation.z !== roll) throw Error('fall advanced during hitstop');
        }
        let down, wake, kneel, up = false;
        for (let i=0; i<130; i++) {
          step();
          if (f.state === 'down' && f.sf === 12) down = { y: lowestPixel(s), roll: s.pivot.rotation.z * f.facing };
          if (f.state === 'getup') {
            if (!s.mesh.visible) throw Error('missing wake-up frame');
            if (f.sf === 9) wake = { y: lowestPixel(s), roll: s.pivot.rotation.z * f.facing };
            if (f.sf === 15) kneel = s.frameEntry === s.sheet.tex.crouch;
          }
          if (f.state === 'idle') { up = true; break; }
        }
        return { fighter: f.def.id, initialHit: hit === s.sheet.tex.hit, down, wake, kneel, up };
      });
    });
    for (const r of results) {
      assert(r.initialHit && r.down?.roll > 1.5 && r.wake?.roll > 0 && r.wake.roll < r.down.roll && r.kneel && r.up, JSON.stringify(r));
      assert(Math.abs(r.down.y) < .035 && Math.abs(r.wake.y) < .035, `floor contact: ${JSON.stringify(r)}`);
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify(results));
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
