// Per-fighter animation layer: turns engine state into a pose vector for fighter-pose.retarget().
// Timed attacks (anticipation -> snap -> follow-through -> hold -> recovery), breathing stances per weapon,
// distance-driven walk / dash cycles with planted feet, jump tuck, landing squash, strength-scaled hit and block
// reactions, a continuous knockdown / bounce / getup, scripted victories, and crossfades between every state.
import { clamp, smooth, easeOut, easeIn, backOut, coilEase, clone, lerp, add, set, sane } from './pose-math.js';
import { STANCE, FLAVOUR, BREATH, KEYS, victoryFor } from './stances.js';
import { directionalBody } from './universal-strikes.js';
import { unarmedStrike } from './unarmed-strikes.js';
import { MOVES } from './moves.js';

// Forward and anatomical-right clearance for the empty hand, in pose units.
// The broad Shogen body needs extra space in front of the thigh as well as the ribs.
const COMPACT_READY = [.18, .21];
const CROUCH_READY = {rensei: COMPACT_READY, sayo: COMPACT_READY, shizue: COMPACT_READY,
  mitsue: COMPACT_READY, shogen: [.30, .26]};

const TAU = Math.PI * 2;
// Live models are turned 1.02 rad toward the camera; a pose foot unit moves the foot this far along the lane.
const LANE = Math.sin(1.02) * .72;
const WALK_A = .5, RUN_A = .62;                // half stride, in pose foot units

export class Animator {
  constructor(f, { height = 1.78, equippedWeapon = f.def.weapon, sheathed = false, hilt = null, crouchHilt = hilt, chestY = 1.24, drawDir = null, blade = 0 } = {}) {
    this.f = f;
    this.scale = height / 1.78;
    this.equippedWeapon = equippedWeapon;
    this.sheathed = sheathed;
    this.hilt = hilt; this.crouchHilt = crouchHilt; this.chestY = chestY;
    this.drawDir = drawDir; this.blade = blade;   // saya axis pointing out of the mouth, blade length     // rest-space grip point of the sheathed blade (from fit.json stow)
    this.t = 0;                      // animation clock, advances only when the fighter itself updates
    this.phase = 0;                  // walk / dash cycle
    this.prev = null; this.from = null; this.fade = 1; this.fadeN = 1;
    this.ctx = ''; this.last = { sf: -1, mf: -1, state: '', x: f.x, z: f.z ?? 0 };
    this.landT = 99; this.hitN = 0; this.stun0 = 16; this.reactT = 99; this.hitKind = 0;
    this.headLag = 0; this.headVel = 0; this.prevLean = 0;
    this.draw = null;
    this.vic = victoryFor(f.def.id);
    this.hitLow = false; this.spinT = -1; this.spin = 0;
  }

  key(name) {
    const lib = this.bank[this.classes[this.weapon]];
    const p = clone(lib[name] ?? this.bank.sword[name] ?? lib.idle);
    const edit = KEYS[this.weapon]?.[name];
    return edit ? set(p, edit) : p;
  }
  get weapon() {
    if(this.f.disarmed)return 'fists';
    return this.f.state==='idle' && this.neutralWeapon ? this.neutralWeapon : this.equippedWeapon;
  }

  // Guard edits: weapon stance, iai hand-on-hilt, fighter flavour.
  stance(p, w = 1) {
    const f = this.f;
    if (this.sheathed && !f.disarmed) {
      set(p, STANCE.sheathed, w);
      if (this.hilt) set(p, this.hiltHands(p), w);
    }
    else if (STANCE[this.weapon]) set(p, STANCE[this.weapon], w);
    if (FLAVOUR[f.def.id] && this.weapon === f.def.weapon) set(p, FLAVOUR[f.def.id], w);
    return p;
  }

  // Rest-space point -> hand goal tuple (fighter-pose toHand space), following the hips' forward shift.
  handAt(p, x, y, z) {
    const s = this.scale;
    return [(z + p.hx * s * .73) / (s * .86), (y - this.chestY) / s + 1.24, clamp(x / s, -.48, .48)];
  }

