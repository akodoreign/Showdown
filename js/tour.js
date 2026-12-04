// The SS3-style attract tour (index.html?tour): runs inside the game page itself (no iframe), so it works in
// every browser that runs the game.

// SS3-style attract tour, one tab: title face-off -> character select (scripted cursors and confirmation) ->
// stage select -> VS -> a full CPU match -> Arcade final-opponent card -> Arcade ending card -> Training Dojo.
// Each loop rotates the fighters and the stage, so every fighter and every stage comes round. The game is driven
// through window.RokuganShowdown (app API) and synthetic key events its input layer reads.
import { demoOutfit } from './showcase-outfits.js';

const bar = document.createElement('div');
bar.id = 'tourbar';
bar.style.cssText = 'position:fixed;left:0;right:0;bottom:0;display:flex;gap:10px;align-items:center;padding:6px 12px;background:rgba(0,0,0,.6);z-index:50;font:14px Segoe UI,sans-serif;color:#f4ecdc;pointer-events:auto';
bar.innerHTML = '<b id="t" style="color:#e8b84a">Attract tour</b><small id="d" role="status" style="color:#b9ab92"></small><span style="flex:1"></span>'
  + '<button id="start-tour" style="background:#e8b84a;color:#20180e;border:1px solid #6a4a2a;padding:6px 12px;cursor:pointer">Start demo with sound</button>'
  + '<button id="prev" disabled style="background:#2a1d14;color:#f4ecdc;border:1px solid #6a4a2a;padding:4px 10px;cursor:pointer">◀ Prev</button>'
  + '<button id="next" disabled style="background:#2a1d14;color:#f4ecdc;border:1px solid #6a4a2a;padding:4px 10px;cursor:pointer">Next ▶</button>';
document.body.appendChild(bar);
const T = document.getElementById('t'), D = document.getElementById('d');
const PAIRS = [['sachiko','mitsue'], ['rensei','yasurugi'], ['gendo','haruki'], ['mitsue','tamotsu'], ['shizue','shogen'],
  ['sayo','chihaya'], ['yosai','akuro'], ['katsuo','rensei'], ['natsuko','sachiko'], ['tamotsu','katsuo']];
const SEGS = ['Title', 'Character select', 'Stage select', 'VS + CPU match', 'Arcade: final opponent', 'Arcade: ending', 'Training Dojo'];
let loop = 0, seg = 0, token = 0;
const QUICK = new URLSearchParams(location.search).has('quick');   // ?quick: one short round per match (for checking the tour)
const W = () => window, RS = () => window.RokuganShowdown, app = () => RS().app;

class Skip extends Error {}
const sleep = (ms, tk) => new Promise((res, rej) => setTimeout(() => tk === token ? res() : rej(new Skip()), ms));
async function key(code, tk, hold = 90) {
  const w = W();
  w.dispatchEvent(new w.KeyboardEvent('keydown', { code, key: code, bubbles: true }));
  await sleep(hold, tk);
  w.dispatchEvent(new w.KeyboardEvent('keyup', { code, key: code, bubbles: true }));
  await sleep(60, tk);
}
async function keys(list, tk, gap = 0) { for (const k of list) { await key(k, tk); if (gap) await sleep(gap, tk); } }
const roster = () => import('./roster.js');
async function until(fn, tk, ms = 60000) { const t0 = performance.now(); while (!fn()) { if (performance.now() - t0 > ms) return false; await sleep(100, tk); } return true; }

function caption(extra = '') {
  T.textContent = `${seg + 1} / ${SEGS.length}  ${SEGS[seg]}`;
  D.textContent = `loop ${loop + 1}` + (extra ? ' · ' + extra : '');
}
async function skipMissingBout(pair, tk) {
  caption(pair + ' · could not load; continuing to the next bout');
  await sleep(3500, tk);
  seg = SEGS.length - 1;
}
async function randomLooks(p1, p2) {
  const pick = async id => demoOutfit(await RS().outfits(id).then(rows => rows.map(({id:costume}) => ({costume}))).catch(() => []));
  const [p1Outfit, p2Outfit] = await Promise.all([pick(p1), pick(p2)]);
  return { p1Outfit, p2Outfit };
}
// move a select cursor from index `from` to `to` (15 cells, wrapping), one press at a time so it reads
async function walk(from, to, right, left, tk) {
  const n = 15, fwd = (to - from + n) % n, back = (from - to + n) % n;
  for (let i = 0; i < Math.min(fwd, back); i++) { await key(fwd <= back ? right : left, tk); await sleep(420, tk); }
}

