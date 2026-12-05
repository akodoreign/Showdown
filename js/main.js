// Rokugan Showdown: app shell, modes, loop, and the integration API (see INTEGRATION.md).
import * as THREE from 'three';
import { ROSTER, BY_ID } from './roster.js';
import { ARENAS, ARENA_BY_ID, Arena } from './arena.js';
import { Input } from './input.js';
import { Audio } from './audio.js';
import { FX } from './fx.js';
import { UI } from './ui.js';
import { Match } from './game.js';
import { loadFighters, loadWardrobe, loadOutfitCatalog, hasFighterModel, outfitsFor, selectOutfit } from './live-fighter.js';
import { titleOutfit } from './showcase-outfits.js';
import { openMotionBrowser } from './anim/motion-browser.js';
import { Showcase } from './showcase.js';
import { TrainViz } from './train-viz.js';
import { randomSeed, nextSeed } from './rng.js';

export const VERSION = '0.91.2';

// Canonical wardrobe looks for fighters whose base GLB diverges from their select-screen bust
// (art lift 2026-12-05: cards and arcade must present the look the select screen promises).
export const CANONICAL_COSTUME = { akuro: '02-showdown-default' };

class App {
  constructor() {
    const canvas = document.getElementById('view');
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(2, devicePixelRatio));
    this.renderer.shadowMap.enabled = true; this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping; this.renderer.toneMappingExposure = 1.05;
    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(36, 16 / 9, 0.1, 900);
    this.camera.position.set(0, 2, 9);
    this.input = new Input();
    this.audio = new Audio({ voiceLang: new URLSearchParams(location.search).get('voiceLang') });
    this.fx = new FX(this.scene); this.arena = new Arena(this.scene);
    this.ui = new UI(document.getElementById('ui'), this);
    // Training dojo shortcuts: T dummy behavior, G hitboxes, F frame step (pauses, then advances 1).
    window.addEventListener('keydown', (e) => {
      const m = this.match;
      if (!m?.train || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
      if (e.code === 'KeyT' && !this.overlay) this.cycleDummy();
      else if (e.code === 'KeyG' && !this.overlay) { m.train.boxes = !m.train.boxes; this.toast('Hitboxes: ' + (m.train.boxes ? 'on' : 'off')); }
      else if (e.code === 'KeyF') this.frameStep();
    });
    this.showcase = new Showcase(this.scene, this.camera);
    this.trainViz = new TrainViz(this.scene);
    this.showcase.onChange = () => this.ui.markLive?.([this.showcase.has(0), this.showcase.has(1)]);
    this.showcase.onError = i => this.ui.previewError(i);
    this.listeners = {};
    this.screen = null; this.match = null; this.paused = null; this.acc = 0; this.last = performance.now();
    this.difficulty = +(localStorage.getItem('rs_diff') || 2);
    addEventListener('resize', () => this.resize()); this.resize();
    this.input.onPad = (pad, p) => this.toast(`Controller connected → Player ${p}`);
    requestAnimationFrame((t) => this.loop(t));
  }
  resize() {
    const w = innerWidth, h = innerHeight;
    this.renderer.setSize(w, h); this.camera.aspect = w / h; this.camera.updateProjectionMatrix();
    const select = document.querySelector('.screen.select');
    if (select) this.ui.selectTarget(select);
  }
  on(ev, cb) { (this.listeners[ev] ||= []).push(cb); return () => this.off(ev, cb); }
  off(ev, cb) { this.listeners[ev] = (this.listeners[ev] || []).filter(x => x !== cb); }
  emit(ev, data) {
    for (const cb of this.listeners[ev] || []) try { cb(data); } catch (e) { console.error(e); }
    for (const cb of this.listeners['*'] || []) try { cb(ev, data); } catch (e) { console.error(e); }
    // embedding hooks: parent frame / opener get every event as a message
    const msg = { source: 'rokugan-showdown', type: ev, data };
    try { if (window.parent !== window) window.parent.postMessage(msg, '*'); } catch { /* cross-origin */ }
    try { window.opener?.postMessage(msg, '*'); } catch { /* none */ }
  }
  toast(t) { const d = document.createElement('div'); d.className = 'toast'; d.textContent = t; document.body.appendChild(d); setTimeout(() => d.remove(), 2500); }

