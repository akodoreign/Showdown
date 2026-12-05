// DOM screens and the in-fight HUD.
import { ROSTER, UNIVERSAL } from './roster.js';
import { ARENAS } from './arena.js';
import { DEFAULT_KEYS, DEFAULT_PAD, padFamily, padLabel } from './input.js';
import { hasFighterModel, outfitsFor, loadOutfitCatalog } from './live-fighter.js';
import { settings } from './settings.js';

const $ = (sel, root = document) => root.querySelector(sel);
const el = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html != null) e.innerHTML = html; return e; };
// Travelers have five expressions; bosses, Sachiko and Yosai ship with the neutral bust only.
const MOODS = new Set(['natsuko', 'rensei', 'gendo', 'shizue', 'haruki', 'mitsue', 'tamotsu', 'sayo']);
export const bust = (id, mood = 'neutral') => `assets/busts/${id}/${MOODS.has(id) ? mood : 'neutral'}.png`;
const ARROWS = { 1: '↙', 2: '↓', 3: '↘', 4: '←', 5: '', 6: '→', 7: '↖', 8: '↑', 9: '↗' };
export function inputText(inp, btn) {
  const dirs = inp.startsWith('j') ? '(air) ' + [...inp.slice(1)].map(d => ARROWS[d]).join('') : [...inp].map(d => ARROWS[d]).join('');
  return `${dirs} + ${btn === 'S' ? 'Slash' : 'Kick'}`;
}
const keyName = (c) => c.replace('Key', '').replace('Numpad', 'Num ').replace('Arrow', '').replace('Semicolon', ';').replace('Comma', ',').replace('Period', '.').replace('Slash', '/').replace('ShiftRight', 'R-Shift');
// the live renderer's alternate colours (live-fighter.js tints clothes toward these hues); the confirm button picks one
const PAL_HUE = [0, 198, 248, 61];
const PAL_KEYS = { 1: ['J', 'L', ';', 'Esc'], 2: [',', '/', 'Num0', 'Bksp'] };
const hex = (n) => '#' + n.toString(16).padStart(6, '0');

export class UI {
  constructor(root, app) { this.root = root; this.app = app; this.hud = new HUD(root); }
  clear() { for (const c of [...this.root.children]) if (c !== this.hud.el) c.remove(); this.hud.hide(); }
  screen(cls) { this.clear(); const s = el('div', 'screen ' + cls); this.root.appendChild(s); return s; }

  // ------------------------------------------------------------------ title
  title(items, onPick) {
    const s = this.screen('title');
    s.innerHTML = `
      <div class="logo"><div class="kanji">剣風録</div><h1>Rokugan Showdown</h1><div class="tag">Blades of the Nine Roads</div></div>
      <ul class="menu"></ul><div class="foot">Unofficial Legend of the Five Rings fan game · Keyboard or Xbox / PlayStation controller</div>`;
    return this.menu($('.menu', s), items, onPick);
  }
  menu(ul, items, onPick) {
    let i = 0;
    const pick = () => { this.app.audio.sfx('select'); onPick(items[i]); };
    const render = () => { ul.innerHTML = ''; items.forEach((it, k) => { const li = el('li', k === i ? 'on' : '', it.label); li.onclick = () => { i = k; pick(); }; li.onmouseenter = () => { ul.children[i].classList.remove('on'); i = k; li.classList.add('on'); }; ul.appendChild(li); }); };
    render();
    return {
      nav: (m) => {
        if (m.up) { i = (i + items.length - 1) % items.length; render(); }
        if (m.down) { i = (i + 1) % items.length; render(); }
        if (m.ok || m.start) pick();
      },
    };
  }