async function run(tk) {
  await until(() => RS()?.app, tk);
  const ids = RS().roster.map(r => r.id), arenas = RS().arenas.map(a => a.id);
  const [p1, p2] = PAIRS[loop % PAIRS.length], arena = arenas[loop % arenas.length];
  const pair = `${p1} vs ${p2} · ${arena.replace(/_/g, ' ')}`;
  const { BY_ID } = await roster();
  switch (SEGS[seg]) {
    case 'Title': {
      caption('the fighter face-off');
      app().endMatch(); await app().toTitle(); await sleep(9000, tk); break;
    }
    case 'Character select': {
      caption(pair);
      app().endMatch(); if (!app().screen) await app().toTitle();
      app().versusStart(2); await sleep(1800, tk);
      await walk(0, ids.indexOf(p1), 'KeyD', 'KeyA', tk);
      await walk(4, ids.indexOf(p2), 'ArrowRight', 'ArrowLeft', tk);
      await key('KeyJ', tk); await sleep(1400, tk);                 // show the same default colours as the CPU bout
      await key('Comma', tk); await sleep(2200, tk);                // P2 confirms with A
      break;
    }
    case 'Stage select': {
      caption(pair);
      if (!W().document.querySelector('.screen.stage')) { app().endMatch(); app().stageSelect(() => {}); }
      await sleep(2200, tk);
      const n = arenas.indexOf(arena) + 1;
      for (let i = 0; i < n; i++) { await key('KeyD', tk); await sleep(380, tk); }
      await sleep(2600, tk);
      break;
    }
    case 'VS + CPU match': {
      caption(pair + ' · Master CPUs');
      let ended = false; const off = RS().on('matchEnd', () => { ended = true; });
      try {
        const outfits = await randomLooks(p1, p2);
        if (tk !== token) throw new Skip();
        const started = await app().startMatch({ p1, p2, ...outfits, arena, cpu: { 1: true, 2: true }, difficulty: 4, rounds: QUICK ? 1 : 2, timer: QUICK ? 15 : 60, mode: 'versus' });
        if (tk !== token) throw new Skip();
        if (!started) return skipMissingBout(pair, tk);
        await until(() => ended, tk, 200000);
        await sleep(5000, tk);                                       // victory quote, results
      } finally { off(); }
      break;
    }
    case 'Arcade: final opponent': {
      caption('Togashi Akuro waits at the end of the Road of Blades');
      app().bossIntro(BY_ID.akuro, () => {}); await sleep(7000, tk); break;
    }
    case 'Arcade: ending': {
      caption(BY_ID[p1].name + ' walks the road');
      app().ending(BY_ID[p1]); await sleep(9000, tk); break;
    }
    case 'Training Dojo': {
      caption(p1 + ' · input history and frame data');
      const outfits = await randomLooks(p1, p2);
      if (tk !== token) throw new Skip();
      const started = await app().startMatch({ p1, p2, ...outfits, arena, cpu: {}, training: true, difficulty: 2, mode: 'training' });
      if (tk !== token) throw new Skip();
      if (!started) return skipMissingBout(pair, tk);
      await until(() => app().match?.phase === 'fight', tk, 30000);
      const m = app().match; m.f[1].x = m.f[0].x + 1.3;
      const qcf = ['KeyS', 'KeyD'];
      const motion = async (dirs, btn) => {                          // a quarter circle: down, down+forward, forward + button
        const w = W(), down = c => w.dispatchEvent(new w.KeyboardEvent('keydown', { code: c })), up = c => w.dispatchEvent(new w.KeyboardEvent('keyup', { code: c }));
        down('KeyS'); await sleep(50, tk); down('KeyD'); await sleep(50, tk); up('KeyS'); await sleep(30, tk); await key(btn, tk); up('KeyD');
      };
      for (let r = 0; r < 2; r++) {
        await key('KeyJ', tk); await sleep(900, tk);
        await key('KeyK', tk); await sleep(1100, tk);
        await key('KeyK', tk, 60); await motion(qcf, 'KeyJ'); await sleep(1800, tk);   // poke cancelled into a special
        m.f[1].x = m.f[0].x + 1.3 * m.f[0].facing;
        await key('KeyL', tk); await sleep(1500, tk);
        m.f[1].x = m.f[0].x + 1.3 * m.f[0].facing;
      }
      break;
    }
  }
}
async function tour() {
  for (;;) {
    const tk = ++token;
    try { await run(tk); } catch (e) { if (!(e instanceof Skip)) console.error(e); else return; }
    if (tk !== token) return;
    seg++; if (seg >= SEGS.length) { seg = 0; loop++; }
  }
}
function jump(d) { token++; seg += d; if (seg < 0) { seg = SEGS.length - 1; loop = Math.max(0, loop - 1); } if (seg >= SEGS.length) { seg = 0; loop++; } setTimeout(tour, 50); }
const next = document.getElementById('next'), prev = document.getElementById('prev');
const start = document.getElementById('start-tour');
next.onclick = () => jump(1);
prev.onclick = () => jump(-1);
start.onclick = async event => {
  event.stopPropagation();
  start.disabled = true;
  D.textContent = 'Loading sound…';
  try {
    const audio = app().audio;
    app().playTitleTheme();
    await audio.enable();
    await audio.effectsReady;
    start.remove();
    next.disabled = prev.disabled = false;
    tour();
  } catch (error) {
    console.warn('Demo audio could not start', error);
    D.textContent = 'Sound could not start. Try again.';
    start.disabled = false;
  }
};
