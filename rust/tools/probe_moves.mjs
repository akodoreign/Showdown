// probe_moves.mjs — U1-P5 vector generator for the move layer
// (startNormal / startSpecial / begin / runMove / cancelInto / isActive /
// applyBuff / swingSound).
//
//   node rust/tools/probe_moves.mjs        (run from the repo root)
//
// Imports the REAL js/fighter.js Fighter + js/roster.js and runs the P5
// scenarios, emitting one JSON object per line to
// rust/crates/sim/tests/move-vectors.jsonl. tests/move_parity.rs mirrors every
// scenario (flat-JSON reader; numbers compare by to_bits()).
//
// Token envelope: {"id":"<unique>","t":"move"|"frame"|"call"|"num"|"str"|"bool"|"null", ...}
//   move  — the constructed f.move object + the post-begin fighter fields, all
//           flattened. undefined is normalised: bools -> false, Option fields ->
//           null, f64 fields (vx/invulnTo/strength) -> 0. That mirrors the Rust
//           Move::blank defaults exactly (fighter.rs Move::blank).
//   frame — one runMove tick: f (1-based frame) + the fighter state the tick
//           leaves behind.
//   call  — one game-side effect the tick fired (sfx/voice/aura/popup/notes/
//           healNumbers/quake/shake/breath/superFlash/spawnProjectile/
//           spawnPillar/teleportBehind), with pipe-joined args.
//
// num()/str()/bool()/null tokens are the proven scalar pattern (one value per
// line) for simple scenario checks; move/frame/call are the compact JSON forms
// for the ~50-field move objects and the per-frame execution traffic.
//
// -0 guard: JSON.stringify(-0) === "0" would silently drop the sign the Rust
// gate compares by to_bits(). emit() rejects -0 / non-finite in every numeric
// field. (No move field is -0 in practice — slow's -0 is consumed by the
// startup addition — but the guard keeps it that way.)
//
// Regenerate after ANY change to js/fighter.js, js/roster.js, js/audio.js,
// js/evasion.js or js/body-scale.js.
import { writeFileSync } from 'node:fs';

const localStorageStub = { getItem: () => null, setItem() {} };
Object.defineProperty(globalThis, 'localStorage', { value: localStorageStub, configurable: true });
globalThis.addEventListener = () => {};

const { Fighter } = await import('../../js/fighter.js');
const { BY_ID } = await import('../../js/roster.js');

const out = [];
const lines = [];
const flush = (obj) => lines.push(JSON.stringify(obj));

// --- scalar tokens (proven pattern) -----------------------------------------
const num = (id, v) => {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`probe_moves: non-finite ${id} = ${v}`);
  if (Object.is(v, -0)) throw new Error(`probe_moves: negative zero at ${id}`);
  flush({ id, t: 'num', v });
};
const str = (id, v) => flush({ id, t: 'str', v: String(v) });
const bool = (id, v) => flush({ id, t: 'bool', v: !!v });
const nul = (id) => flush({ id, t: 'null' });

// --- JSON move/frame/call tokens --------------------------------------------
function chkNum(id, v) {
  if (v === null || v === undefined) return null;
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`probe_moves: non-finite ${id} = ${v}`);
  if (Object.is(v, -0)) throw new Error(`probe_moves: negative zero at ${id}`);
  return v;
}

// The full recording game mock. P5 construction touches audio.voice +
// superFlash; execution touches every sink below. Calls are recorded so the
// vectors pin the effect traffic itself (the Rust gate's RecordingHooks
// records the same, in the same order).
const calls = [];
const rec = (name, ...args) => calls.push({ name, args });
const game = {
  fx: {
    dust: (x, y, dir, z) => rec('dust', x, y, dir, z),
    aura: (f, color, frames) => rec('aura', f?.side, color, frames),
    notes: (f) => rec('notes', f?.side),
    healNumbers: (f, n) => rec('healNumbers', f?.side, n),
    quake: (x, color, z) => rec('quake', x, color, z),
    breath: (f, b) => rec('breath', f?.side, b?.range, b?.color, !!b?.dragon),
  },
  audio: {
    // Defaults mirror audio.js:189 (`sfx(name, delayFrames = 0, gain = 1)`) —
    // fighter.js:380 calls sfx(name) with one arg; the mock must record the
    // EFFECTIVE call the real audio.js would make (Rust normalises the same
    // way: hooks.sfx(name, 0.0, 1.0)).
    sfx: (name, delay = 0, vol = 1) => rec('sfx', name, delay, vol),
    // Defaults mirror audio.js:139 (`voice(id, line, side = 0, chance = 1, …)`)
    // — fighter.js:347 calls voice with three args for specials; the Rust port
    // normalises chance to 1.0 (fighter.rs:1475), so the mock must too.
    voice: (id, line, side = 0, chance = 1) => rec('voice', id, line, side, chance),
    duck: () => {},
  },
  // Top-level game sinks (verified against every this.game.* call site in
  // fighter.js). P5 records that they were invoked with the right owner; their
  // effects (projectiles, pillars, grabs) are P8/P9 and are NOT modelled here.
  popup: (f, text, color) => rec('popup', f?.side, text, color),
  superFlash: (f, sp) => rec('superFlash', f?.side, sp?.id),
  shake: (mag) => rec('shake', mag),
  spawnProjectile: (f, proj, s, isSuper, returnWeapon) =>
    rec('spawnProjectile', f?.side, proj?.kind, s, !!isSuper, !!returnWeapon),
  spawnPillar: (f, sp) => rec('spawnPillar', f?.side, sp?.id),
  teleportBehind: (f) => rec('teleportBehind', f?.side),
  tryGrab: (f, sp) => rec('tryGrab', f?.side, sp?.id),
  shout: (f, sp) => rec('shout', f?.side, sp?.id),
  onPickup: () => {},
  time: 0,
};