  // ------------------------------------------------------------------ character select
  select({ players, cpuSide, title }, done) {
    const s = this.screen('select');
    s.innerHTML = `<h2>${title}</h2><div class="sel-wrap"><div class="pv p1"></div><div class="grid"></div><div class="pv p2"></div></div>
      <div class="hint">Move: stick / arrows · Outfit: Q (P1), ] (P2) or R3 · Confirm and colour: A, C, D or Start · Back: B</div>`;
    const grid = $('.grid', s);
    const cells = ROSTER.map((r, i) => {
      const c = el('div', 'cell' + (r.boss ? ' boss' : ''), `<img src="${bust(r.id)}"><span>${r.name.includes(' the ') ? r.name.split(' ')[0] : r.name.split(' ').slice(-1)[0]}</span>`);
      c.style.setProperty('--clan', r.color);
      c.onclick = () => {
        const p=!st[1].done?1:players===2 && !st[2].done?2:0;
        if (!p) return;
        const changed=st[p].i!==i;
        st[p].i=i;
        if (changed) paint(); else confirm(p);
      };
      grid.appendChild(c); return c;
    });
    const st = { 1: { i: 0, done: false }, 2: { i: 4, done: players < 2 } };
    const chosen = {1:{},2:{}};
    const rotateOutfit=p=>{
      const def=ROSTER[st[p].i], options=['default',...outfitsFor(def.id).map(row=>row.costume)];
      if (options.length===1) return;
      const index=options.indexOf(chosen[p][def.id] ?? 'default');
      chosen[p][def.id]=options[(index+1)%options.length];
      paint();
    };
    const preview = (p) => {
      const r = ROSTER[st[p].i]; const pv = $('.pv.p' + p, s);
      pv.innerHTML = `<img class="big" src="${bust(r.id)}" alt="${r.name}">
        <div class="pv-info"><div class="nm">${r.name}</div><div class="tt">${r.title} · <span style="color:${r.color}">${r.clan}</span></div>
        <div class="wp">Weapon: ${r.weapon === 'fists' ? 'bare hands (kiho)' : r.weapon}</div>
        <label class="outfit-slot">P${p} outfit </label>
        <div class="colours">${PAL_KEYS[p].map((k, n) => `<button type="button" class="sw${st[p].done && (st[p].pal ?? 0) === n ? ' on' : ''}" data-n="${n}" title="P${p} colour ${n + 1} — press ${k}" aria-label="P${p} colour ${n + 1}, press ${k}" style="--sw:${n ? `hsl(${PAL_HUE[n]},55%,58%)` : r.color}" ${st[p].done ? 'disabled' : ''}><i></i>${k}</button>`).join('')}<span>colour</span></div>
        <ol class="moves">${r.specials.map(sp => `<li><b>${sp.name}</b><i>${inputText(sp.input, sp.btn)}</i></li>`).join('')}
        <li class="sup"><b>${r.super.name}</b><i>Rage: C + D</i></li></ol></div>`;
      pv.classList.toggle('done', st[p].done);
      pv.querySelectorAll('.colours .sw').forEach(b => b.onclick = () => { if (!st[p].done) { st[p].pal = +b.dataset.n; confirm(p); } });
      const options=outfitsFor(r.id);
      const list=el('select');
      for (const row of [{costume:'default',name:'Stock'}, ...options]) {
        const opt=el('option'); opt.value=row.costume; opt.textContent=row.name; list.appendChild(opt);
      }
      list.value=chosen[p][r.id] ?? 'default';
      list.disabled=st[p].done || !options.length;
      list.onchange=()=>{ chosen[p][r.id]=list.value; };
      // Native dropdown arrows/Enter must not also move or lock a fighter.
      list.onkeydown=e=>{ if (!['KeyQ','BracketRight'].includes(e.code)) e.stopPropagation(); };
      $('.outfit-slot',pv).appendChild(list);
    };
    const paint = () => {
      cells.forEach((c, i) => { c.classList.toggle('c1', st[1].i === i); c.classList.toggle('c2', players === 2 && st[2].i === i); });
      if (players !== 2) this.app.showcase?.clear(1);
      requestAnimationFrame(() => this.selectTarget(s));
      preview(1); if (players === 2) preview(2); else $('.pv.p2', s).innerHTML = cpuSide ? '<div class="cpu">CPU<br><small>opponents follow the arcade road</small></div>' : '';
    };
    // the confirm button picks the colour palette (A, C, D, start); a mirror match gives player 2 the next one
    const pick = p => {
      const fighter=ROSTER[st[p].i];
      return {...fighter,palette:Math.max(0,st[p].pal ?? 0),costume:chosen[p][fighter.id] ?? 'default'};
    };
    let lockCue;
    const confirm = (p) => {
      if (!hasFighterModel(ROSTER[st[p].i].id)) return this.app.toast('Fighter model unavailable');
      st[p].done = true;
      const locked = st[1].done && st[2].done;
      if (locked) this.app.audio.sfx('fighterSelect');
      paint();
      if (locked) lockCue=setTimeout(() => {
        if (!s.isConnected) return;
        const a = pick(1), b = players === 2 ? pick(2) : null;
        if (b && a.id === b.id && a.palette === b.palette && a.costume === b.costume) b.palette = (b.palette + 1) % 4;
        done(a, b);
      }, 350);
    };
    paint();
    loadOutfitCatalog().then(() => { if (s.isConnected) paint(); }).catch(() => {
      if (s.isConnected) this.app.toast('Wardrobe unavailable · Stock is still playable');
    });
    return {
      nav: () => {
        const inp = this.app.input;
        for (const p of players === 2 ? [1, 2] : [1]) {
          const m = players === 2 ? inp.menuFor(p) : inp.menu();
          if (m.back) { if (st[p].done) { clearTimeout(lockCue); st[p].done = false; paint(); } else if (p === 1) return this.app.toTitle(); }
          if (st[p].done) continue;
          if (m.costume) { rotateOutfit(p); continue; }
          const n = ROSTER.length, cols = 5;
          if (m.left) st[p].i = (st[p].i + n - 1) % n;
          if (m.right) st[p].i = (st[p].i + 1) % n;
          if (m.up) st[p].i = (st[p].i + n - cols) % n;
          if (m.down) st[p].i = (st[p].i + cols) % n;
          if (m.left || m.right || m.up || m.down) paint();
          if (m.ok || m.start || (m.palette ?? -1) >= 0) { st[p].pal = m.palette; confirm(p); }
        }
      },
    };
  }