  // Iai: while the blade is coming out of (or going back into) the saya, the sword hand travels along the saya axis,
  // so the blade slides out of the mouth instead of cutting through the body. u: 0 = at the hilt, 1 = tip clear.
  sayaLine(p, u, weight) {
    if (!this.hilt || !this.drawDir || weight <= 0) return p;
    const [x, y, z] = this.hilt, [dx, dy, dz] = this.drawDir, L = this.blade * 1.08 * u;
    return set(p, { wh: this.handAt(p, x + dx * L, y + dy * L, z + dz * L), gripW: 0 }, weight);
  }

  // Hand goals (fighter-pose toHand space) on the real hilt and saya mouth, following the hips' forward shift.
  hiltHands(p) {
    const s = this.scale, [x, y, z] = this.f.state === 'crouch' ? this.crouchHilt : this.hilt;
    const t = (dx, dy, dz) => [(z + dz + p.hx * s * .73) / (s * .86), (y + dy - this.chestY) / s + 1.24, clamp((x + dx) / s, -.48, .48)];
    return { wh: t(-.03, .01, .02), oh: t(.02, -.05, -.08) };
  }

  // Breathing + slow weight shift, layered over any calm pose.
  breathe(p, amount = 1) {
    const b = (BREATH[this.f.def.id] ?? 1) * amount, s = this.f.side * 1.7;
    const ph = this.t * TAU / 150 + s;                   // ~2.5 s breath
    const sway = Math.sin(this.t * TAU / 330 + s);       // ~5.5 s weight shift
    const inh = .5 - .5 * Math.cos(ph);
    add(p, {
      hy: -.018 * inh * b, lean: (1.6 * inh - .8) * b, hx: .018 * sway * b, twist: 2.2 * sway * b, tilt: 1.2 * sway * b,
      head: [-1.8 * Math.sin(ph - .7) * b, 0],
      wh: [0, .012 * Math.sin(ph - .4) * b, 0], oh: [0, .01 * Math.sin(ph - .55) * b, 0],
      wa: 2.2 * Math.sin(ph - .9) * b,
    });
    return p;
  }

  calm() {
    const f = this.f;
    const ph = .5 - .5 * Math.cos(this.t * TAU / 150 + f.side * 1.7);
    const p = lerp(this.key('idle'), this.key('idle2'), ph * .6);
    return this.breathe(this.stance(p));
  }

  // Walking / dashing: feet stride around their stance spots, moving with the body's real travel so they stay put.
  gait(p, run) {
    const A = run ? RUN_A : WALK_A;
    const lift = run ? .26 : .15;
    for (const [foot, off] of [[p.fr, 0], [p.fl, .5]]) {
      const u = ((this.phase + off) % 1 + 1) % 1;
      const start = foot[0];
      if (u < .5) foot[0] += A * (1 - 4 * u);
      else {
        const s = (u - .5) / .5;
        foot[0] += -A + 2 * A * smooth(s);
        foot[1] = Math.max(foot[1], .05 + lift * Math.sin(Math.PI * s));
      }
      if (this.f.vz) {
        const stride = (foot[0] - start) * LANE;
        const forward = this.f.vx * this.f.facing, depth = this.f.vz;
        const length = Math.hypot(forward,depth);
        // Rotate the world-space step back into the yawed model's IK coordinates.
        foot[0] = start + stride * (Math.sin(1.02)*forward + Math.cos(1.02)*depth) / (.72*length);
        foot[2] = stride * (Math.cos(1.02)*forward - Math.sin(1.02)*depth) / length;
      }
    }
    const bob = .5 + .5 * Math.cos(this.phase * TAU * 2);
    add(p, { hy: -(run ? .07 : .045) * bob - (run ? .08 : .05), twist: (run ? 7 : 4) * Math.sin(this.phase * TAU), tilt: 1.5 * Math.sin(this.phase * TAU) });
    return p;
  }