const it = (o = {}) => ({ x: 0, up: false, down: false, btn: null, motion: null, strength: 1, dash: 0, superReq: false, ...o });
const mkFighter = (id, side = 1) => new Fighter(BY_ID[id], side, game);

// --- the move encoder --------------------------------------------------------
// Flattens a constructed f.move into the JSON token, plus the post-begin
// fighter fields. Normalisation matches Move::blank (see header).
function emitMove(id, f, kind) {
  const m = f.move;
  const o = { id, t: 'move', kind };
  const put = (k, v) => { o[k] = v; };
  // identity / flags
  put('name', m.name);
  put('normal', !!m.normal);
  put('special', !!m.special);
  put('super', !!m.super);
  put('type', m.type ?? null);
  put('defId', m.def ? m.def.id : null);
  // timing / damage
  put('startup', chkNum(id + '.startup', m.startup));
  put('active', chkNum(id + '.active', m.active));
  put('recovery', chkNum(id + '.recovery', m.recovery));
  put('total', chkNum(id + '.total', m.total));
  put('dmg', chkNum(id + '.dmg', m.dmg));
  put('hits', chkNum(id + '.hits', m.hits));
  put('stop', chkNum(id + '.stop', m.stop));
  put('guard', m.guard);
  // geometry
  put('reach0', chkNum(id + '.reach0', m.reach[0]));
  put('reach1', chkNum(id + '.reach1', m.reach[1]));
  put('y0', chkNum(id + '.y0', m.y[0]));
  put('y1', chkNum(id + '.y1', m.y[1]));
  put('depthArc', chkNum(id + '.depthArc', m.depthArc ?? null));
  put('hitInterval', chkNum(id + '.hitInterval', m.hitInterval ?? null));
  // frame data (Option on throw)
  put('hs', chkNum(id + '.hs', m.hs ?? null));
  put('bs', chkNum(id + '.bs', m.bs ?? null));
  put('push', chkNum(id + '.push', m.push ?? null));
  // flags
  for (const k of ['kick', 'heavy', 'crouch', 'knock', 'air', 'chip', 'armor', 'guardBreak', 'through', 'floaty', 'launch', 'unblockable']) {
    put(k, !!m[k]);
  }
  // specials-only numerics (undefined -> 0 to mirror blank)
  put('strength', chkNum(id + '.strength', m.strength ?? 0));
  put('invulnTo', chkNum(id + '.invulnTo', m.invulnTo ?? 0));
  put('vx', chkNum(id + '.vx', m.vx ?? 0));
  put('usedFocus', chkNum(id + '.usedFocus', m.usedFocus ?? null));
  // rise / leap / breath / counter sub-objects
  put('riseVy', chkNum(id + '.riseVy', m.rise ? m.rise.vy : null));
  put('riseVx', chkNum(id + '.riseVx', m.rise ? m.rise.vx : null));
  put('leapDist', chkNum(id + '.leapDist', m.leap ? m.leap.dist : null));
  put('breathRange', chkNum(id + '.breathRange', m.breath ? m.breath.range : null));
  put('breathColor', m.breath ? (m.breath.color ?? null) : null);
  put('breathDragon', m.breath ? !!m.breath.dragon : false);
  put('counter0', chkNum(id + '.counter0', m.counter ? m.counter[0] : null));
  put('counter1', chkNum(id + '.counter1', m.counter ? m.counter[1] : null));
  put('counterDmg', chkNum(id + '.counterDmg', m.counterDmg ?? null));
  put('counterAnim', m.counterAnim ?? null);
  // effect: presence only (the payload is gated by data_parity)
  put('effectPresent', !!m.effect);
  // hooks: sorted frame keys + count (variants are proven by the exec group)
  const hookKeys = Object.keys(m.hooks || {}).map(Number).sort((a, b) => a - b);
  put('hookFrames', hookKeys.join(','));
  put('hookCount', hookKeys.length);
  // contact: which closure (grab/shout), proven by name
  put('contactType', typeof m.contact === 'function' ? (m.type === 'grab' ? 'tryGrab' : 'shout') : null);
  // post-begin fighter state that begin()/startSpecial() writes
  put('st_state', f.state);
  put('st_mf', chkNum(id + '.st_mf', f.mf));
  put('st_sf', chkNum(id + '.st_sf', f.sf));
  put('st_vx', chkNum(id + '.st_vx', f.vx));
  put('st_hitCount', chkNum(id + '.st_hitCount', f.hitCount));
  put('st_lastHitF', chkNum(id + '.st_lastHitF', f.lastHitF));
  put('st_hitDone', !!f.hitDone);
  put('st_hitDoneFrame', chkNum(id + '.st_hitDoneFrame', f.hitDoneFrame));
  put('st_afterimage', chkNum(id + '.st_afterimage', f.afterimage));
  put('st_rage', chkNum(id + '.st_rage', f.rage));
  put('st_rageT', chkNum(id + '.st_rageT', f.rageT));
  put('st_focus', chkNum(id + '.st_focus', f.focus));
  flush(o);
}