  // ---------------------------------------------------------------- loop
  loop(t) {
    requestAnimationFrame((t2) => this.loop(t2));
    const dt = Math.min(0.1, (t - this.last) / 1000); this.last = t;
    this.acc += dt;
    while (this.acc >= 1 / 60) {
      this.acc -= 1 / 60;
      this.input.poll();
      this.tick();
    }
    this.fx.update(dt);
    this.trainViz.update(this.match);
    this.arena.update(dt, t / 1000);
    if (!this.match) { if (this.showcase.active) this.showcase.update(dt, t / 1000); else this.idleCamera(t / 1000); }
    this.renderer.render(this.scene, this.camera);
    if (this.match && location.pathname.startsWith('/game/') && window.parent !== window) {
      try { window.parent.showdownAttractCapture?.(window, this.renderer.domElement); } catch { /* optional same-origin monitor */ }
    }
  }
  idleCamera(t) {
    if (this.arena.painted) {      // painted stages are framed for the fight camera: a slow pan, not an orbit
      const x = Math.sin(t * 0.15) * 3;
      this.camera.position.set(x, 1.9, 9.5); this.camera.lookAt(x, 1.2, 0); return;
    }
    this.camera.position.set(Math.sin(t * 0.12) * 9, 3.2, Math.cos(t * 0.12) * 11);
    this.camera.lookAt(0, 1.2, 0);
  }
  tick() {
    const m = this.input.menu();
    if (this.overlay) {
      if (m.ok || m.back || m.start) { this.overlay.remove(); this.overlay = null; }
      else this.overlay.nav?.(m);
      return;
    }
    if (this.match) {
      if (this.paused) { this.paused.nav(m); return; }
      if (m.start && !this.match.over) return this.pause();
      this.match.step();
      if (this.match.over && !this.resultsShown) {
        this.resultsShown=true;
        const finished=this.match;
        setTimeout(()=>{ if (this.match===finished) this.afterMatch(); },600);
      }
      return;
    }
    this.screen?.nav?.(m);
  }

  // ---------------------------------------------------------------- screens
  playTitleTheme() {
    this.audio.playMusic('banners_at_dawn');
  }

  playInterlude() {
    this.audio.playMusic('sakura_interlude');
  }

  async toTitle() {
    this.endMatch();
    await Promise.all([this.showcaseArena(),loadWardrobe(),loadOutfitCatalog().catch(() => {})]);
    this.playTitleTheme();
    // two travelers face off either side of the menu, a new pair each visit
    const pool = ROSTER.filter(r => !r.boss), a = pool[Math.floor(Math.random() * pool.length)];
    let b = ROSTER[Math.floor(Math.random() * ROSTER.length)]; if (b.id === a.id) b = ROSTER[(ROSTER.indexOf(b) + 3) % ROSTER.length];
    if (hasFighterModel(a.id) || hasFighterModel(b.id)) {
      this.showcase.start('title');
      if (hasFighterModel(a.id)) this.showcase.set(0, {...a, costume:titleOutfit(outfitsFor(a.id))});
      if (hasFighterModel(b.id)) this.showcase.set(1, {...b, costume:titleOutfit(outfitsFor(b.id))});
    }
    this.screen = this.ui.title([
      { label: 'Arcade — Road of Blades', act: () => this.arcadeStart() },
      { label: 'Versus — 2 Players', act: () => this.versusStart(2) },
      { label: 'Versus CPU', act: () => this.versusStart(1) },
      { label: 'Training Dojo', act: () => this.versusStart(1, true) },
      { label: 'Move List', act: () => { this.overlay = this.ui.moveList(ROSTER, () => { this.overlay?.remove(); this.overlay = null; }); } },
      { label: 'Controls', act: () => { this.overlay = this.ui.controls(this.input); } },
      { label: 'Options', act: () => { this.overlay?.remove?.(); this.overlay = this.ui.options(this, () => { this.overlay?.remove(); this.overlay = null; }); } },
      { label: `Difficulty: ${['', 'Easy', 'Normal', 'Hard', 'Master'][this.difficulty]}`, act: () => { this.difficulty = this.difficulty % 4 + 1; localStorage.setItem('rs_diff', this.difficulty); this.toTitle(); } },
      { label: `Voices: ${{ ja: '日本語 Japanese', en: 'English', off: 'Off' }[this.audio.voiceLang]}`, act: () => {
        const order = ['ja', 'en', 'off']; this.audio.setVoiceLang(order[(order.indexOf(this.audio.voiceLang) + 1) % 3]); this.toTitle(); } },
    ], (it) => it.act());
  }
  async showcaseArena() {
    if (this.arena.def) return;
    await this.arena.load(ARENA_BY_ID.plains_of_thunder);
  }