  // the live 3D fighter replaces the bust in a select panel / VS side once it is loaded
  // where the select fighters stand: above each panel's name line, centred on the panel
  selectTarget(s) {
    const pv = [1, 2].map(p => $('.pv.p' + p, s)), nm = pv.map(e => e && $('.nm', e));
    if (!pv[0] || !nm[0]) return;
    const r = pv.map(e => e.getBoundingClientRect()), top = r[0].top + 6;
    const bottom = Math.min(...nm.filter(Boolean).map(e => e.getBoundingClientRect().top)) - 4;
    this.app.showcase?.setTarget({ top, bottom, width: r[0].width - 16, cx: r.map(x => x.left + x.width / 2) });
  }
  markLive(live) {
    live.forEach((on, i) => { for (const el of this.root.querySelectorAll(`.pv.p${i + 1}, .vs .side.${i ? 'r' : 'l'}`)) el.classList.toggle('live', on); });
    const sel = $('.screen.select', this.root); if (sel) requestAnimationFrame(() => this.selectTarget(sel));
  }
  previewError(i) {
    const status = $(`.pv.p${i + 1} .preview-status`, this.root);
    if (status) status.textContent = 'Fighter preview unavailable';
  }
  card(html, cls) { const s = this.screen('card ' + cls); s.innerHTML = `<div class="cardtext">${html}</div>`; return s; }

  // ------------------------------------------------------------------ stage select
  stage(done) {
    this.app.showcase?.stop();       // the select fighters leave with the select screen
    const s = this.screen('stage');
    s.innerHTML = `<h2>Choose the Arena</h2><div class="stages"></div><div class="hint">Random: pick the first tile</div>`;
    const list = [{ id: 'random', name: 'Random', sub: 'Let the Fortunes decide' }, ...ARENAS];
    const box = $('.stages', s);
    const tiles = list.map((a, i) => {
      const t = el('div', 'st', a.id === 'random' ? `<div class="img q">運</div>` : `<div class="img" style="background-image:url('assets/stages/${a.id}.webp')"></div><b>${a.name}</b><small>${a.sub}</small>`);
      t.onclick = () => { idx = i; pick(); }; box.appendChild(t); return t;
    });
    let idx = 0;
    const paint = () => tiles.forEach((t, i) => t.classList.toggle('on', i === idx));
    const pick = () => { this.app.audio.sfx('select'); done(idx === 0 ? ARENAS[Math.floor(Math.random() * ARENAS.length)] : list[idx]); };
    paint();
    return { nav: (m) => {
      if (m.left) idx = (idx + list.length - 1) % list.length; if (m.right) idx = (idx + 1) % list.length;
      if (m.up) idx = (idx + list.length - 4) % list.length; if (m.down) idx = (idx + 4) % list.length;
      if (m.left || m.right || m.up || m.down) paint();
      if (m.ok || m.start) pick(); if (m.back) this.app.toTitle();
    } };
  }

  // ------------------------------------------------------------------ VS
  versus(a, b, arena, sub) {
    const s = this.screen('vs');
    s.innerHTML = `<div class="side l" style="--c:${a.color}"><img src="${bust(a.id, 'determined')}" onerror="this.src='${bust(a.id)}'"><div class="nm">${a.name}</div><div class="tt">${a.title}</div></div>
      <div class="vsmark">VS</div>
      <div class="side r" style="--c:${b.color}"><img src="${bust(b.id, 'determined')}" onerror="this.src='${bust(b.id)}'"><div class="nm">${b.name}</div><div class="tt">${b.title}</div></div>
      <div class="where">${arena.name}${sub ? ' · ' + sub : ''}<div class="loading"><i></i></div></div>`;
    this.markLive([this.app.showcase?.has(0), this.app.showcase?.has(1)]);
    return s;
  }
  loading(p) { const i = $('.vs .loading i', this.root); if (i) i.style.width = Math.round(p * 100) + '%'; }