  air(p) {
    const f = this.f, v0 = 10.4 / 60;
    const rise = clamp(f.vy / v0, -1.2, 1);
    const tuck = rise > 0 ? 1 - rise : 1 + rise * .65;              // most tucked at the apex
    const k = smooth(tuck);
    p.fl[1] = .12 + .55 * k; p.fr[1] = .14 + .6 * k;
    p.fl[0] = -.16 + .12 * k; p.fr[0] = .14 + .12 * k;
    add(p, { hy: -.02 - .1 * k, lean: 4 + 12 * k, head: [4 * k, 0], wh: [0, .06 * (1 - k), 0] });
    if (f.vy < 0) add(p, { wh: [0, .05, 0], oh: [0, .05, 0] }, -rise);   // arms float on the way down
    if (this.weapon === 'fists') {
      const upward = smooth((rise+.22)/.44);
      const armReach = .25 + .17*upward;
      const armHeight = 1.12+.30*(1+Math.min(rise,0)) + upward*(.40*Math.max(rise,0)-.02);
      const spread = .43-.13*upward;
      set(p, {wh:[armReach,armHeight,-spread], oh:[armReach,armHeight,spread]}, .85);
    }
    // World height remains meaningful on the touchdown tick when physics has already zeroed vy.
    // Extend into the fighter's own standing support before transferring to the ground state.
    if (f.vy <= 0 && f.y < 1.05*this.scale) {
      const landing = 1-smooth(f.y/(1.05*this.scale));
      return lerp(p, this.calm(), landing);
    }
    return p;
  }

  // ------------------------------------------------------------------ attacks
  attack() {
    const p = this.attackPose();
    const f = this.f, m = f.move;
    if (f.def.id === 'gendo' && this.weapon === 'bo' && f.def.offhand === 'jitte' && m.normal && m.name === 'heavy') {
      // Carry the offhand around the ribs as the bo swings. Move only the lateral
      // left-hand IK goal; the existing solve retains limb lengths and the palm mount.
      const enter = smooth((f.mf - (m.startup - 8)) / 8);
      const leave = smooth((m.total - f.mf - 6) / 9);
      p.oh[2] += .07 * enter * leave;
    }
    if (!this.sheathed || f.disarmed || !this.drawn(m)) return p;
    const S = Math.max(1, m.startup);
    const out = clamp(f.mf / (S * .55), 0, 1);                               // draw: first 55 % of startup
    const back = clamp((m.total - f.mf) / Math.max(1, m.recovery * .58), 0, 1); // resheathe: last part of recovery
    if (back < 1) return this.sayaLine(p, back, 1 - smooth((back - .55) / .45));
    return this.sayaLine(p, easeOut(out, 1.6), 1 - smooth((f.mf / S - .6) / .3));
  }

  // Same rule live-fighter uses to draw the sheathed blade for a move.
  drawn(m) {
    return m.normal ? !m.kick && !/kick|throw/i.test(m.name) : !['buff', 'heal', 'counter', 'shout', 'teleport', 'pillar'].includes(m.type);
  }

