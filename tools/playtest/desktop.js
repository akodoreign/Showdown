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
    assert.deepEqual(build, { commit, version: '0.91.0' });
    const resources = new Set();
    page.on('response', r => { if (r.ok()) resources.add(new URL(r.url()).pathname); });
    await page.goto(`${origin}/index.html?p1=sachiko&p2=mitsue&arena=kakita_garden&cpu=2`);
    await page.waitForFunction(() => window.RokuganShowdown?.app.match?.sprites.length === 2 &&
      window.RokuganShowdown.app.match.sprites.every(
      s => s.constructor.name === 'FighterSprite' && Object.keys(s.sheet?.tex || {}).length > 0),
      null, { timeout: 90000 });
    for (const id of ['sachiko', 'mitsue']) assert(resources.has(`/assets/sprites3d/${id}/atlas_0.webp`));
    assert(![...resources].some(p => p.startsWith('/art/True3d/') && p.endsWith('.glb')),
      'Default match unexpectedly used live fighter geometry');
    await page.goto(`${origin}/index.html?fighters=live&sprites=2d&p1=sachiko&p2=mitsue&arena=kakita_garden&cpu=2`);
    await page.waitForFunction(() => window.RokuganShowdown?.app.match?.sprites.length === 2 &&
      window.RokuganShowdown.app.match.sprites.every(
      s => s.constructor.name === 'FighterSprite' && s.sheet?.meta?.render === 'true3d'),
      null, { timeout: 90000 });
    assert(![...resources].some(p => p.startsWith('/assets/sprites/') ||
      p.startsWith('/art/True3d/') && p.endsWith('.glb')), 'Legacy parameters loaded old fighter art');
  });
  await checkWindow(exe, ['--demo'], async page => {
    await page.waitForFunction(() => !!window.RokuganShowdown && !!document.querySelector('#tourbar'));
    assert(new URL(page.url()).searchParams.has('tour'), 'Demo did not enter the attract tour');
  });
  console.log(`Rust/WebView2 default, legacy URL and demo launches passed for ${commit}.`);
}
module.exports = { checkWindow };
if (require.main === module) main().catch(e => { console.error(e); process.exitCode = 1; });
