// Replay the .010 recording in the released WebView, not in a second implementation of its resolver.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { checkWindow } = require('../../tools/playtest/desktop');

async function main() {
  const [exe] = process.argv.slice(2);
  const rows = (await fs.readFile(path.join(__dirname, 'protocol.tsv'), 'utf8'))
    .trimEnd().split(/\r?\n/).map(line => line.split('\t'));
  const fixture = await fs.mkdtemp(path.join(os.tmpdir(), 'rs-route-'));
  try {
    const launcher = path.join(fixture, 'Rokugan Showdown.exe');
    await fs.copyFile(exe, launcher);
    await fs.copyFile(path.join(path.dirname(exe), 'WebView2Loader.dll'), path.join(fixture, 'WebView2Loader.dll'));
    for (const [, , expected] of rows) {
      if (/^\d+$/.test(expected)) continue;
      const filename = path.join(fixture, 'game', expected);
      await fs.mkdir(path.dirname(filename), { recursive: true });
      await fs.writeFile(filename, expected);
    }
    await checkWindow(launcher, [], async page => {
      for (const [method, uri, expected] of rows) {
        const url = new URL(uri);
        const resource = `https://showdown.${url.host}${url.pathname}${url.search}`;
        if (url.host !== 'game') {
          // CSP denies this before it can even reach the wrong-host protocol handler.
          assert.equal(await page.evaluate(async u => {
            try { await fetch(u); return false; } catch (e) { return e instanceof TypeError; }
          }, resource), true, uri);
          continue;
        }
        const result = await page.evaluate(async ([url, method]) => {
          const r = await fetch(url, { method });
          return [r.status, await r.text(), r.headers.get('content-length')];
        }, [resource, method]);
        if (/^\d+$/.test(expected)) assert.equal(result[0], Number(expected), uri);
        else {
          assert.equal(result[0], 200, uri);
          assert.equal(result[1], method === 'HEAD' ? '' : expected, uri);
          assert.equal(Number(result[2]), Buffer.byteLength(expected), uri);
        }
      }
    });
    console.log(`Replayed all ${rows.length} recorded routes in the Rust/WebView2 launcher.`);
  } finally { await fs.rm(fixture, { recursive: true, force: true, maxRetries: 5 }); }
}
main().catch(e => { console.error(e); process.exitCode = 1; });
