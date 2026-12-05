// Audio: recorded effects (assets/sfx, tools/gen_sfx.py), fighter voices
// (assets/voice/<lang>/<id>, tools/gen_voices.py; Japanese or English, chosen in the options) and per-arena music.
const SWINGS = { edge: 'bladeSwing', spear: 'spearSwing', wood: 'staffSwing', club: 'clubSwing', body: 'unarmedSwing' };
const IMPACTS = { spear: 'spearHit', wood: 'woodHit', club: 'clubHit', arrow: 'arrowHit', element: 'impactDust' };
const RELEASES = {
  arrow: 'bowRelease', spear: 'spearSwing', tanto: 'bladeSwing', shuriken: 'shurikenThrow',
  fire: 'fireball', void: 'voidRush', wave: 'waterRush', tide: 'waterRush', blood: 'waterRush',
  raven: 'wingRush', coin: 'coinFlip', notes: 'songCast', crescent: 'bladeHeavy',
  quake: 'impactDust', pouch: 'looseThrow', net: 'looseThrow', powder: 'looseThrow',
};
const FALLBACKS = {
  bladeSwing: 'whoosh', bladeHeavy: 'whooshHeavy', spearSwing: 'whoosh', staffSwing: 'whoosh',
  clubSwing: 'whooshHeavy', unarmedSwing: 'whoosh', drawSteel: 'whoosh', spearHit: 'hit',
  woodHit: 'punch', clubHit: 'slam', bodyHeavy: 'punch', woodGuard: 'blockSoft', armorHit: 'block',
  bowRelease: 'throw', arrowHit: 'hit', shurikenThrow: 'throw', looseThrow: 'throw', waterRush: 'throw',
  dragonBreath: 'fireball', impactDust: 'slam', land: 'blockSoft',
  wingRush: 'throw', voidRush: 'whooshHeavy', coinFlip: 'pickup', weaponDrop: 'woodHit',
};
const FIXED_PITCH = new Set(['fight', 'ko', 'taiko', 'select', 'fighterSelect', 'superFlash', 'songCast']);

export function attackMaterial(fighter, move, projectile) {
  if (projectile) {
    if (projectile.kind === 'arrow') return 'arrow';
    if (projectile.kind === 'spear') return 'spear';
    if (['tanto','shuriken','crescent'].includes(projectile.kind)) return 'edge';
    if (['coin','net','pouch','powder'].includes(projectile.kind)) return 'body';
    return 'element';
  }
  if (move.breath) return 'element';
  if (move.kick || move.guard === 'throw' || /kick/i.test(move.name) || fighter.disarmed || fighter.def.weapon === 'fists') return 'body';
  if (fighter.def.weapon === 'yari') return 'spear';
  if (fighter.def.weapon === 'tetsubo') return 'club';
  if (fighter.def.weapon === 'bo' || fighter.def.weapon === 'yumi') return 'wood';
  return 'edge';
}

export function swingSound(fighter, move) {
  const material = attackMaterial(fighter, move);
  return material === 'edge' && (move.heavy || move.super) ? 'bladeHeavy' : SWINGS[material];
}

export function impactSound(material, heavy, armored) {
  if (armored && material !== 'element') return 'armorHit';
  if (material === 'edge') return heavy ? 'hitHeavy' : 'hit';
  if (material === 'body') return heavy ? 'bodyHeavy' : 'punch';
  return IMPACTS[material];
}

export function guardSound(material, defender) {
  if (material === 'body' || defender.disarmed || defender.def.weapon === 'fists') return 'blockSoft';
  if (material === 'element') return 'impactDust';
  if (material === 'wood' || defender.def.weapon === 'bo' || defender.def.weapon === 'yumi') return 'woodGuard';
  return 'block';
}

export const releaseSound = kind => RELEASES[kind] ?? 'throw';

