// Input: keyboard + Xbox / PlayStation (DualSense, DualShock) pads via the Gamepad API "standard" mapping.
// Produces per-player raw states, then a CommandReader turns them into fighter intents (motions, buttons, dashes).

export const BUTTONS = ['A', 'B', 'C', 'D'];       // light slash, medium slash, heavy slash, kick

export const DEFAULT_KEYS = {
  1: { depthAway: ['KeyR'], depthNear: ['KeyF'], up: ['KeyW'], down: ['KeyS'], left: ['KeyA'], right: ['KeyD'],
       evade: ['KeyI'], HK: ['KeyH'], A: ['KeyJ'], B: ['KeyK'], C: ['KeyL'], D: ['Semicolon', 'KeyU'], start: ['Escape', 'Enter'] },
  2: { depthAway: ['Numpad8','KeyO'], depthNear: ['Numpad5','KeyP'], up: ['ArrowUp'], down: ['ArrowDown'], left: ['ArrowLeft'], right: ['ArrowRight'],
       evade: ['Numpad4'], HK: ['Numpad6'], A: ['Numpad1', 'Comma'], B: ['Numpad2', 'Period'], C: ['Numpad3', 'Slash'], D: ['Numpad0', 'ShiftRight'], start: ['NumpadEnter', 'Backspace'] },
};

// Standard mapping indices. Xbox: A=0 B=1 X=2 Y=3 LB=4 RB=5 LT=6 RT=7 View=8 Menu=9.
// PlayStation: Cross=0 Circle=1 Square=2 Triangle=3 L1=4 R1=5 L2=6 R2=7 Create=8 Options=9.
export const CLASSIC_PAD = { A: [2], B: [3], C: [1, 5], D: [0, 4], CD: [7], HK: [10], evade: [6], start: [9], back: [8] };
export const DEFAULT_PAD = { ...CLASSIC_PAD, C: [5], HK: [1] };

const PAD_LABELS = {
  xbox: { 0: 'A', 1: 'B', 2: 'X', 3: 'Y', 4: 'LB', 5: 'RB', 6: 'LT', 7: 'RT', 8: 'View', 9: 'Menu', 10: 'LS click' },
  ps: { 0: '✕', 1: '○', 2: '□', 3: '△', 4: 'L1', 5: 'R1', 6: 'L2', 7: 'R2', 8: 'Create', 9: 'Options', 10: 'L3' },
};

export function padFamily(id = '') {
  const s = id.toLowerCase();
  if (s.includes('054c') || s.includes('dualsense') || s.includes('dualshock') || s.includes('playstation') || s.includes('wireless controller')) return 'ps';
  return 'xbox';
}
export function padLabel(family, idx) { return (PAD_LABELS[family] || PAD_LABELS.xbox)[idx] ?? '#' + idx; }

function loadJSON(k, d) { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } }
function saveJSON(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* storage unavailable */ } }

export class Input {
  constructor() {
    this.keys = new Set();
    const keys = loadJSON('rs_keys', {});
    this.customPad = loadJSON('rs_pad', null);
    const fallback = this.customPad ? 'custom' : 'modern';
    this.applyPadPreset(loadJSON('rs_pad_preset', fallback)) || this.applyPadPreset(fallback);
    this.keymap = Object.fromEntries([1,2].map(p => [p, {...DEFAULT_KEYS[p], ...keys[p], HK: keys[p]?.HK ?? []}]));

    // Old saves may already use the new default for something else. Never steal it.
    for (const p of [1,2]) if (keys[p]?.HK == null && this.canBindHeavyKick(p, DEFAULT_KEYS[p].HK[0])) this.keymap[p].HK = [...DEFAULT_KEYS[p].HK];

    this.padOwner = loadJSON('rs_padowner', {});      // gamepad index -> player number
    this.prev = { 1: blank(), 2: blank() };
    this.cur = { 1: blank(), 2: blank() };
    this.anyPressedCb = null;
    addEventListener('keydown', (e) => {
      if (e.repeat) return;
      this.keys.add(e.code);
      if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Space'].includes(e.code)) e.preventDefault();
    });
    addEventListener('keyup', (e) => this.keys.delete(e.code));
    addEventListener('blur', () => this.keys.clear());
    addEventListener('gamepadconnected', (e) => {
      if (this.padOwner[e.gamepad.index] == null) {
        const used = new Set(Object.values(this.padOwner));
        this.padOwner[e.gamepad.index] = used.has(1) ? 2 : 1;
      }
      this.onPad?.(e.gamepad, this.padOwner[e.gamepad.index]);
    });
  }