  arcadeStart() {
    this.showcase.stop();
    this.playInterlude();
    this.screen = this.ui.select({ players: 1, cpuSide: true, title: 'Arcade — choose your traveler' }, (p1) => {
      const others = ROSTER.filter(r => hasFighterModel(r.id) && r.id !== p1.id && r.id !== 'akuro');
      if (others.length < 6 || !hasFighterModel(p1.id === 'akuro' ? 'katsuo' : 'akuro')) {
        this.toTitle();
        this.toast('Arcade opponents unavailable');
        return;
      }
      const road = [];
      while (road.length < 6) { const r = others[Math.floor(Math.random() * others.length)]; if (!road.includes(r)) road.push(r); }
      road.push(p1.id === 'akuro' ? BY_ID.katsuo : BY_ID.akuro);
      this.arcade = { p1, road, stage: 0 };
      this.arcadeNext();
    });
  }
  arcadeNext() {
    const a = this.arcade; const opp = a.road[a.stage];
    if (a.stage === a.road.length - 1 && !a.bossShown) { a.bossShown = true; return this.bossIntro(opp, () => this.arcadeNext()); }
    const arena = a.stage === a.road.length - 1 ? ARENA_BY_ID.plains_of_thunder : ARENA_BY_ID[opp.home] || ARENAS[a.stage % ARENAS.length];
    this.startMatch({ p1: a.p1, p2: opp, arena, cpu: { 2: true }, difficulty: Math.min(4, this.difficulty + (a.stage >= 5 ? 1 : 0)), mode: 'arcade',
      p2Outfit: CANONICAL_COSTUME[opp.id],
      sub: `Stage ${a.stage + 1} / ${a.road.length}${a.stage === a.road.length - 1 ? ' · Final' : ''}` });
  }
  versusStart(players, training = false) {
    this.showcase.stop();
    this.playInterlude();
    this.screen = this.ui.select({ players: 2, cpuSide: false, title: training ? 'Training — you, then the dummy' : players === 2 ? 'Versus' : 'Versus CPU — you, then your opponent' }, (p1, p2) => {
      this.stageSelect((arena) => this.startMatch({ p1, p2, arena, cpu: players === 2 ? {} : { 2: !training }, training, difficulty: this.difficulty, mode: training ? 'training' : 'versus' }));
    });
  }

  stageSelect(done) {
    this.playInterlude();
    this.screen = this.ui.stage(done);
  }