export class Audio {
  constructor({ voiceLang } = {}) {
    this.ctx = null; this.music = null; this.musicVol = 0.55; this.sfxVol = 0.8; this.voiceVol = 0.9; this.pending = [];
    this.voiceLang = 'ja'; this.bufs = {}; this.voices = {}; this.lastVoice = {};
    try {
      const s = JSON.parse(localStorage.getItem('rs_audio'));
      if (s) { this.musicVol = s.m; this.sfxVol = s.s; this.voiceVol = s.v ?? 0.9; this.voiceLang = s.lang ?? 'ja'; }
    } catch { /* none */ }
    if (voiceLang === 'en' || voiceLang === 'ja') this.voiceLang = voiceLang;
    const unlock = event => {
      if (!event.isTrusted) return;
      if (event.type === 'keydown' && ['Escape', 'Alt', 'Control', 'Meta', 'Shift'].includes(event.key)) return;
      this.enable().catch(() => { /* try again on the next gesture */ });
    };
    this.clearUnlock = () => {
      removeEventListener('click', unlock);
      removeEventListener('keydown', unlock);
    };
    addEventListener('click', unlock);
    addEventListener('keydown', unlock);
  }

  async enable() {
    this.init();
    const resumed = this.ctx.state === 'running' ? undefined : this.ctx.resume();
    // Request both kinds of playback while the browser still has the user gesture.
    if (this.music?.paused) this.music.play().catch(() => { /* track can be retried */ });
    await resumed;
    this.clearUnlock();
  }
  init() {
    if (this.ctx) return;
    this.ctx = new (window.AudioContext || window.webkitAudioContext)();
    // one bus compressor: a burst of hits, a voice and a super never clip, and quiet takes still carry
    this.comp = this.ctx.createDynamicsCompressor();
    this.comp.threshold.value = -14; this.comp.knee.value = 10; this.comp.ratio.value = 4; this.comp.attack.value = 0.003; this.comp.release.value = 0.18;
    this.comp.connect(this.ctx.destination);
    this.master = this.ctx.createGain(); this.master.gain.value = this.sfxVol; this.master.connect(this.comp);
    this.voiceBus = this.ctx.createGain(); this.voiceBus.gain.value = this.voiceVol; this.voiceBus.connect(this.comp);
    this.lockInReady = this.loadBuf('assets/sfx/fighterSelect_0.ogg').then(buf => {
      if (buf) this.bufs.fighterSelect = [buf];
      return buf;
    });
    this.effectsReady = Promise.all([this.lockInReady, this.loadSfx()]);
    for (const id of this.pendingVoices ?? []) this.loadVoices(id);
    this.pendingVoices = [];
  }
  async loadBuf(url) {
    try { return await this.ctx.decodeAudioData(await (await fetch(url)).arrayBuffer()); } catch { return null; }
  }
  async loadSfx() {
    let meta = {};
    try { meta = await (await fetch('assets/sfx/sfx.json')).json(); } catch { return; }
    await Promise.all(Object.entries(meta).filter(([name]) => name !== 'fighterSelect').map(async ([name, n]) => {
      const takes = (await Promise.all(Array.from({ length: n }, (_, k) => this.loadBuf(`assets/sfx/${name}_${k}.ogg`)))).filter(Boolean);
      if (takes.length) this.bufs[name] = takes;
    }));
  }
  play(buf, t, gain = 1, rate = 1, bus = this.master, pan = 0) {
    const c = this.ctx, src = c.createBufferSource(); src.buffer = buf; src.playbackRate.value = rate;
    const g = c.createGain(); g.gain.value = gain;
    let node = src.connect(g);
    if (pan && c.createStereoPanner) { const p = c.createStereoPanner(); p.pan.value = pan; node = node.connect(p); }
    node.connect(bus); src.start(t);
    return src;
  }
  // ---- voices: a fighter's line in the chosen language (one voice per fighter at a time)
  async loadVoices(id) {
    const lang = this.voiceLang; const key = `${lang}/${id}`;
    if (lang === 'off' || this.voices[key]) return;
    if (!this.ctx) { this.pendingVoices = [...(this.pendingVoices ?? []), id]; return; }   // after the audio unlock
    this.voices[key] = {};
    let meta;
    try { meta = await (await fetch(`assets/voice/${lang}/${id}/voice.json`)).json(); } catch { return; }
    if (!this.ctx) return;
    for (const [line, n] of Object.entries(meta)) {
      const takes = await Promise.all(Array.from({ length: n }, (_, k) => this.loadBuf(`assets/voice/${lang}/${id}/${line}_${k}.ogg`)));
      // A missing scripted take must stay silent rather than take its neighbor's identity.
      this.voices[key][line] = line === 'intro' || line === 'win' ? takes : takes.filter(Boolean);
    }
  }
  voice(id, line, side = 0, chance = 1, index) {
    if (!this.ctx || this.voiceLang === 'off' || Math.random() > chance) return;
    const set = this.voices[`${this.voiceLang}/${id}`]?.[line];
    if (!set?.length) return;
    const now = this.ctx.currentTime;
    const prev = this.lastVoice[id];
    if (prev && now < prev.end - 0.05 && line !== 'ko' && line !== 'super') return;   // let the current line finish
    if (prev && (line === 'ko' || line === 'super')) try { prev.src.stop(); } catch { /* done */ }
    // A scripted win index identifies the HUD quote. Rensei's only Japanese
    // recording (win_0, “One cut…”) translates quote 1, not quote 0.
    if (line === 'win' && this.voiceLang === 'ja' && id === 'rensei' && index !== undefined) {
      if (index !== 1) return;
      index = 0;
    }
    const buf = set[index ?? Math.floor(Math.random() * set.length)];
    if (!buf) return;
    const src = this.play(buf, now, 1, 1, this.voiceBus, side === 1 ? -0.25 : side === 2 ? 0.25 : 0);
    this.lastVoice[id] = { src, end: now + buf.duration };
    return buf.duration;
  }
  setVoiceLang(lang) {
    const had = Object.keys(this.voices).map(k => k.split('/')[1]);
    this.voiceLang = lang; this.save();
    for (const id of new Set(had)) this.loadVoices(id);
  }
  save() { try { localStorage.setItem('rs_audio', JSON.stringify({ m: this.musicVol, s: this.sfxVol, v: this.voiceVol, lang: this.voiceLang })); } catch { /* none */ } }
  setVolumes(m, s, v) { this.musicVol = m; this.sfxVol = s; if (v != null) this.voiceVol = v; if (this.master) this.master.gain.value = this.sfxVol; if (this.music) this.music.volume = this.musicVol; if (this.voiceBus) this.voiceBus.gain.value = this.voiceVol; this.save(); }

