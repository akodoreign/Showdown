// CPU vs CPU soak: every fighter fights the next one; frames are stepped synchronously; errors and move usage reported.
const { chromium } = require('playwright-core');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--use-angle=d3d11', '--ignore-gpu-blocklist'] });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  const logs = [];
  page.on('pageerror', e => logs.push('[pageerror] ' + e.message + '\n' + e.stack));
  page.on('console', m => { if (m.type() === 'error' && !m.text().includes('404')) logs.push('[console] ' + m.text()); });
  await page.goto('http://127.0.0.1:8765/index.html');
  await page.waitForTimeout(3000);
  const res = await page.evaluate(async () => {
    const RS = window.RokuganShowdown, app = RS.app, ids = RS.roster.map(r => r.id);
    const out = [];
    for (let i = 0; i < ids.length; i++) {
      const p1 = ids[i], p2 = ids[(i + 1) % ids.length];
      const ev = { hit: 0, super: 0, ko: 0, block: 0, clash: 0, moves: {} };
      const off = RS.on('*', (t, d) => { if (ev[t] !== undefined) ev[t]++; if (t === 'hit' && d.move) ev.moves[d.move] = (ev.moves[d.move] || 0) + 1; });
      await app.startMatch({ p1, p2, arena: 'kakita_garden', cpu: { 1: true, 2: true }, difficulty: 4, rounds: 2, timer: 60 });
      let err = null, used = new Set();
      try {
        for (let k = 0; k < 9000 && app.match && !app.match.over; k++) {
          app.input.poll(); app.match.step();
          for (const f of app.match.f) if (f.move?.special) used.add(f.def.id + ':' + f.move.name);
        }
      } catch (e) { err = e.message + ' ' + e.stack.split('\n').slice(0, 3).join(' | '); }
      const m = app.match;
      out.push({ p1, p2, err, over: m?.over, winner: m?.winner?.def.id, round: m?.round, hp: m?.f.map(f => Math.round(f.hp)), ev, used: [...used] });
      off();
      app.endMatch();
    }
    return out;
  });
  for (const r of res) console.log(JSON.stringify(r));
  console.log(logs.join('\n'));
  await browser.close();
})();