  attackPose() {
    const f = this.f, m = f.move, mf = f.mf;
    const home = f.grounded ? (m.crouch ? this.stance(this.key('crouch'), .4) : this.calm()) : this.air(this.key('jump'));
    const directional=directionalBody(home,m,mf,this.weapon);
    if(directional)return directional;
    if (this.weapon === 'fists' && m.normal) {
      const strike = unarmedStrike(home, m, mf);
      if (strike) return strike;
    }
    if (f.disarmed && m.normal && !m.kick && !['kick', 'crKick', 'jKick', 'throw'].includes(m.name)) {
      return lerp(home, this.key(f.frame), easeOut(mf / Math.max(3, m.startup)));
    }
    const [kw, ks] = this.moveKeys(m);
    if (m.counter) {   // parry stance: settle into the guard, snap to the riposte frame
      const g = kw(), s = ks();
      if (mf <= m.counter[1]) return lerp(home, g, backOut(mf / Math.max(3, m.startup), .1));
      return lerp(g, home, smooth((mf - m.counter[1]) / Math.max(4, m.total - m.counter[1])));
    }
    const S = m.startup, A = Math.max(1, m.active), R = m.recovery;
    if (this.weapon === 'yumi' && m.frames[0] === 'draw_w') return this.kyudo(home, S, A, R, mf);
    const big = m.heavy || m.super || m.special && m.type !== 'projectile';
    const b = ks();
    // single-key moves coil away from the strike first
    const a = m.frames[0] === m.frames[1] && !MOVES[m.def?.id]?.w ? lerp(home, b, -.3) : kw();
    if (m.crouch && m.frames[0] === 'crouch') add(a, { lean: -6, wh: [-.08, .04, 0] });
    const snap = clamp(Math.round(S * .3), 1, 3);
    const coilEnd = S - snap;
    const ft = m.super ? .2 : big ? .16 : .1;              // follow-through past the strike key
    if (mf <= coilEnd) {
      const u = mf / Math.max(1, coilEnd);
      return lerp(home, a, coilEase(u, big ? .14 : .07));
    }
    if (mf <= S + 1) return lerp(a, b, easeOut((mf - coilEnd) / (snap + 1), 2.2));
    // multi-hit rushes saw between wind-up and strike while active
    const through0 = () => lerp(b, lerp(a, b, 1 + ft), easeOut((mf - S) / A, 2));
    if (m.type === 'rush' && m.hits > 2 && mf <= S + A) {
      const w = .5 - .5 * Math.cos((mf - S - 1) * Math.PI / 4);
      const settle = 1 - smooth((mf - (S + A - 5)) / 5);       // last frames ease onto the finishing strike
      return lerp(through0(), a, w * .75 * settle);
    }
    if (m.rise && !f.grounded && mf > S + A) return lerp(b, this.air(this.key('jump')), smooth((mf - S - A) / 8));
    const through = lerp(a, b, 1 + ft);
    if (mf <= S + A) return lerp(b, through, easeOut((mf - S) / A, 2));
    const hold = Math.round(R * (big ? .3 : .2));
    const r = mf - S - A;
    if (r <= hold) return through;
    return lerp(through, home, smooth((r - hold) / Math.max(3, R - hold - 2)));
  }

  // Wind-up / strike key getters for a move: per-move poses (moves.js) for specials and supers, bank keys otherwise.
  moveKeys(m) {
    const mv = !this.f.disarmed && MOVES[m.def?.id];
    if (!mv) return [() => this.key(m.frames[0]), () => this.key(m.frames[1])];
    const base = mv.base ?? (m.super ? [m.def.anim + '_w', m.def.anim + '_s'] : m.frames);
    return [() => { const p = this.key(base[0]); return mv.w ? set(p, mv.w) : p; },
      () => { const p = this.key(base[1]); return mv.s ? set(p, mv.s) : p; }];
  }

  // Bow shot: raise (40 %), slow draw to full (rest of startup), snap release, string hand flies back, lower.
  kyudo(home, S, A, R, mf) {
    const raise = this.key('draw_w'), full = this.key('draw_s');
    const r1 = Math.max(2, Math.round(S * .4));
    if (mf <= r1) return lerp(home, raise, smooth(mf / r1));
    if (mf <= S) return lerp(raise, full, smooth((mf - r1) / Math.max(1, S - r1)));
    const release = set(clone(full), { oh: [-.3, 1.42, .3], lean: 4, head: [-4, 20] });
    const k = mf - S;
    if (k <= 3) return lerp(full, release, easeOut(k / 3, 3));
    const hold = Math.round(R * .3);
    if (k <= 3 + hold) return release;
    return lerp(release, home, smooth((k - 3 - hold) / Math.max(3, A + R - 3 - hold - 2)));
  }

