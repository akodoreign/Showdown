// Follow the tour's own input, including its first bout, without forcing a match through the API.
const assert = require('node:assert/strict');
const { chromium } = require('playwright-core');

async function run() {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=d3d11', '--ignore-gpu-blocklist', '--mute-audio'] });
  try {
    const page = await browser.newPage({ viewport: { width: 900, height: 680 } });
    page.setDefaultTimeout(90000);
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('response', r => {
      if (!r.ok() && /\/sprites3d\/(?:sachiko|mitsue)\//.test(r.url())) errors.push(`${r.status()} ${r.url()}`);
    });
    await page.goto((process.argv[2] || 'http://127.0.0.1:8765') + '/demo.html?quick');
    await page.locator('#start-tour').waitFor();
    assert(new URL(page.url()).searchParams.has('quick'));
    await page.evaluate(() => {
      const rs = window.RokuganShowdown;
      window.tourEvents = [];
      for (const type of ['matchStart', 'matchEnd', 'matchLoadError'])
        rs.on(type, detail => window.tourEvents.push({ type, detail }));
    });
    await page.locator('#start-tour').click();
    await page.waitForFunction(() => {
      const show = window.RokuganShowdown.app.showcase;
      return show.mode === 'select' && show.slots.map(s => s?.f.def.id).join(',') === 'sachiko,mitsue';
    });
    const preview = await page.evaluate(() => window.RokuganShowdown.app.showcase.slots.map(s => s.lf.sheet.tex.idle.t.image.src));
    await page.waitForFunction(() => window.RokuganShowdown.app.match?.phase === 'fight' ||
      window.tourEvents.some(e => e.type === 'matchLoadError'));
    const fight = await page.evaluate(() => window.RokuganShowdown.app.match?.sprites.map(s => s.sheet.tex.idle.t.image.src));
    assert.deepEqual(fight, preview);
    assert.match(fight[0], /\/sprites3d\/sachiko\//); assert.match(fight[1], /\/sprites3d\/mitsue\//);
    await page.waitForFunction(() => window.tourEvents.some(e => e.type === 'matchEnd'), null, { timeout: 180000 });
    await page.waitForFunction(() => window.RokuganShowdown.app.match?.opts.training);
    const events = await page.evaluate(() => window.tourEvents);
    assert.deepEqual(events.map(e => e.type), ['matchStart', 'matchEnd', 'matchStart']);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ preview, fight, events }));
  } finally { await browser.close(); }
}
run().catch(e => { console.error(e); process.exitCode = 1; });