  // ---------------------------------------------------------------- match
  async startMatch(o) {
    this.endMatch();
    const request=this.matchRequest;
    this.screen = null;
    this.playInterlude();
    const outfits=[o.p1Outfit ?? o.p1?.costume, o.p2Outfit ?? o.p2?.costume];
    await Promise.all([loadWardrobe(), outfits.some(id=>id && id!=='default') &&
      loadOutfitCatalog().catch(() => { if (request===this.matchRequest) this.toast('Wardrobe unavailable · using Stock'); })]);
    if (request!==this.matchRequest) return;
    const look=(fighter,outfit)=>{
      const def=typeof fighter==='string'?BY_ID[fighter]:fighter;
      return {...def,costume:selectOutfit(def.id,outfit ?? def.costume)};
    };
    const p1=look(o.p1,o.p1Outfit);
    let p2=look(o.p2,o.p2Outfit);
    if (p2 && p1.id === p2.id && p1.costume === p2.costume && (p1.palette ?? 0) === (p2.palette ?? 0)) {
      p2 = { ...p2, palette: ((p1.palette ?? 0) + 1) % 4 };
    }
    const arena = typeof o.arena === 'string' ? ARENA_BY_ID[o.arena] : o.arena || ARENA_BY_ID[p2.home] || ARENAS[0];
    if (!hasFighterModel(p1.id) || !hasFighterModel(p2.id)) {
      await this.toTitle();
      this.toast('Fighter models unavailable');
      this.emit('matchLoadError', {p1:p1.id, p2:p2.id, arena:arena.id});
      return;
    }
    this.ui.versus(p1, p2, arena, o.sub);
    this.showcase.start('vs');
    for (const [i, d] of [[0, p1], [1, p2]]) if (this.showcase.cache.has(this.showcase.key(d))) this.showcase.set(i, d, { state: 'intro' }); else this.showcase.clear(i);
    const t0 = performance.now();
    let arenaProgress=0,parts=0;
    const loading=()=>{ if (request===this.matchRequest) this.ui.loading(arenaProgress*.38+Math.min(parts/9,.99)*.56); };
    let visuals;
    try {
      [,visuals]=await Promise.all([
        this.arena.load(arena,p=>{ arenaProgress=p; loading(); }),
        loadFighters([p1,p2],n=>{ parts=n; loading(); }),
        this.audio.loadVoices(p1.id),this.audio.loadVoices(p2.id),
      ]);
    } catch (error) {
      if (request!==this.matchRequest) return;
      console.error('Could not load match',error);
      this.showcase.stop();
      const card=this.ui.card('<h2>Could not load this match</h2><p></p><ul class="menu"></ul>', 'error');
      card.querySelector('p').textContent=error.message ?? String(error);
      this.screen=this.ui.menu(card.querySelector('ul'),[{label:'Return to title'}],()=>this.toTitle());
      this.emit('matchLoadError',{p1:p1.id,p2:p2.id,arena:arena.id});
      return;
    }
    if (request!==this.matchRequest) { visuals.dispose(); return; }
    this.ui.loading(1);
    // fighters that were not cached from select come in now, from the match's own loaded assets
    for (const [i, d] of [[0, p1], [1, p2]]) if (!this.showcase.has(i) && visuals.views[i]) this.showcase.set(i, d, { state: 'intro', views: visuals.views[i] });
    await new Promise(r => setTimeout(r, Math.max(1500, 2400 - (performance.now() - t0))));
    if (request!==this.matchRequest) { visuals.dispose(); return; }
    this.showcase.stop(); this.showcase.disposeCache();
    this.ui.clear();
    const seed = o.seed != null ? o.seed >>> 0 : (this.seed ?? randomSeed());
    this.seed = nextSeed(seed);
    this.lastOpts = { ...o, p1, p2, arena };
    delete this.lastOpts.seed;   // rematch derives from the cursor, not a frozen seed
    this.audio.playMusic(arena.music ?? arena.id);
    this.match = new Match({ p1, p2, cpu: o.cpu || {}, difficulty: o.difficulty ?? this.difficulty, rounds: o.rounds ?? 2, timer: o.timer ?? 60, training: o.training, seed },
      { scene: this.scene, camera: this.camera, arena: this.arena, fx: this.fx, audio: this.audio, hud: this.ui.hud, input: this.input, visuals,
        events: (t, d) => this.emit(t, d) });
    this.ui.hud.show(this.match);
    this.resultsShown = false;
    this.emit('matchStart', { p1: p1.id, p2: p2.id, arena: arena.id, mode: o.mode ?? 'versus' });
    return true;
  }
  endMatch() {
    this.matchRequest=(this.matchRequest ?? 0)+1;
    if (this.match || this.finishedMatch) this.showcase.stop();
    if (this.match) { this.match.dispose(); this.match = null; }
    if (this.finishedMatch) { this.finishedMatch.dispose(); this.finishedMatch=null; }
    if (this.paused) { this.paused.dispose?.(); this.paused.el.remove(); this.paused = null; }
    this.ui.hud.hide();
  }
  pause() {
    const m = this.match;
    this.paused = this.ui.pause(m.f[0].def, m.f[1].def, [
      { label: 'Resume', act: () => { this.paused.el.remove(); this.paused = null; } },
      ...(m.opts.training ? [{ label: 'Step one frame', act: () => this.frameStep() }, { label: 'Motion library', act: () => openMotionBrowser(this) }] : []),
      { label: 'Move List', act: () => { this.overlay = this.ui.moveList([m.f[0].def, m.f[1].def], () => { this.overlay?.remove(); this.overlay = null; }); } },
      { label: 'Options', act: () => { this.overlay?.remove?.(); this.overlay = this.ui.options(this, () => { this.overlay?.remove(); this.overlay = null; }); } },
      { label: 'Restart', act: () => this.startMatch(this.lastOpts) },
      { label: 'Quit to Title', act: () => this.quit() },
    ], (it) => it.act());
  }
  cycleDummy() {
    const T = this.match?.train; if (!T) return;
    const order = ['none', 'crouch', 'block', 'jump', 'attack'];
    T.dummy = order[(order.indexOf(T.dummy) + 1) % order.length];
    T.dummyT = 0;
    this.toast('Dummy: ' + (T.dummy === 'none' ? 'stand' : T.dummy));
  }
  frameStep() {
    if (!this.match?.train) return;
    if (!this.paused) this.pause();
    this.input.poll();
    this.match.step();
  }
  quit() {
    const embedded = this.embed;
    this.emit('quit', {});
    this.endMatch();
    if (embedded?.returnTo) location.href = embedded.returnTo;
    else this.toTitle();
  }
  afterMatch() {
    const m = this.match; const w = m.winner?.def ?? null; const l = w ? m.f.find(f => f.def !== w).def : null;
    const quote = w ? m.quote ?? w.quotes[Math.floor(Math.random() * w.quotes.length)] : 'Both blades fall silent.';
    this.playInterlude();
    if (w && !m.quote) this.audio.voice(w.id, 'win', 0);
    const playerWon = m.winner?.side === 1;
    const items = [];
    if (this.embed) {
      const res = { winner: w?.id ?? null, playerWon, p1: m.f[0].def.id, p2: m.f[1].def.id };
      items.push({ label: 'Continue', act: () => this.returnToHost(res) });
      if (this.embed.allowRetry !== false && !playerWon) items.unshift({ label: 'Retry', act: () => this.startMatch(this.lastOpts) });
    } else if (this.lastOpts.mode === 'arcade') {
      if (playerWon) {
        this.arcade.stage++;
        if (this.arcade.stage >= this.arcade.road.length) items.push({ label: 'The road is walked', act: () => { this.emit('arcadeClear', { fighter: this.arcade.p1.id }); this.ending(this.arcade.p1); } });
        else items.push({ label: 'Next opponent', act: () => this.arcadeNext() });
      } else items.push({ label: 'Continue', act: () => this.arcadeNext() }, { label: 'Give up', act: () => this.toTitle() });
    } else {
      items.push({ label: 'Rematch', act: () => this.startMatch(this.lastOpts) }, { label: 'Character select', act: () => this.versusStart(this.lastOpts.cpu?.[2] ? 1 : 2, !!this.lastOpts.training) }, { label: 'Title', act: () => this.toTitle() });
    }
    this.ui.hud.hide();
    this.finishedMatch = this.match; this.match = null;
    this.screen = this.ui.results(w,l,quote,items,it=>{
      this.finishedMatch?.dispose();
      this.finishedMatch=null;
      it.act();
    });
  }
  // SS-style interstitial cards: the live 3D fighter on the left, the text card on the right
  async card(def, state, html, cls, onDone, minMs = 1200) {
    this.endMatch();
    this.screen = null;
    this.playInterlude();
    const s = this.ui.card(html, cls);
    this.showcase.start('ending'); this.showcase.clear(1); this.showcase.set(0, def, { state });
    const t0 = performance.now();
    this.screen = { nav: (m) => { if ((m.ok || m.start || m.back) && performance.now() - t0 > minMs) { this.audio.sfx('select'); this.screen = null; this.showcase.stop(); onDone(); } } };
    return s;
  }
  bossIntro(def, next) {
    this.audio.sfx('fight');
    const look = CANONICAL_COSTUME[def.id] ? { ...def, costume: CANONICAL_COSTUME[def.id] } : def;
    this.card(look, 'intro', `<div class="kicker">最後の敵 · The Final Opponent</div><h2 style="--c:${def.color}">${def.name}</h2>
      <div class="sub">${def.title} · ${def.clan}</div><blockquote>${def.quotes?.[0] ?? ''}</blockquote><div class="hint">Press a slash button</div>`, 'boss', next);
    this.audio.voice(def.id, 'intro', 0);
  }
  ending(def) {
    const q = def.quotes ?? [];
    this.card(def, 'win', `<div class="kicker">終 · The Road of Blades is walked</div><h2 style="--c:${def.color}">${def.name}</h2>
      <div class="sub">${def.title}</div>${q.map(x => `<p>“${x}”</p>`).join('')}<div class="fin">— fin —</div><div class="hint">Press a slash button</div>`, 'ending', () => this.toTitle(), 2500);
    this.audio.voice(def.id, 'win', 0);
  }
  returnToHost(res) {
    this.emit('return', res);
    const r = this.embed?.returnTo;
    if (r) {
      const u = new URL(r, location.href);
      u.searchParams.set('showdown_winner', res.winner ?? ''); u.searchParams.set('showdown_player_won', res.playerWon ? '1' : '0');
      location.href = u.toString();
    } else if (this.embed?.onReturn) this.embed.onReturn(res);
    else this.toTitle();
  }
}