  // ------------------------------------------------------------------ reactions
  // Hit reactions: light / medium / heavy (from the hitstun length) x high / low (from the attacker's move),
  // a forward-folding body blow on some mid hits, and a spin-out on heavy counter hits (this.spin, live-fighter yaw).
  hit() {
    const f = this.f;
    const lvl = this.stun0 < 16 ? 0 : this.stun0 < 24 ? 1 : 2;
    const s = clamp((this.stun0 - 10) / 20, 0, 1);
    const base = this.calm();
    let hit;
    if (this.hitLow) {
      hit = set(clone(base), [
        { hy: -.16, lean: 10, head: [10, 0], fl: [-.26], fr: [.16] },
        { hy: -.14, lean: 16, head: [14, 0], fr: [.2, .28], oh: [.3, .92, .2] },
        { hy: -.3, lean: 26, head: [18, 0], fr: [.3, .36], fl: [-.42], wh: [.2, 1.4, -.3], oh: [.25, 1.42, .3], gripW: 0 },
      ][lvl]);
    } else if (this.hitKind === 1 && lvl === 1) {                    // body blow: fold forward instead of snapping back
      hit = set(this.key('hit'), { hx: -.08, hy: -.16, lean: 24, twist: -8, head: [16, 6], wh: [.12, 1.02, -.12], oh: [.2, 1.0, .18], fl: [-.3], fr: [.12] });
    } else {
      hit = set(clone(base), [
        { head: [-18, 8], lean: -6, hx: -.03, tilt: 3 },
        { head: [-22, 0], lean: -18, twist: -16, hx: -.09, hy: -.06, fr: [.1] },
        { lean: -30, twist: -26, head: [-28, 0], hx: -.15, hy: -.08, wh: [.05, 1.46, -.32], oh: [.1, 1.46, .34], gripW: 0, fr: [0, .22] },
      ][lvl]);
    }
    if (this.weapon === 'fists' && !this.hitLow && lvl === 1) {
      set(hit, {wh:[.18,1.60,-.32], oh:[.09,1.27,.43], fr:[-.06,.26], tilt:-8, twist:-18}, .8);
    }
    hit.wa = base.wa - 22 * (lvl + 1) / 2; hit.wy = base.wy;
    const t = f.sf / Math.max(4, this.stun0);
    const peak = .9 + .35 * s;
    const amt = t < .12 ? peak * easeOut(t / .12, 3) : peak * (1 - .7 * smooth((t - .12) / .88));
    const p = lerp(base, hit, amt);
    p.px -= (this.hitLow ? .04 : .1) * (.4 + s) * (1 - smooth(t));
    return p;
  }

  block() {
    const f = this.f;
    const g = f.crouchGuard ? this.key('cblock') : this.key('block');
    if (this.weapon === 'fists' && !f.crouchGuard) {
      set(g, {wh:[.19,1.58,-.13], oh:[.23,1.64,.10], lean:-4, hy:-.14, twist:13});
    }
    if (this.sheathed && !f.disarmed) set(g, { wh: [.18, 1.12, .02], wa: 0, oh: [.14, 1.05, .2] }, .5);
    const s = clamp((this.stun0 - 6) / 14, 0, 1);
    const t = f.sf / Math.max(4, this.stun0);
    const kick = (1 - smooth(t * 2.2)) * (.4 + .6 * s);
    add(g, { lean: -7, hx: -.05, wh: [-.06, .03, 0], head: [-5, 0] }, kick);
    return g;
  }

  knock() {
    const f = this.f;
    const hit = lerp(this.calm(), this.key('hit'), 1.25);
    const down = this.lying();
    const t = smooth(f.sf / 26);
    const p = lerp(hit, down, t * .92);
    p.fall = -Math.min(82, 82 * easeIn(f.sf / 24, 1.4));
    p.px = down.px * -p.fall / 84; p.py = down.py * -p.fall / 84;
    p.fl[1] = Math.max(p.fl[1], .05 + .3 * Math.sin(Math.min(1, f.sf / 18) * Math.PI));
    p.fr[1] = Math.max(p.fr[1], .05 + .4 * Math.sin(Math.min(1, f.sf / 15) * Math.PI));
    return p;
  }

  lying() {
    const p = this.key('down');
    return set(p, { fall: -84, px: -.06, py: .06, lean: 8, wa: 90, wy: 90, gripW: 0, hy: -.12, head: [12, 10], wh: [.34, 1.2, -.2], oh: [.3, 1.26, .24],
      fl: [.18, .08], fr: [.3, .2] });
  }

  down() {
    const f = this.f, p = this.lying();
    const n = f.state === 'ko' ? f.sf : f.sf;
    const bounce = Math.abs(Math.sin(n * Math.PI / 9)) * Math.exp(-n / 7);
    p.py += .16 * bounce;
    p.fall = -84 + 8 * bounce;
    p.fr[1] += .2 * bounce; p.fl[1] += .12 * bounce;
    if (n > 18) add(p, { lean: 1.5 * Math.sin(this.t * TAU / 160), wh: [0, .01 * Math.sin(this.t * TAU / 160), 0] });
    return p;
  }

