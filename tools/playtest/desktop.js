// node desktop.js "C:\path\to\Rokugan Showdown.exe" <full Git SHA>
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { setTimeout: sleep } = require('node:timers/promises');
const { chromium } = require('playwright-core');
const origin = 'https://showdown.game';


async function checkWindow(exe, args, check) {
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'showdown-smoke-'));
  const app = spawn(exe, args, { env: {
    ...process.env, WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0 --mute-audio',
  } });
  const exit = new Promise((resolve, reject) => {
    app.once('exit', resolve);
    app.once('error', reject);
  });
  let browser;
  try {
    let port;
    for (let i = 0; i < 150 && !port; ++i) {
      if (app.exitCode !== null) throw new Error(`Launcher exited with code ${app.exitCode}`);
      try { port = (await fs.readFile(path.join(profile, 'EBWebView', 'DevToolsActivePort'), 'utf8')).split('\n')[0]; }
      catch (e) { if (e.code !== 'ENOENT') throw e; }
      if (!port) await sleep(200);
    }
    assert(port, 'WebView2 debugger did not start in the isolated smoke-test profile');
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] || await context.waitForEvent('page', { timeout: 15000 });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('request', r => {
      if (/^https?:/.test(r.url()) && new URL(r.url()).origin !== origin) errors.push(r.url());
    });
    await page.waitForURL(u => u.origin === origin);
    await check(page);
    assert.deepEqual(errors, []);
  } finally {
    try { if (browser) await browser.close(); }
    finally {
      if (app.exitCode === null) app.kill();
      await exit;
      await fs.rm(profile, { recursive: true, force: true, maxRetries: 12, retryDelay: 200 });
    }
  }
}

async function main() {
  const [exe, commit] = process.argv.slice(2);
  assert(exe && /^[a-f0-9]{40}$/.test(commit), 'Supply an extracted EXE and its full Git SHA');
  await checkWindow(exe, [], async page => {
    await page.waitForFunction(() => window.RokuganShowdown?.roster.length === 15);
    assert.equal(page.url(), origin + '/index.html');
    const build = await page.evaluate(async () => (await fetch('build.json')).json());
    assert.deepEqual(build, { commit, version: '0.91.2' });
    await page.waitForFunction(() => {
      const slots = window.RokuganShowdown?.app.showcase.slots;
      return slots?.every(s => s?.f.def.costume?.startsWith('01-') &&
        s.lf.model?.getObjectByName('Wardrobe'));
    }, null, { timeout: 60000 });
    const count = await page.evaluate(async () => {
      const catalog = await (await fetch('art/True3d/wardrobe/catalog.json')).json();
      return Object.values(catalog.fighters).flat().length;
    });
    assert.equal(count, 60);
  });
  await checkWindow(exe, ['--demo'], async page => {
    await page.waitForFunction(() => !!window.RokuganShowdown && !!document.querySelector('#tourbar'));
    assert(new URL(page.url()).searchParams.has('tour'), 'Demo did not enter the attract tour');
    await page.locator('#start-tour').click();
    for (const segment of ['Title', 'Character select', 'Stage select']) {
      await page.waitForFunction(label => document.querySelector('#tourbar #t')?.textContent.endsWith(label), segment);
      await page.locator('#next').click();
    }
    await page.waitForFunction(() => window.RokuganShowdown?.app.match?.phase === 'fight', null, {timeout:60000});
    const looks = await page.evaluate(() => {
      const m = window.RokuganShowdown.app.match;
      return m.sprites.map((s, i) => [m.f[i].def.costume, Boolean(s.model?.getObjectByName('Wardrobe'))]);
    });
    assert.equal(looks.length, 2);
    for (const [look, mounted] of looks) { assert.match(look, /^0[1-4]-/); assert(mounted); }
    console.log('Demo mounted:', looks.map(([look])=>look).join(', '));
  });
  console.log(`Rust/WebView2 title Outfit 1 and dressed demo match passed for ${commit}.`);
}
module.exports = { checkWindow };
if (require.main === module) main().catch(e => { console.error(e); process.exitCode = 1; });