  // ------------------------------------------------------------------ results / pause / move list
  results(winner, loser, quote, items, onPick) {
    const s = this.screen('results');
    s.innerHTML = `<div class="win" style="--c:${winner ? winner.color : '#888'}">
        ${winner ? `<img src="${bust(winner.id, 'happy')}" onerror="this.src='${bust(winner.id)}'">` : ''}
        <div class="txt"><div class="who">${winner ? winner.name + ' wins' : 'Draw'}</div><blockquote>${quote ?? ''}</blockquote></div>
        ${loser ? `<img class="lose" src="${bust(loser.id, 'hurt')}" onerror="this.src='${bust(loser.id)}'">` : ''}
      </div><ul class="menu"></ul>`;
    return this.menu($('.menu', s), items, onPick);
  }
  overlay(cls) { const o = el('div', 'overlay ' + cls); this.root.appendChild(o); return o; }
  pause(def1, def2, items, onPick) {
    const o = this.overlay('pause');
    o.innerHTML = `<div class="panel"><h2>Paused</h2><ul class="menu"></ul></div>`;
    const m = this.menu($('.menu', o), items, onPick); m.el = o; return m;
  }
  // Options: audio volumes + voice language (audio.js, 'rs_audio') and presentation comfort
  // ('rs_settings': screen shake, screen flash). Changes apply and save immediately.
  options(app, onClose) {
    const a = app.audio;
    const LANGS = { ja: '日本語 Japanese', en: 'English', off: 'Off' };
    const o = this.overlay('options');
    o.innerHTML = `<div class="panel"><h2>Options</h2>
      <div class="optrow"><label for="opt-music">Music</label><input id="opt-music" type="range" min="0" max="1" step="0.05" value="${a.musicVol}"></div>
      <div class="optrow"><label for="opt-sfx">Sound effects</label><input id="opt-sfx" type="range" min="0" max="1" step="0.05" value="${a.sfxVol}"></div>
      <div class="optrow"><label for="opt-voice">Voices</label><input id="opt-voice" type="range" min="0" max="1" step="0.05" value="${a.voiceVol}"></div>
      <div class="optrow"><label for="opt-lang">Voice language</label><button id="opt-lang" type="button">${LANGS[a.voiceLang] ?? a.voiceLang}</button></div>
      <div class="optrow"><label for="opt-shake">Screen shake</label><input id="opt-shake" type="checkbox"${settings.shake ? ' checked' : ''}></div>
      <div class="optrow"><label for="opt-flash">Screen flash</label><input id="opt-flash" type="checkbox"${settings.flash ? ' checked' : ''}></div>
      <div class="hint">Changes save to this browser automatically.</div>
      <div class="optdone"><button id="opt-done" type="button">Done</button></div></div>`;
    const close = () => { o.remove(); onClose?.(); };
    $('#opt-music', o).oninput = e => a.setVolumes(+e.target.value, a.sfxVol, a.voiceVol);
    $('#opt-sfx', o).oninput = e => a.setVolumes(a.musicVol, +e.target.value, a.voiceVol);
    $('#opt-voice', o).oninput = e => a.setVolumes(a.musicVol, a.sfxVol, +e.target.value);
    $('#opt-lang', o).onclick = () => {
      const order = ['ja', 'en', 'off'];
      a.setVoiceLang(order[(order.indexOf(a.voiceLang) + 1) % 3]);
      $('#opt-lang', o).textContent = LANGS[a.voiceLang] ?? a.voiceLang;
    };
    $('#opt-shake', o).onchange = e => settings.set('shake', e.target.checked);
    $('#opt-flash', o).onchange = e => settings.set('flash', e.target.checked);
    $('#opt-done', o).onclick = close;
    o.onclick = ev => { if (ev.target === o) close(); };
    return o;
  }

