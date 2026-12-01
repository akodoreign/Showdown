// node desktop.js "C:\path\to\Rokugan Showdown.exe" <expected Git SHA>
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { _electron } = require('playwright-core');

async function main() {
  const [executablePath, commit] = process.argv.slice(2);
  assert(executablePath && /^[a-f0-9]{40}$/.test(commit), 'Supply the extracted EXE and its full Git SHA');
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'showdown-smoke-'));
  let app;
  try {
    app = await _electron.launch({ executablePath, args: ['--user-data-dir=' + profile, '--mute-audio'] });
    const page = await app.firstWindow();
    console.log('Opened native game window.');
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('request', request => {
      if (/^https?:/.test(request.url())) errors.push('Unexpected network request: ' + request.url());
    });
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() => window.RokuganShowdown?.roster.length === 15);
    assert.equal(page.url(), 'showdown://game/index.html');
    console.log('Title loaded; starting offline match.');
    await page.goto('showdown://game/index.html?p1=mitsue&p2=natsuko&p2Outfit=miko&arena=kakita_garden&cpu=', {
      waitUntil: 'domcontentloaded',
    });
    await page.waitForFunction(() => window.RokuganShowdown?.app.match?.sprites.length === 2, null, { timeout: 90000 });
    const result = await page.evaluate(async () => {
      const build = await (await fetch('build.json')).json();
      return { build, fighters: window.RokuganShowdown.app.match.sprites.map(v => ({
        id: v.f.def.id, outfit: v.f.def.costume,
        live: v.constructor.name === 'LiveFighter' && !!v.skin?.bodyFit && !!v.pattern?.length,
      })) };
    });
    assert.equal(result.build.commit, commit);
    assert.deepEqual(result.fighters, [
      { id: 'mitsue', outfit: 'default', live: true },
      { id: 'natsuko', outfit: 'miko', live: true },
    ]);
    assert.deepEqual(errors, []);
    console.log(`Offline desktop match passed for ${commit}.`);
  } finally {
    try { if (app) await app.close(); }
    finally { await fs.rm(profile, { recursive: true, force: true, maxRetries: 3 }); }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