// ============================================================================
// GROUP 1 — startNormal construction across weapon states.
// Speeds covered: fists -1 (js_round landmine), katana 0, yari 1, nodachi 2,
// tetsubo 3. Disarmed states exercise the :262 kick branch + :265 throw->4 +
// :266 unarmed penalty.
// ============================================================================
const NORMAL_NAMES = [
  'light', 'medium', 'heavy', 'kick', 'heavyKick', 'trackingStrike', 'sweep',
  'risingMid', 'crLight', 'crMedium', 'crHeavy', 'crKick', 'jLight', 'jHeavy',
  'jKick', 'throw',
];
const NORMAL_STATES = [
  { id: 'natsuko', disarmed: false, label: 'nat' },      // yari, speed 1
  { id: 'natsuko', disarmed: true, label: 'natDis' },    // yari, disarmed
  { id: 'yosai', disarmed: false, label: 'yos' },        // fists, speed -1
  { id: 'yosai', disarmed: true, label: 'yosDis' },      // fists, disarmed
  { id: 'rensei', disarmed: false, label: 'ren' },       // katana, speed 0
  { id: 'katsuo', disarmed: false, label: 'kat' },       // nodachi, speed 2
  { id: 'sachiko', disarmed: false, label: 'sac' },      // tetsubo, speed 3
];
for (const ws of NORMAL_STATES) {
  for (const name of NORMAL_NAMES) {
    const f = mkFighter(ws.id);
    f.state = 'idle';
    f.disarmed = ws.disarmed;
    f.startNormal(name, 1);
    emitMove(`mv.${ws.label}.${name}`, f, 'normal');
  }
}
// Air-attack damage multiplier (fighter.js:156 — B button => 1.25).
{
  const f = mkFighter('natsuko'); f.state = 'jump'; f.startNormal('jLight', 1.25);
  emitMove('mv.air.jLight125', f, 'normal');
  const g = mkFighter('natsuko'); g.state = 'jump'; g.startNormal('jHeavy', 1);
  emitMove('mv.air.jHeavy100', g, 'normal');
}

// ============================================================================
// GROUP 2 — startSpecial construction: every roster special + super, fresh
// fighter (focus = 0, so the usesFocus boost path is exercised separately).
// ============================================================================
const FIGHTER_IDS = Object.keys(BY_ID);
for (const fid of FIGHTER_IDS) {
  const def = BY_ID[fid];
  def.specials.forEach((sp, i) => {
    const f = mkFighter(fid); f.state = 'idle';
    f.startSpecial(sp, 1, false);
    emitMove(`mv.sp.${fid}.${i}`, f, 'special');
  });
  if (def.super) {
    const f = mkFighter(fid); f.state = 'idle';
    f.rage = 50; f.rageT = 3;   // super resets rage — the token pins it to 0
    f.startSpecial(def.super, 2, true);
    emitMove(`mv.super.${fid}`, f, 'special');
  }
}