  moveList(defs, onClose) {
    const o = this.overlay('movelist');
    o.innerHTML = `<div class="panel wide">${defs.map(r => `<div class="ml"><img src="${bust(r.id)}"><div><h3 style="color:${r.color}">${r.name}</h3>
      <table><tr class="fdh"><th></th><th></th><th>Start</th><th>Act</th><th>Rec</th><th>Dmg</th></tr>${r.specials.map(sp => `<tr><td>${sp.name}</td><td>${inputText(sp.input, sp.btn)}</td><td class="fd">${sp.startup ?? '—'}</td><td class="fd">${sp.active ?? '—'}</td><td class="fd">${sp.recovery ?? '—'}</td><td class="fd">${sp.dmg ?? '—'}</td></tr>`).join('')}
      <tr class="sup"><td>${r.super.name} <small>(super)</small></td><td>Rage full: C + D</td><td class="fd">${r.super.startup ?? '—'}</td><td class="fd">${r.super.active ?? '—'}</td><td class="fd">${r.super.recovery ?? '—'}</td><td class="fd">—</td></tr></table></div></div>`).join('')}
      <h3>Everyone</h3><table>${UNIVERSAL.map(([a, b]) => `<tr><td>${a}</td><td>${b}</td></tr>`).join('')}</table>
      <div class="hint">Frames = startup / active / recovery in 60ths of a second. Slash strength (A / B / C) sets the speed and reach of specials. Press any button to close.</div></div>`;
    o.onclick = () => onClose();
    return o;
  }
  controls(input, o = this.overlay('controls')) {
    const pads = input.pads();
    const fam = padFamily(pads[0]?.id);
    const hkSelect = (slot) => {
      const pad = slot === 'pad';
      const choices = pad ? Array.from({length:Math.max(17,...pads.map(p => p.buttons.length))}, (_,i) => i) :
        [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map(c => 'Key' + c).concat(...['Digit','Numpad'].map(prefix => Array.from({length:10}, (_,i) => prefix+i)));
      const candidates = choices.filter(c => input.canBindHeavyKick(slot,c) || (pad && input.heavyKickSwap(c)));
      return `<select data-hk="${slot}" aria-label="Remap ${pad ? 'controller' : 'P'+slot} Heavy Kick"><option value="">Remap…</option>${candidates.map(c => {
        const swap = pad && input.heavyKickSwap(c);
        return `<option value="${c}">${pad ? padLabel(fam,c) : keyName(c)}${swap ? ' (alternate '+swap+')' : ''}</option>`;
      }).join('')}</select>`;
    };
    const row = (p) => {
      const k = input.keymap[p] || DEFAULT_KEYS[p];
      return `<tr><th>P${p} keys</th><td>${['up', 'down', 'left', 'right'].map(d => keyName(k[d][0])).join(' ')}<br>Step away / near: ${keyName((k.depthAway ?? DEFAULT_KEYS[p].depthAway)[0])} / ${keyName((k.depthNear ?? DEFAULT_KEYS[p].depthNear)[0])}</td>
        <td>A ${keyName(k.A[0])} · B ${keyName(k.B[0])} · C ${keyName(k.C[0])} · Light Kick ${keyName(k.D[0])} · Heavy Kick ${k.HK.map(keyName).join(' / ') || 'unbound'} ${hkSelect(p)} · Evade ${(k.evade ?? DEFAULT_KEYS[p].evade).map(keyName).join(' / ') || '—'}</td></tr>`;
    };
    const pm = input.padmap;
    const layouts = {modern:'Modern', classic:'Classic', custom:'Saved custom'};
    o.innerHTML = `<div class="panel wide"><h2>Controls</h2>
      <p><label>Controller layout: <select data-layout>${input.padPresets.map(id => `<option value="${id}"${id === input.padPreset ? ' selected' : ''}>${layouts[id]}</option>`).join('')}</select></label> · D-pad ← / → to switch</p>
      <table>${row(1)}${row(2)}
      <tr><th>Controller</th><td>Left stick / D-pad<br>Right stick ↑ / ↓: step away / near</td><td>A-slash ${padLabel(fam, pm.A[0])} · B-slash ${padLabel(fam, pm.B[0])} · C-slash ${pm.C.map(i => padLabel(fam,i)).join(' / ')} · Light Kick ${pm.D.map(i => padLabel(fam,i)).join(' / ')} · Heavy Kick ${pm.HK.map(i => padLabel(fam,i)).join(' / ') || 'unbound'} ${hkSelect('pad')} · Evade ${(pm.evade ?? DEFAULT_PAD.evade).map(i => padLabel(fam,i)).join(' / ') || '—'} · Super ${padLabel(fam, pm.CD[0])} · Pause ${padLabel(fam, pm.start[0])}</td></tr></table>
      <p>D is Light Kick; HK is Heavy Kick. Hold down for a low kick (D) or a knockdown sweep (HK). Heavy Kick and sweep recover slowly. HK never triggers a special.</p>
      <p>Toward + Heavy Kick catches sidesteps. Release crouch and tap medium slash for a rising mid. Tap light slash just after an ordinary grasp catches you to break it.</p>
      <p>Tap Evade while holding depth to dodge, or toward / away to roll. Neutral dodges near; depth wins on diagonals. Both leave you open during recovery.</p>
      <p>Taunt: stand still and press light + medium slash together. Finish the one-second gesture for +15 Rage. You cannot guard during it.</p>
      <h3>Controllers</h3><ul class="pads">${pads.length ? pads.map(p => `<li>#${p.index} ${p.id.slice(0, 48)} → <b>P${input.padOwner[p.index] ?? '-'}</b> <button data-i="${p.index}" data-p="1">P1</button><button data-i="${p.index}" data-p="2">P2</button></li>`).join('') : '<li>No controller detected. Plug one in and press a button.</li>'}</ul>
      <div class="hint">Xbox and PlayStation (DualSense / DualShock) pads use the standard layout. Click to close.</div></div>`;
    const chooseLayout = name => { if (input.setPadPreset(name)) this.controls(input,o); };
    o.nav = m => {
      if (m.left === m.right || o.contains(document.activeElement) && document.activeElement.tagName === 'SELECT') return;
      const ids = input.padPresets;
      chooseLayout(ids[(ids.indexOf(input.padPreset) + (m.right ? 1 : -1) + ids.length) % ids.length]);
    };
    o.querySelectorAll('select[data-layout]').forEach(s => {
      s.onclick = e => e.stopPropagation();
      s.onchange = () => chooseLayout(s.value);
    });
    o.querySelectorAll('select[data-hk]').forEach(s => {
      s.onclick = e => e.stopPropagation();
      s.onchange = () => {
        if (!s.value) return;
        const slot = s.dataset.hk === 'pad' ? 'pad' : Number(s.dataset.hk);
        input.bindHeavyKick(slot, slot === 'pad' ? Number(s.value) : s.value);
        this.controls(input,o);
      };
    });
    o.querySelectorAll('button').forEach(b => b.onclick = (e) => { e.stopPropagation(); input.assignPad(+b.dataset.i, +b.dataset.p); this.controls(input,o); });
    o.onclick = () => { o.remove(); if (this.app.overlay === o) this.app.overlay = null; };
    return o;
  }
}

// a dry-brush ink stroke, drawn once: a dense band with bristle streaks feathering out at both ends
let brushURL;
function brushStroke() {
  if (brushURL) return brushURL;
  const c = document.createElement('canvas'); c.width = 1400; c.height = 360; const g = c.getContext('2d');
  const ink = (a) => `rgba(14,6,5,${a})`;
  g.fillStyle = ink(1); g.fillRect(260, 20, 880, 320);
  for (let i = 0; i < 520; i++) {                        // bristles: thin strokes of random length off both ends
    const y = 10 + Math.random() * 340, w = 1 + Math.random() * 4, len = 60 + Math.random() * 250, a = 0.5 + Math.random() * 0.5;
    g.fillStyle = ink(a);
    g.fillRect(260 - len * Math.random(), y, len, w);
    g.fillRect(1140 - len * (1 - Math.random()), y, len, w);
  }
  for (let i = 0; i < 40; i++) {                         // ragged top and bottom edges
    g.fillStyle = ink(1); const x = 260 + Math.random() * 880;
    g.fillRect(x, 6 + Math.random() * 16, 30 + Math.random() * 120, 20);
    g.fillRect(x, 336 - Math.random() * 16, 30 + Math.random() * 120, 20);
  }
  g.globalCompositeOperation = 'source-atop';            // a red undertone streak through the ink
  const r = g.createLinearGradient(0, 0, 0, 360); r.addColorStop(0.35, 'rgba(120,10,10,0)'); r.addColorStop(0.5, 'rgba(120,10,10,.45)'); r.addColorStop(0.65, 'rgba(120,10,10,0)');
  g.fillStyle = r; g.fillRect(0, 0, 1400, 360);
  return (brushURL = c.toDataURL());
}

// ------------------------------------------------------------------ HUD
class HUD {
  constructor(root) {
    this.el = el('div', 'hud hidden');
    this.el.innerHTML = `
      <div class="bar p1"><img class="por"><div class="life"><i class="red"></i><i class="hp"></i></div><div class="nm"></div><div class="wins"></div><div class="rage"><i></i><span>怒</span></div><div class="buffs"></div></div>
      <div class="clock">60</div>
      <div class="bar p2"><img class="por"><div class="life"><i class="red"></i><i class="hp"></i></div><div class="nm"></div><div class="wins"></div><div class="rage"><i></i><span>怒</span></div><div class="buffs"></div></div>
      <div class="announce"></div><div class="pops p1"></div><div class="pops p2"></div>
      <div class="cutin"><img><div class="mv"></div></div><div class="victory"><img><div class="txt"><b></b><q></q></div></div><div class="train"><ol class="inputs"></ol><div class="frames"></div><div class="ttools"></div></div>
      <div class="combo p1"></div><div class="combo p2"></div><div class="callout p1"></div><div class="callout p2"></div>
      <div class="stampbox"></div><div class="wipe"></div><div class="flash"></div>`;
    $('.wipe', this.el).style.backgroundImage = `url(${brushStroke()})`;
    root.appendChild(this.el);
    this.redHp = [1, 1];
    // cached nodes: the HUD updates every frame, so it never queries the DOM there
    this.bars = [1, 2].map(p => {
      const b = $(`.bar.p${p}`, this.el);
      return { b, hp: $('.hp', b), red: $('.red', b), rage: $('.rage i', b), por: $('.por', b), wins: $('.wins', b), buffs: $('.buffs', b), last: {} };
    });
    this.clockEl = $('.clock', this.el);
  }
  show(match) {
    // a new match: no call from the last one may replay when the HUD reappears
    for (const e of this.el.querySelectorAll('.announce, .stampbox, .callout, .combo, .wipe, .cutin')) e.classList.remove('go', 'on', 'pop', 'out');
    this.redHp = [1, 1];
    this.el.classList.remove('hidden');
    match.f.forEach((f, i) => {
      const b = $(`.bar.p${i + 1}`, this.el);
      $('.por', b).src = bust(f.def.id); $('.nm', b).textContent = f.def.name;
      b.style.setProperty('--clan', f.def.color);
    });
  }
  hide() { this.el.classList.add('hidden'); this.victoryOff(); }
  update(m) {
    const set = (c, k, v, fn) => { if (c.last[k] !== v) { c.last[k] = v; fn(v); } };
    m.f.forEach((f, i) => {
      const c = this.bars[i], r = f.hp / f.maxHp;
      // the red "damage taken" bar waits a moment after a hit, then drains (fighting-game convention)
      if (r < this.redHp[i] && f.flash > 0) c.redHold = 30;
      if (c.redHold > 0) c.redHold--; else this.redHp[i] = Math.max(r, this.redHp[i] - 0.006);
      if (r > this.redHp[i]) this.redHp[i] = r;
      set(c, 'hp', (r * 100).toFixed(1), v => { c.hp.style.width = v + '%'; });
      set(c, 'red', (this.redHp[i] * 100).toFixed(1), v => { c.red.style.width = v + '%'; });
      set(c, 'rage', (f.raging ? (f.rageT / 600) * 100 : f.rage).toFixed(1), v => { c.rage.style.width = v + '%'; });
      set(c, 'raging', f.raging, v => c.b.classList.toggle('raging', v));
      set(c, 'danger', r < 0.25, v => c.b.classList.toggle('danger', v));
      const por = c.por, mood = r < 0.3 ? 'hurt' : f.raging ? 'angry' : 'neutral';
      if (por.dataset.mood !== mood) { por.dataset.mood = mood; por.onerror = () => { por.onerror = null; por.src = bust(f.def.id); }; por.src = bust(f.def.id, mood); }
      set(c, 'wins', f.wins + '/' + m.opts.rounds, () => { c.wins.innerHTML = '●'.repeat(f.wins) + '<span>' + '○'.repeat(Math.max(0, m.opts.rounds - f.wins)) + '</span>'; });
      const bf = Object.entries(f.buffs).filter(([, v]) => v.t > 0).map(([k]) => k);
      if (f.focus) bf.push('focus ×' + f.focus);
      if (f.disarmed) bf.push('disarmed');
      set(c, 'buffs', bf.join(' · '), v => { c.buffs.textContent = v; });
    });
    this.trainPanel(m);
    const clock = m.opts.training ? '∞' : String(Math.max(0, m.clock));
    if (this.clockEl.textContent !== clock) { this.clockEl.textContent = clock; this.clockEl.classList.toggle('low', !m.opts.training && m.clock <= 10); }
  }
  // the winner's portrait and line in a lacquered box at the foot of the screen, while the victory pose plays
  victory(def, quote, perfect) {
    const v = $('.victory', this.el);
    $('img', v).src = bust(def.id, 'happy'); $('img', v).onerror = function () { this.onerror = null; this.src = bust(def.id); };
    $('b', v).textContent = def.name + (perfect ? ' · 完勝 Perfect' : '');
    $('q', v).textContent = quote ?? '';
    v.style.setProperty('--c', def.color); v.classList.add('go');
  }
  // training dojo overlay: input history (newest on top, frames held) and the last move's frame data
  trainPanel(m) {
    const box = $('.train', this.el), T = m.train;
    box.classList.toggle('on', !!T);
    if (!T || (T.t % 4)) return;
    const hist = T.hist.map(h => `<li><b>${h.tok}</b><i>${Math.min(99, h.f + 1)}</i></li>`).join('');
    if (hist !== this.lastHist) { this.lastHist = hist; $('.inputs', box).innerHTML = hist; }
    const I = T.info, sgn = v => v == null ? '—' : v === 'KD' ? 'KD' : (v > 0 ? '+' : '') + v;
    const fr = I ? `<h4>${I.name}</h4><table><tr><th>Startup</th><td>${I.startup}</td></tr><tr><th>Active</th><td>${I.active}</td></tr>
      <tr><th>Recovery</th><td>${I.recovery}</td></tr><tr><th>On block</th><td class="${I.onBlock < 0 ? 'neg' : 'pos'}">${sgn(I.onBlock)}</td></tr>
      <tr><th>On hit</th><td class="${I.onHit < 0 ? 'neg' : 'pos'}">${sgn(I.onHit)}</td></tr><tr><th>Damage</th><td>${I.dmg || '—'}</td></tr>
      <tr><th>Combo</th><td>${T.combo ? T.combo + ' hit' + (T.combo > 1 ? 's' : '') + ' · ' + Math.round(T.comboDmg) : '—'}</td></tr></table>` : '<h4>Frame data</h4><p>Attack to see it.</p>';
    if (fr !== this.lastFr) { this.lastFr = fr; $('.frames', box).innerHTML = fr; }
    const D = { none: 'stand', crouch: 'crouch', block: 'block', jump: 'jump', attack: 'attack' };
    const tt = `<button class="tt" data-tt="dummy">Dummy: ${D[T.dummy] ?? 'stand'}<kbd>T</kbd></button>`
      + `<button class="tt" data-tt="boxes">Boxes: ${T.boxes ? 'on' : 'off'}<kbd>G</kbd></button>`
      + `<button class="tt" data-tt="step">Step 1f<kbd>F</kbd></button>`;
    if (tt !== this.lastTT) {
      this.lastTT = tt;
      const el = $('.ttools', box);
      el.innerHTML = tt;
      el.onclick = (ev) => {
        const b = ev.target.closest('[data-tt]');
        if (!b) return;
        if (b.dataset.tt === 'dummy') this.app.cycleDummy();
        else if (b.dataset.tt === 'boxes') { m.train.boxes = !m.train.boxes; this.app.toast('Hitboxes: ' + (m.train.boxes ? 'on' : 'off')); }
        else if (b.dataset.tt === 'step') this.app.frameStep();
      };
    }
  }
  // round call: a red hanko stamp slams down with the round's numeral, the words under it
  stamp(kanji, words) {
    const b = $('.stampbox', this.el);
    b.innerHTML = `<div class="hanko">${kanji}</div><div class="words">${words}</div>`;
    b.classList.remove('go'); void b.offsetWidth; b.classList.add('go');
  }
  // an ink brush stroke sweeps across the screen between rounds (it covers the reset)
  wipe() { const w = $('.wipe', this.el); w.classList.remove('go'); void w.offsetWidth; w.classList.add('go'); }
  comboCount(side, n) {
    const c = $(`.combo.p${side}`, this.el);
    c.innerHTML = `<b>${n}</b><span>連撃 hits</span>`;
    c.classList.remove('pop', 'out'); void c.offsetWidth; c.classList.add('on', 'pop');
  }
  comboEnd(side) { $(`.combo.p${side}`, this.el).classList.add('out'); }
  callout(side, kanji, words) {
    const c = $(`.callout.p${side}`, this.el);
    c.innerHTML = `<b>${kanji}</b><span>${words}</span>`;
    c.classList.remove('go'); void c.offsetWidth; c.classList.add('go');
  }
  victoryOff() { $('.victory', this.el)?.classList.remove('go'); }
  announce(text, kind) {
    const a = $('.announce', this.el);
    a.className = 'announce ' + kind; a.textContent = text;
    void a.offsetWidth; a.classList.add('go');
  }
  popup(side, text, color) {
    const p = el('div', 'pop', text); p.style.color = hex(color ?? 0xffffff);
    $(`.pops.p${side}`, this.el).appendChild(p); setTimeout(() => p.remove(), 1200);
  }
  cutIn(def, name) {
    const c = $('.cutin', this.el); this.cutFighter = def;
    $('img', c).src = bust(def.id, 'angry'); $('img', c).onerror = function () { this.onerror = null; this.src = bust(def.id); };
    $('.mv', c).textContent = name; c.style.setProperty('--c', def.color);
    c.classList.remove('go'); void c.offsetWidth; c.classList.add('go');
    setTimeout(() => { this.cutFighter = null; }, 820);
  }
  flash(a) { if (!settings.flash) return; const f = $('.flash', this.el); f.style.transition = 'none'; f.style.opacity = a; requestAnimationFrame(() => { f.style.transition = 'opacity .35s'; f.style.opacity = 0; }); }
}