  pads() { return [...(navigator.getGamepads?.() || [])].filter(Boolean); }
  padFor(player) { return this.pads().find(p => this.padOwner[p.index] === player); }
  assignPad(index, player) { this.padOwner[index] = player; saveJSON('rs_padowner', this.padOwner); }
  saveKeys() { saveJSON('rs_keys', this.keymap); }
  get padPresets() { return this.customPad ? ['modern','classic','custom'] : ['modern','classic']; }
  applyPadPreset(name) {
    if (!this.padPresets.includes(name)) return false;
    this.padPreset = name;
    if (name === 'custom') {
      // Partial saves predate Modern. Fill omitted actions from Classic, never stealing L3.
      this.padmap = structuredClone({...CLASSIC_PAD, ...this.customPad, HK: this.customPad.HK ?? []});
      if (this.customPad.HK == null && this.canBindHeavyKick('pad',10)) this.padmap.HK = [10];
    } else this.padmap = structuredClone(name === 'modern' ? DEFAULT_PAD : CLASSIC_PAD);
    return true;
  }
  setPadPreset(name) {
    if (!this.applyPadPreset(name)) return false;
    saveJSON('rs_pad_preset', name); return true;
  }
  savePad() {
    this.customPad = structuredClone(this.padmap); this.padPreset = 'custom';
    saveJSON('rs_pad', this.customPad); saveJSON('rs_pad_preset','custom');
  }

  canBindHeavyKick(slot, code) {
    const taken = (map, skipHK) => Object.entries(map).some(([action, codes]) =>
      !(skipHK && action === 'HK') && codes.includes(code));
    if (slot === 'pad') {
      // R3 changes costume; 12–15 are the D-pad, 16 is the system button.
      return Number.isInteger(code) && code >= 0 && !(code >= 11 && code <= 16) && !taken(this.padmap, true);
    }
    return [1,2].includes(slot) && typeof code === 'string' && !['KeyQ','BracketRight'].includes(code) &&
      ![1,2].some(p => taken(this.keymap[p], p === slot));
  }
  // On a standard pad every button is occupied. Offer an explicit swap with a secondary
  // slash/kick alias, never its primary face button or a menu/direction/trigger binding.
  heavyKickSwap(code) {
    const [old] = this.padmap.HK;
    if ((old != null && !this.canBindHeavyKick('pad', old)) || !Number.isInteger(code) || (code >= 11 && code <= 16)) return null;
    const owners = Object.keys(this.padmap).filter(k => this.padmap[k].includes(code));
    const [k] = owners;
    return owners.length === 1 && ['C','D'].includes(k) && this.padmap[k].indexOf(code) > 0 ? k : null;
  }
  bindHeavyKick(slot, code) {
    if (!this.canBindHeavyKick(slot, code)) {
      const swap = slot === 'pad' && this.heavyKickSwap(code);
      if (!swap) return false;
      this.padmap[swap] = this.padmap[swap].flatMap(i => i === code ? this.padmap.HK.slice(0,1) : [i]);
    }
    if (slot === 'pad') { this.padmap.HK = [code]; this.savePad(); }
    else { this.keymap[slot].HK = [code]; this.saveKeys(); }
    return true;
  }

  poll() {
    for (const p of [1, 2]) {
      this.prev[p] = this.cur[p];
      const s = blank();
      const km = this.keymap[p];
      const k = (name) => (km[name] ?? DEFAULT_KEYS[p][name] ?? []).some(c => this.keys.has(c));
      s.depth = Number(k('depthNear')) - Number(k('depthAway'));
      s.up = k('up'); s.down = k('down'); s.left = k('left'); s.right = k('right');
      for (const b of BUTTONS) s[b] = k(b);
      s.HK = k('HK'); s.evade = k('evade'); s.start = k('start');
      s.costume = this.keys.has(p===1?'KeyQ':'BracketRight');
      for (const pad of this.pads()) {
        if (this.padOwner[pad.index] !== p) continue;
        const ax = pad.axes, bt = pad.buttons;
        if (!s.depth && Math.abs(ax[3] ?? 0) > .22) s.depth = Math.sign(ax[3]) * (Math.min(1, Math.abs(ax[3])) - .22) / .78;
        const pr = (i) => !!bt[i]?.pressed;
        s.up ||= ax[1] < -0.5 || pr(12); s.down ||= ax[1] > 0.5 || pr(13);
        s.left ||= ax[0] < -0.5 || pr(14); s.right ||= ax[0] > 0.5 || pr(15);
        for (const b of BUTTONS) s[b] ||= (this.padmap[b] || []).some(pr);
        if ((this.padmap.CD || []).some(pr)) { s.C = true; s.D = true; }
        s.HK ||= this.padmap.HK.some(pr);
        s.evade ||= (this.padmap.evade ?? DEFAULT_PAD.evade).some(pr);
        s.start ||= (this.padmap.start || []).some(pr);
        s.back ||= (this.padmap.back || []).some(pr);
        s.costume ||= pr(11);
        s.padFamily = padFamily(pad.id);
      }
      s.hkPressed = s.HK && !this.prev[p].HK; // also carried by raw snapshots for legacy four-button readers
      this.cur[p] = s;
    }
  }
  pressed(p, name) { return this.cur[p][name] && !this.prev[p][name]; }
  held(p, name) { return this.cur[p][name]; }
  // menu navigation from either player
  menu() {
    const r = { up: false, down: false, left: false, right: false, ok: false, back: false, start: false, costume: false };
    for (const p of [1, 2]) {
      r.up ||= this.pressed(p, 'up'); r.down ||= this.pressed(p, 'down');
      r.left ||= this.pressed(p, 'left'); r.right ||= this.pressed(p, 'right');
      r.ok ||= this.pressed(p, 'A') || this.pressed(p, 'C');
      r.back ||= this.pressed(p, 'B') || this.pressed(p, 'back');
      r.start ||= this.pressed(p, 'start');
      r.costume ||= this.pressed(p,'costume');
    }
    return r;
  }
  menuFor(p) {
    return { up: this.pressed(p, 'up'), down: this.pressed(p, 'down'), left: this.pressed(p, 'left'), right: this.pressed(p, 'right'),
      ok: this.pressed(p, 'A') || this.pressed(p, 'C'), back: this.pressed(p, 'B') || this.pressed(p, 'back'), start: this.pressed(p, 'start'),
      costume:this.pressed(p,'costume'),
      palette: this.pressed(p, 'A') ? 0 : this.pressed(p, 'C') ? 1 : this.pressed(p, 'D') ? 2 : this.pressed(p, 'start') ? 3 : -1 };
  }
  rumble(p, strength = 0.6, ms = 120) {
    const pad = this.padFor(p);
    try { pad?.vibrationActuator?.playEffect?.('dual-rumble', { duration: ms, strongMagnitude: strength, weakMagnitude: strength * 0.6 }); } catch { /* unsupported */ }
  }
}
function blank() { return { up: false, down: false, left: false, right: false, A: false, B: false, C: false, D: false, HK: false, evade: false, start: false, back: false }; }