// ------------------------------------------------------------------ boot + integration API
const app = new App();
window.RokuganShowdown = {
  version: VERSION,
  roster: ROSTER.map(r => ({ id: r.id, name: r.name, clan: r.clan, weapon: r.weapon, boss: !!r.boss })),
  arenas: ARENAS.map(a => ({ id: a.id, name: a.name })),
  async outfits(id) {
    await loadOutfitCatalog();
    return outfitsFor(id).map(o=>({id:o.costume,name:o.name,item:o.item_reference}));
  },
  /** Start a match directly. opts: {p1, p2, arena, cpu:{1?,2?}, difficulty 1-4, rounds, timer, training, returnTo, onReturn, allowRetry} */
  start(opts) { app.embed = { returnTo: opts.returnTo, onReturn: opts.onReturn, allowRetry: opts.allowRetry }; return app.startMatch({ mode: 'embed', cpu: { 2: true }, ...opts }); },
  on: (ev, cb) => app.on(ev, cb), off: (ev, cb) => app.off(ev, cb),
  quit: () => app.quit(),
  title: () => app.toTitle(),
  get app() { return app; },
};
// postMessage control from a host page: {target:'rokugan-showdown', cmd:'start', opts:{...}}
addEventListener('message', (e) => {
  const d = e.data; if (!d || d.target !== 'rokugan-showdown') return;
  if (d.cmd === 'start') window.RokuganShowdown.start(d.opts || {});
  if (d.cmd === 'quit') app.quit();
});
// URL parameters: ?p1=natsuko&p2=akuro&arena=kaiu_wall&cpu=2&difficulty=3&rounds=2&return=../game/index.html
const q = new URLSearchParams(location.search);
if (q.get('seed') !== null && q.get('seed') !== '' && Number.isFinite(+q.get('seed'))) app.seed = (+q.get('seed') >>> 0);   // seeded session: every mode derives from it (ADR-007)
if (q.get('p1') && q.get('p2')) {
  const cpu = {}; for (const s of (q.get('cpu') ?? '2').split(',')) if (s) cpu[s] = true;
  window.RokuganShowdown.start({ p1: q.get('p1'), p2: q.get('p2'), arena: q.get('arena') || undefined, cpu,
    p1Outfit:q.get('p1Outfit') || undefined, p2Outfit:q.get('p2Outfit') || undefined,
    difficulty: +(q.get('difficulty') || 2), rounds: +(q.get('rounds') || 2), timer: +(q.get('timer') || 60), returnTo: q.get('return') || undefined,
    training: q.get('training') ? (q.get('training') === 'rage' ? 'rage' : true) : undefined,
    seed: q.get('seed') !== null && q.get('seed') !== '' && Number.isFinite(+q.get('seed')) ? (+q.get('seed') >>> 0) : undefined });
} else if (!q.has('tour')) app.toTitle();
// ?tour: the SS3-style attract tour (js/tour.js) drives the game in this page (demo.html forwards here)
if (q.has('tour')) loadWardrobe().then(() => ROSTER.every(f => hasFighterModel(f.id))
  ? import('./tour.js?v=0911')
  : app.toTitle()).catch(e => console.error('tour failed to load', e));
