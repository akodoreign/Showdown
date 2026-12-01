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
        const reset = spacing => m.f.forEach((f,i) => { f.reset(i ? spacing : -spacing); f.toNeutral(); f.hitDoneFrame = null; });
        const f = s.f, attacker = m.f[1-side];
        const step = (def = {}, att = {}) => {
          const inputs = [{ x: 0, ...def }, { x: 0, ...att }];
          m.readHumans = () => side ? [inputs[1], inputs[0]] : inputs;
          m.step();
        };
        // No strike, strike in recovery at touchdown, and strike still active at touchdown.
        for (const attackTick of [0, 26, 33]) {
          reset(4);
          step({ up: true, x: 1 });
          let apex = false, struck = false;
          for (let tick = 1; tick < 60 && !f.grounded; tick++) {
            if (Math.abs(f.vy) < .005) apex = s.frameEntry === s.sheet.tex.jump;
            step(tick === attackTick ? { btn: 'A' } : {});
            if (f.isActive() && s.frameEntry === s.sheet.tex.j_attack) struck = true;
          }
          const landed = attackTick === 33 ? s.sheet.tex.j_attack : s.sheet.tex.crouch;
          if (!f.grounded || !apex || !!attackTick !== struck || s.frameEntry !== landed)
            throw Error(`${f.def.id}: missing jump, strike or landing pose`);
          m.hitstop = 3;
          for (let n = 0; n < 3; n++) {
            step();
            if (s.frameEntry !== landed) throw Error('landing advanced in hitstop');
          }
          step();
          step({ btn: 'A' });
          if (f.move?.name !== 'light') throw Error('landing animation delayed ground attack');
        }
        reset(.42);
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
