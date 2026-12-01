// usage: node shot.js <url> <outprefix> [script-steps-json]
const { chromium } = require('playwright-core');
(async () => {
  const [url, out, stepsJson] = process.argv.slice(2);
  const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--use-angle=d3d11', '--enable-gpu', '--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required'] });
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  const logs = [];
  page.on('console', m => logs.push(`[${m.type()}] ${m.text()}`));
  page.on('pageerror', e => logs.push(`[pageerror] ${e.message}\n${e.stack}`));
  await page.goto(url);
  const steps = stepsJson ? JSON.parse(stepsJson) : [{ wait: 3000 }, { shot: 'a' }];
  for (const s of steps) {
    if (s.wait) await page.waitForTimeout(s.wait);
    if (s.key) await page.keyboard.press(s.key, { delay: s.hold ?? 60 });
    if (s.down) await page.keyboard.down(s.down);
    if (s.up) await page.keyboard.up(s.up);
    if (s.eval) logs.push('[eval] ' + JSON.stringify(await page.evaluate(s.eval)));
    if (s.shot) await page.screenshot({ path: `${out}_${s.shot}.png` });
  }
  console.log(logs.join('\n'));
  await browser.close();
})();