  getup() {
    const f = this.f, n = f.sf;
    const down = this.lying();
    const guard = this.calm();
    // kneel with the weapon carried low and forward (no vertical sweep through the rise)
    const kneel = set(this.key('crouch'), { lean: 26, hy: -.46, fl: [-.4, .05], fr: [.22, .05], head: [10, 12], wa: 72, wy: 0, gripW: 0 });
    if (this.sheathed && this.hilt) set(kneel, this.hiltHands(kneel));
    if (n <= 12) {
      // Roll onto one hip and brace with a palm before bringing the feet under the body.
      const brace = set(clone(down), {
        fall:-48, hy:-.43, lean:23, twist:-19, head:[12,8],
        wh:[-.23,.66,-.22], oh:[.35,1.12,.19], fl:[-.28,.08], fr:[.36,.28],
      });
      const p = n < 5 ? lerp(down, brace, smooth(n / 5)) : lerp(brace, kneel, smooth((n - 5) / 7));
      p.px = down.px * -p.fall / 84; p.py = down.py * -p.fall / 84;
      return p;
    }
    return lerp(kneel, guard, smooth((n - 12) / 11));
  }

  victory() {
    const f = this.f, n = f.sf;
    let from = this.calm(), acc = 0, drawn = 0;
    for (const beat of this.vic) {
      const to = beat.key ? this.key(beat.key) : this.calm();
      if (beat.edit) set(to, beat.edit);
      const goal = beat.draw ?? 0;
      if (n < acc + beat.d) {
        const u = smooth((n - acc) / beat.d);
        this.draw = this.sheathed ? drawn + (goal - drawn) * (goal > drawn ? smooth(u * 2.5) : smooth(u * 1.6 - .6)) : null;
        return lerp(from, to, u);
      }
      acc += beat.d; from = to; drawn = goal;
    }
    this.draw = this.sheathed ? (this.vic.at(-1).draw ?? 0) : null;
    return this.breathe(from, .7);
  }

  intro() {
    // walk-in bow then settle into guard
    const n = this.f.sf, guard = this.calm();
    if (n > 70) return guard;
    const bow = set(this.key('idle'), { hy: 0, lean: 26, twist: -8, head: [22, 0], wh: [.12, 1.0, -.12], wa: 150, oh: [.06, 1.0, .2], gripW: 0, fl: [-.12], fr: [.12] });
    if (this.sheathed) set(bow, {
      // Shogen bows with his empty right hand outside his ribs, not across them.
      wh: this.f.def.id === 'shogen' ? [.08, .99, -.23] : [-.04, .99, .15],
      oh: [.03, .96, .19],
    });
    const rise = set(clone(bow), { lean: 0, head: [0, 10] });
    if (n < 30) return lerp(rise, bow, smooth(n / 18));
    return lerp(bow, guard, smooth((n - 30) / 36));
  }