// --------------------------------------------------------------- command reader (motions, buffer, dashes)
// lenient motions: a diagonal can start or end a quarter circle (1236, 2369), the down-down may be made from the
// down diagonals, and the dragon punch accepts the 6-2-3 and 6-1-3 slips
const MOTIONS = [
  ['623', [[6], [2, 1], [3, 6]]],
  ['236', [[2, 1], [3], [6, 9]]],
  ['214', [[2, 3], [1], [4, 7]]],
  ['22', [[2, 1, 3], [5, 4, 6, 8, 7, 9], [2, 1, 3]]],
];
export class CommandReader {
  constructor() { this.hist = []; this.frame = 0; this.lastDir = 5; this.tap = { 6: -99, 4: -99 }; this.prevDirX = 0; }
  // raw: held state; facing: 1 (right) or -1. Returns an intent.
  read(raw, pressed, facing) {
    this.frame++;
    const fx = (raw.right ? 1 : 0) - (raw.left ? 1 : 0);
    const x = fx * facing;
    const y = raw.up ? 1 : raw.down ? -1 : 0;
    const dir = 5 + x + y * 3;            // numpad notation relative to facing
    if (dir !== this.lastDir) { this.hist.push([dir, this.frame]); if (this.hist.length > 32) this.hist.shift(); this.lastDir = dir; }
    const it = { x, evade: !!pressed.evade, depth: raw.depth ?? 0, up: y > 0, down: y < 0, dir, btn: null, strength: 0, motion: null, dash: 0, superReq: false };
    // dashes: 6 5 6 / 4 5 4 within 14 frames
    if (x !== 0 && this.prevDirX !== x) {
      const k = x > 0 ? 6 : 4;
      if (this.frame - this.tap[k] < 14 && y === 0) it.dash = x;
      this.tap[k] = this.frame;
    }
    this.prevDirX = x;
    // A taunt requires two fresh attack edges on a neutral stick, not a held-button shortcut.
    if (pressed.A && pressed.B && !raw.left && !raw.right && !y && !it.depth &&
        !raw.C && !raw.D && !raw.HK && !it.evade) {
      it.taunt = true;
      return it;
    }
    const pr = BUTTONS.filter(b => pressed[b]);
    if (pr.length) {
      if ((pressed.C && raw.D) || (pressed.D && raw.C)) it.superReq = true;
      const b = pr.includes('C') ? 'C' : pr.includes('B') ? 'B' : pr.includes('A') ? 'A' : 'D';
      it.btn = b; it.strength = { A: 0, B: 1, C: 2, D: 1 }[b];
      it.motion = this.match(24);
    } else if (pressed.HK ?? raw.hkPressed) {
      // A normal only: no slash strength and no consumption of stored motions.
      it.btn = 'HK';
    }
    return it;
  }
  match(win) {
    const recent = this.hist.filter(([, f]) => this.frame - f <= win).map(([d]) => d);
    for (const [name, steps] of MOTIONS) {
      let i = 0;
      for (const d of recent) if (steps[i].includes(d) && ++i === steps.length) break;
      if (i === steps.length) { this.hist.length = 0; return name; }
    }
    return null;
  }
}