// --- focus spend (usesFocus specials with focus > 0) ------------------------
// dmg *= 1 + 0.35*focus; usedFocus = focus; focus -> 0.
for (const fid of FIGHTER_IDS) {
  const def = BY_ID[fid];
  def.specials.forEach((sp, i) => {
    if (!sp.usesFocus) return;
    const f = mkFighter(fid); f.state = 'idle'; f.focus = 2;
    f.startSpecial(sp, 1, false);
    emitMove(`mv.focus.${fid}.${i}`, f, 'special');
    num(`mv.focus.${fid}.${i}.focusAfter`, f.focus);
  });
}

// ============================================================================
// GROUP 3 — cancelInto accept/bail matrix.
// ============================================================================
{
  // Build a fighter mid-light-slash with the move connected (hitCount > 0) and
  // mf inside the cancel window (startup+active+8 = 5+3+8 = 16).
  const midLight = (id = 'natsuko') => {
    const f = mkFighter(id); f.state = 'attack';
    f.startNormal('light', 1);
    f.hitCount = 1; f.mf = 6;
    return f;
  };
  // accept (direct): it.motion present -> want = it; 236/S matches spearthrow.
  {
    const f = midLight();
    const res = f.cancelInto(it({ motion: '236', btn: 'S' }));
    bool('cancel.direct', res);
    emitMove('cancel.direct.move', f, 'special');
  }
  // accept (buffered): empty intent -> want = this.buffer; buffer is cleared.
  {
    const f = midLight();
    f.buffer = it({ motion: '236', btn: 'S', t: 5 });
    const res = f.cancelInto(it());
    bool('cancel.buffered', res);
    emitMove('cancel.buffered.move', f, 'special');
    nul('cancel.buffered.cleared', f.buffer);
  }
  // bail: no motion, no superReq, empty buffer -> want null -> false.
  {
    const f = midLight();
    bool('cancel.noMotion', f.cancelInto(it()));
  }
  // bail: HK button is excluded even with a matching motion.
  {
    const f = midLight();
    bool('cancel.hk', f.cancelInto(it({ motion: '236', btn: 'HK' })));
  }
  // bail: hitCount === 0 (the slash never connected).
  {
    const f = midLight(); f.hitCount = 0;
    bool('cancel.noHit', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: mf past startup+active+8.
  {
    const f = midLight(); f.mf = 99;
    bool('cancel.tooLate', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: heavy move (m.heavy).
  {
    const f = mkFighter('natsuko'); f.state = 'attack'; f.startNormal('heavy', 1);
    f.hitCount = 1; f.mf = 6;
    bool('cancel.heavy', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: throw move.
  {
    const f = mkFighter('natsuko'); f.state = 'attack'; f.startNormal('throw', 1);
    f.hitCount = 1; f.mf = 6;
    bool('cancel.throw', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: disarmed.
  {
    const f = midLight(); f.disarmed = true;
    bool('cancel.disarmed', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: blind buff blocks motion cancels.
  {
    const f = midLight(); f.buffs.blind = { t: 5, mag: 1 };
    bool('cancel.blind', f.cancelInto(it({ motion: '236', btn: 'S' })));
  }
  // bail: motion that matches no special (input '999').
  {
    const f = midLight();
    bool('cancel.noMatch', f.cancelInto(it({ motion: '999', btn: 'S' })));
  }
  // super cancel: raging (rageT > 0) + superReq + def.super -> the super.
  {
    const f = midLight(); f.rageT = 5;
    const res = f.cancelInto(it({ superReq: true, strength: 2 }));
    bool('cancel.super', res);
    if (res) {
      emitMove('cancel.super.move', f, 'special');
      num('cancel.super.rageAfter', f.rage);   // super reset rage to 0
    }
  }
}

// ============================================================================
// GROUP 4 — runMove execution layer (frame + call tokens).
// Every roster special and super, stepped tick-by-tick after construction.
// Per tick: one frame token (the state runMove leaves behind) + one call token
// per game-side effect fired (drained from the recording mock; construction
// calls — voice/superFlash — drain at f=0).
//
// Groups 1-3 never drained `calls` (their construction traffic is pinned by
// emitMove's st_* fields instead), and the drain below shifts from the FRONT —
// so the array must start empty or stale leftovers get flushed as if they were
// this scenario's calls. Clear it first.
//
// rise/leap specials ALSO get a ".land" variant: runMove never integrates y,
// so the probe plants the fighter on the ground (y=0, vy=0) at frame
// startup+3 — the first tick where the :395 airborne branch is live (f >
// startup+2) — to exercise the grounded path: quake+shake on leap landing,
// the landed flag, vx stop past the active window, toNeutral at total. The
// pure variant instead pins the :399 hold-recovery branch (mf held at
// total-1 while airborne) up to the maxF cap.
// ============================================================================
calls.length = 0;
const frameTok = (prefix, frame, f) => {
  const buffs = Object.entries(f.buffs).map(([k, b]) => `${k}=${b.t}:${b.mag}`).join(';');
  flush({
    id: `${prefix}.f${frame}`, t: 'frame', f: frame,
    mf: chkNum(`${prefix}.mf`, f.mf), state: f.state,
    ctr: !!f.countering, act: f.isActive(),
    vx: chkNum(`${prefix}.vx`, f.vx), vy: chkNum(`${prefix}.vy`, f.vy),
    y: chkNum(`${prefix}.y`, f.y), hp: chkNum(`${prefix}.hp`, f.hp),
    focus: chkNum(`${prefix}.focus`, f.focus),
    invuln: chkNum(`${prefix}.invuln`, f.generalInvuln),
    hitCount: chkNum(`${prefix}.hitCount`, f.hitCount),
    buffs,
  });
};
const fmtArg = (prefix, a) => {
  if (a === null || a === undefined) return null;
  if (typeof a === 'number') return chkNum(`${prefix}.arg`, a);
  if (typeof a === 'boolean' || typeof a === 'string') return a;
  throw new Error(`probe_moves: unsupported call arg at ${prefix}: ${typeof a}`);
};

function execScenario(prefix, setup) {
  const mark = calls.length;
  const f = setup();
  const drain = (frame) => {
    while (calls.length > mark) {
      const c = calls.shift();
      flush({ id: prefix, t: 'call', f: frame, name: c.name, args: c.args.map((a) => fmtArg(prefix, a)) });
    }
  };
  drain(0); // construction-time traffic (startSpecial's voice / superFlash)
  const total = Math.ceil(f.move.total);
  const maxF = total + 6;
  let landed = false;
  const wantLand = prefix.endsWith('.land');
  for (let frame = 1; frame <= maxF; frame++) {
    if (wantLand && !landed && f.move && (f.move.rise || f.move.leap) && frame === f.move.startup + 3) {
      f.y = 0; f.vy = 0; landed = true;
    }
    if (!f.move || f.state !== 'attack') break;
    f.runMove(null);
    frameTok(prefix, frame, f);
    drain(frame);
  }
  bool(`${prefix}.moved`, !!f.move);
  str(`${prefix}.endState`, f.state);
  num(`${prefix}.endMf`, f.mf);
}

for (const fid of FIGHTER_IDS) {
  const def = BY_ID[fid];
  const airborne = (sp, strength, isSuper) => {
    // throwaway construction to detect rise/leap; its calls are discarded.
    const mark = calls.length;
    const p = mkFighter(fid); p.state = 'idle';
    if (isSuper) { p.rage = 50; p.rageT = 3; }
    p.startSpecial(sp, strength, isSuper);
    const out = !!(p.move.rise || p.move.leap);
    calls.length = mark;
    return out;
  };
  def.specials.forEach((sp, i) => {
    execScenario(`exec.sp.${fid}.${i}`, () => {
      const f = mkFighter(fid); f.state = 'idle';
      f.startSpecial(sp, 1, false);
      return f;
    });
    if (airborne(sp, 1, false)) {
      execScenario(`exec.sp.${fid}.${i}.land`, () => {
        const f = mkFighter(fid); f.state = 'idle';
        f.startSpecial(sp, 1, false);
        return f;
      });
    }
  });
  if (def.super) {
    execScenario(`exec.super.${fid}`, () => {
      const f = mkFighter(fid); f.state = 'idle';
      f.rage = 50; f.rageT = 3;   // the super resets both — f=0 calls pin it
      f.startSpecial(def.super, 2, true);
      return f;
    });
    if (airborne(def.super, 2, true)) {
      execScenario(`exec.super.${fid}.land`, () => {
        const f = mkFighter(fid); f.state = 'idle';
        f.rage = 50; f.rageT = 3;
        f.startSpecial(def.super, 2, true);
        return f;
      });
    }
  }
}

const target = new URL('../crates/sim/tests/move-vectors.jsonl', import.meta.url);
writeFileSync(target, lines.join('\n') + '\n');
const counts = {};
for (const l of lines) {
  const t = JSON.parse(l).t;
  counts[t] = (counts[t] || 0) + 1;
}
console.log(`probe_moves: wrote ${lines.length} vectors`, JSON.stringify(counts));