  // ------------------------------------------------------------------ main
  raw() {
    const f = this.f, st = f.state;
    this.draw = null;
    switch (st) {
      case 'intro': return this.intro();
      case 'idle': return this.calm();
      case 'walk': return this.gait(this.calm(), false);
      case 'dash': {
        const p = this.gait(this.calm(), true);
        add(p, { lean: 14, hx: .06, head: [-6, 0], wh: [-.04, -.06, 0], wa: 18 });
        return p;
      }
      case 'crouch': {
        const p = this.stance(this.key('crouch'), .4);
        return this.breathe(p, .6);
      }
      case 'jump': return this.air(this.stance(this.key('jump'), .5));
      case 'backstep': {
        const p = this.air(this.stance(this.key('jump'), .5));
        const u = Math.sin(clamp(f.sf / 12, 0, 1) * Math.PI);
        add(p, { lean: -18, hx: -.1, head: [-8, 0], fl: [-.15, -.2], fr: [-.05, -.25] }, u);
        return p;
      }
      case 'graspHold': case 'grasped': {
        const caught=st==='grasped', sway=Math.sin(f.sf*.31);
        if(!caught){this.heldMove=f.move;this.heldFacing=f.facing;}
        // Keep weight over staggered feet: one fighter braces into the bind,
        // the other pulls their shoulder back against it.
        return set(this.key('idle'),{hy:caught?-.14:-.11, hx:caught?-.035:.055,
          lean:caught?-9+4*sway:11, twist:caught?12+8*sway:-12,
          head:[caught?8-4*sway:-5,caught?5*sway:0], fl:[.19,.11],fr:[-.20,.10],
          wh:[.09,1.07,-.26],oh:[.36,1.24,.22],gripW:0});
      }
      case 'blockstun': return this.block();
      case 'hitstun': case 'stunned': {
        if (st === 'stunned' && f.sf > 12) {                 // dizzy sway
          const p = this.calm();
          add(p, { lean: -6 + 5 * Math.sin(this.t * .13), tilt: 7 * Math.sin(this.t * .09), head: [-8, 0], hy: -.06, wa: -20, wh: [-.08, -.12, 0] });
          return p;
        }
        return this.hit();
      }
      case 'knockdown': return f.vy > 0 || f.sf < 26 && !f.grounded ? this.knock() : this.down();
      case 'down': case 'ko': return this.down();
      case 'getup': return this.getup();
      case 'win': return this.victory();
      case 'attack':
        if(f.move && f.move===this.heldMove && f.move.name==='throw'){
          const dt=f.mf-f.move.startup-f.move.active, back=f.facing!==this.heldFacing;
          const drive=smooth((dt+1)/7), recover=smooth((dt-6)/Math.max(1,f.move.recovery-8));
          return set(this.calm(), {hy:-.12+.04*drive, hx:.10+.19*drive,
            lean:12+12*drive, twist:-13+(back?-30:16)*drive,head:[-6,0],
            oh:[.46+.19*drive,1.33,.19],wh:[.12,1.1,-.23],
            fl:[.24,.10],fr:[-.20,.10],gripW:0},1-recover);
        }
        if (f.move) return this.attack();
    }
    return this.calm();
  }

  context() {
    const f = this.f;
    if (f.state === 'attack') return 'attack:' + (f.move?.name ?? '');
    if (f.state === 'knockdown' || f.state === 'down' || f.state === 'ko') return 'fall';
    return f.state;
  }