  playMusic(key) {
    if (this.music?.dataset.key === key) return;
    clearInterval(this.duckT);
    const a = this.music ??= new window.Audio();
    a.src = `assets/music/${key}.ogg`;
    a.loop = true; a.volume = this.musicVol; a.dataset.key = key;
    if (this.ctx) a.play().catch(() => { /* replay on the first user gesture */ });
  }
  // music dips under a super flash or a KO, then eases back
  duck(level = 0.35, sec = 1.2) {
    if (!this.music) return;
    clearInterval(this.duckT);
    const a = this.music, full = this.musicVol, t0 = performance.now();
    a.volume = full * level;
    this.duckT = setInterval(() => {
      const k = (performance.now() - t0) / 1000;
      if (k < sec) return;
      const r = Math.min(1, (k - sec) / 0.6);
      a.volume = full * (level + (1 - level) * r);
      if (r >= 1) clearInterval(this.duckT);
    }, 50);
  }
  sfx(name, delayFrames = 0, gain = 1) {
    if (!this.ctx) return;
    const takes = this.bufs[name] ?? this.bufs[FALLBACKS[name]];
    if (!takes?.length) {
      if (name === 'fighterSelect') this.lockInReady?.then(buf => { if (buf) this.play(buf, this.ctx.currentTime, gain); });
      return;
    }
    const time = this.ctx.currentTime + delayFrames / 60 * 0.6;
    const rate = FIXED_PITCH.has(name) ? 1 : 1 + (Math.random() - 0.5) * 0.08;
    this.play(takes[Math.floor(Math.random() * takes.length)], time, gain, rate);
  }
}