  sample(bank, classes) {
    this.bank = bank; this.classes = classes;
    const f = this.f, L = this.last;
    const ticked = f.sf !== L.sf || f.mf !== L.mf || f.state !== L.state;
    if (ticked) {
      this.t++;
      const dx = f.x - L.x, dz = (f.z ?? 0) - L.z;
      if (Math.abs(dx) < .3) {
        const stride = (f.state === 'dash' ? RUN_A : WALK_A) * 4 * LANE * this.scale;
        if (f.state === 'walk' || f.state === 'dash') this.phase += (dz ? Math.hypot(dx,dz) : dx * f.facing) / stride;
      }
      L.x = f.x; L.z = f.z ?? 0;
      this.landT++;
      if (f.state !== L.state) {
        if ((L.state === 'jump' || L.state === 'backstep' || L.state === 'attack' && L.air) && f.grounded) this.landT = 0;
        if (f.state === 'hitstun' || f.state === 'knockdown') {
          const opp = f.game?.f?.find(o => o !== f), om = opp?.state === 'attack' ? opp.move : null;
          this.hitLow = !!om && (om.guard === 'low' || !!om.crouch);
          const counter = L.state === 'attack' && L.mf <= (L.startup ?? 0);
          this.spinT = counter && (f.state === 'knockdown' || f.stun >= 24) ? 0 : -1;
        }
        if (f.state === 'hitstun' || f.state === 'blockstun' || f.state === 'stunned') {
          this.stun0 = Math.max(4, f.stun + 1);
          if (f.state === 'hitstun') this.hitKind = (++this.hitN % 3 === 2) ? 1 : 0;
        }
        if (f.state === 'walk' && L.state !== 'walk' && L.state !== 'dash') this.phase = f.facing * (f.intent?.x ?? 1) > 0 ? .25 : .75;
      } else if ((f.state === 'hitstun' || f.state === 'blockstun') && f.sf === 1 && f.stun + 1 > this.stun0 * .5) {
        this.stun0 = Math.max(4, f.stun + 1);              // re-hit during stun restarts the reaction
      }
      L.air = f.state === 'attack' && !f.grounded;
      L.sf = f.sf; L.mf = f.mf; L.state = f.state; L.startup = f.move?.startup ?? 0;
      if (this.spinT >= 0) this.spinT++;
    }
    let p = this.raw();
    const ready = CROUCH_READY[f.def.id];
    if (ready) p.crouchReady = Number(this.sheathed && !f.disarmed && f.state === 'crouch');
    // Sachiko carries her club from a taller ready pose. Change the pose key,
    // before the usual state fade and foot IK, rather than lifting the model.
    if (f.def.id === 'sachiko' && !f.disarmed && f.grounded && f.game?.phase === 'fight' &&
        (f.state === 'idle' || (f.state === 'blockstun' && !f.crouchGuard))) {
      p.hy += f.state === 'idle' ? .045 : .035;
    }
    // crossfade from wherever the body was when the state changed
    const ctx = this.context();
    if (ctx !== this.ctx) {
      this.ctx = ctx;
      if (this.prev && !(f.state === 'intro' && f.sf <= 2)) {
        this.from = this.prev; this.fade = 0;
        const st = f.state;
        this.fadeN = st === 'attack' ? (f.move?.special ? 3 : 2) : st === 'hitstun' ? 2 : st === 'blockstun' ? 2 : ctx === 'fall' ? 4 : st === 'walk' || st === 'dash' ? 5 : 6;
      } else this.fade = this.fadeN;

    }
    if (this.from && this.fade < this.fadeN) {
      if (ticked) this.fade++;
      p = lerp(this.from, p, smooth(this.fade / this.fadeN));
    }
    // landing squash
    if (this.landT < 13 && f.grounded && f.state !== 'knockdown') {
      const k = smooth((this.landT+1)/5) * (1-smooth((this.landT-4)/9));
      add(p, { hy: -.13, lean: 7, head: [5, 0], wh: [0, -.05, 0] }, k);
    }
    // head lags the torso a little (secondary motion), cheap damped spring on lean velocity
    const dl = p.lean - this.prevLean; this.prevLean = p.lean;
    if (ticked) {
      this.headVel += (-this.headLag * .25 - this.headVel * .35) - clamp(dl, -12, 12) * .35;
      this.headLag += this.headVel;
      this.headLag = clamp(this.headLag, -9, 9);
    }
    p.head[0] += this.headLag;
    // gaze hold (fighter-pose.js retarget): the head stays level with the opponent in stances, walks and attacks;
    // hit reactions, falls, getups and the victory bow let the head ride the torso fully
    const loose = ['hitstun', 'stunned', 'knockdown', 'down', 'getup', 'ko', 'win'].includes(f.state);
    if (ticked || this.gaze == null) this.gaze = this.gaze == null ? (loose ? 0 : 1) : this.gaze + ((loose ? 0 : 1) - this.gaze) * .2;
    p.gaze = this.gaze;
    // counter-hit spin-out: one full turn, fast then settling
    this.spin = this.spinT >= 0 && this.spinT < 24 ? 360 * easeOut(this.spinT / 24, 2.4) : 0;
    if (this.spinT >= 24) this.spinT = -1;
    // (the hitstop tremble is game.js's render offset)
    sane(p);
    this.prev = clone(p);
    // Fade the ready weight with the ordinary pose, but keep the offset out of
    // pose history: drawing from crouch must start on the original attack path.
    if (ready && this.sheathed && !f.disarmed && f.free && p.crouchReady) {
      // Lead the hand around the ribs, then lower it to hilt height. A
      // straight interpolation cuts the body or thigh halfway down.
      const w = p.crouchReady, arc = 4 * w * (1 - w);
      const out = 1 - (1 - w) ** 8 + .22 * arc;
      p.wh[0] += ready[0] * out;
      p.wh[1] += .14 * arc;
      p.wh[2] -= ready[1] * out;
    }
    return p;
  }
}
