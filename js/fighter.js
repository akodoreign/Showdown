// Fighter logic: states, normals, specials built from each fighter's in-game skills, hits, Rage, disarm.
import { WEAPONS } from './roster.js';
import { EVADE } from './evasion.js';
import { swingSound } from './audio.js';
import { combatScale } from './body-scale.js';

export const GRAV = -30 / 3600;          // m per frame^2
export const STAGE_HALF = 6.2;
export const STAGE_DEPTH = 1.65;
export const MELEE_DEPTH = .50;

export const NORMALS = {
  light:   { frames: ['light', 'light'], startup: 5, active: 3, recovery: 10, dmg: 45, reachMul: 0.85, y: [0.9, 1.7], guard: 'mid', hs: 14, bs: 9, push: 0.5, stop: 5 },
  medium:  { frames: ['med_w', 'med_s'], startup: 9, active: 4, recovery: 16, dmg: 80, reachMul: 1.0, y: [0.8, 1.6], guard: 'mid', hs: 18, bs: 12, push: 0.8, stop: 7 },
  risingMid: { frames: ['crouch', 'med_s'], startup: 6, active: 3, recovery: 15, dmg: 64, reach: 1.23, y: [0.4, 1.55], guard: 'mid', hs: 16, bs: 10, push: 0.65, stop: 6 },
  heavy:   { frames: ['heavy_w', 'heavy_s'], startup: 16, active: 5, recovery: 30, dmg: 170, reachMul: 1.08, y: [0.2, 1.9], guard: 'mid', hs: 28, bs: 18, push: 1.3, stop: 12, heavy: true },
  kick:    { kick: true, frames: ['kick', 'kick'], startup: 6, active: 3, recovery: 12, dmg: 45, reach: 0.95, y: [0.7, 1.5], guard: 'mid', hs: 14, bs: 9, push: 0.6, stop: 5 },
  heavyKick: { frames: ['kick', 'kick'], startup: 13, active: 4, recovery: 23, dmg: 86, reach: 1.18, y: [0.6, 1.6], guard: 'mid', hs: 21, bs: 13, push: 0.8, stop: 7, heavy: true, kick: true },
  trackingStrike: { frames: ['heavy_w', 'heavy_s'], startup: 12, active: 4, recovery: 22, dmg: 78, reach: 1.04, depthArc: 1.1, y: [0.48, 1.55], guard: 'mid', hs: 19, bs: 12, push: 0.7, stop: 7, heavy: true },
  sweep:   { frames: ['crouch', 'cr_heavy'], startup: 16, active: 4, recovery: 28, dmg: 72, reach: 1.24, y: [0, 0.38], guard: 'low', hs: 20, bs: 12, push: 0.7, stop: 7, heavy: true, kick: true, crouch: true, knock: true },
  crLight: { frames: ['cr_light', 'cr_light'], startup: 5, active: 3, recovery: 10, dmg: 40, reachMul: 0.85, y: [0, 0.9], guard: 'low', hs: 13, bs: 9, push: 0.5, stop: 5, crouch: true },
  crMedium:{ frames: ['crouch', 'cr_light'], startup: 8, active: 4, recovery: 15, dmg: 65, reachMul: 0.95, y: [0, 0.9], guard: 'low', hs: 16, bs: 11, push: 0.7, stop: 6, crouch: true },
  crHeavy: { frames: ['crouch', 'cr_heavy'], startup: 13, active: 5, recovery: 28, dmg: 120, reachMul: 1.05, y: [0, 0.5], guard: 'low', hs: 30, bs: 16, push: 1, stop: 10, knock: true, crouch: true },
  crKick:  { kick: true, frames: ['crouch', 'cr_heavy'], startup: 6, active: 4, recovery: 14, dmg: 45, reach: 1.05, y: [0, 0.4], guard: 'low', hs: 14, bs: 9, push: 0.6, stop: 5, crouch: true },
  jLight:  { frames: ['jump', 'j_attack'], startup: 4, active: 6, recovery: 6, dmg: 60, reachMul: 0.8, y: [-0.4, 1.3], guard: 'high', hs: 15, bs: 10, push: 0.5, stop: 5, air: true },
  jHeavy:  { frames: ['jump', 'j_attack'], startup: 8, active: 6, recovery: 8, dmg: 115, reachMul: 0.95, y: [-0.6, 1.3], guard: 'high', hs: 22, bs: 14, push: 0.8, stop: 9, air: true },
  jKick:   { kick: true, frames: ['kick', 'kick'], startup: 5, active: 8, recovery: 6, dmg: 50, reach: 0.85, y: [-0.5, 0.9], guard: 'high', hs: 14, bs: 9, push: 0.5, stop: 5, air: true },
  throw:   { frames: ['grab_w', 'grab_s'], startup: 5, active: 2, recovery: 26, dmg: 110, reach: 0.95, y: [0, 1.8], guard: 'throw', knock: true, stop: 8 },
};
const pick = (v, s) => Array.isArray(v) ? v[Math.min(s, v.length - 1)] : v;

export class Fighter {
  constructor(def, side, game) {
    this.def = def; this.side = side; this.game = game;
    this.maxHp = def.stats.hp; this.hp = this.maxHp;
    this.wins = 0;
    this.reset(side === 1 ? -2.2 : 2.2);
  }
  reset(x) {
    this.x = x; this.y = 0; this.z = 0; this.vz = 0; this.vx = 0; this.vy = 0;
    this.facing = this.side === 1 ? 1 : -1;
    this.hp = this.maxHp; this.rage = 0; this.rageT = 0;
    this.state = 'intro'; this.sf = 0; this.evadeDir = 0; this.frozenEvade = null;
    this.move = null; this.mf = 0; this.hitCount = 0; this.lastHitF = -99;
    this.stun = 0; this.invuln = 0; this.armorT = 0;
    this.buffs = {}; this.focus = 0;
    this.disarmed = false; this.weaponDrop = null;
    this.combo = 0; this.airAttackUsed = false;
    this.countering = false; this.buffer = null; this.riseDown = false; this.riseTicks = 0; this.visualHeadHit = null;
    this.frame = 'idle'; this.flash = 0; this.afterimage = 0;
    this.intent = { x: 0, up: false, down: false };
  }
  get weapon() { return this.disarmed ? WEAPONS.fists : (WEAPONS[this.def.weapon] || WEAPONS.fists); }
  get scale() { return combatScale(this.def.id); }
  get grounded() { return this.y <= 0.0001 && this.vy <= 0; }
  get free() { return ['idle', 'walk', 'crouch'].includes(this.state); }
  get crouching() { return this.state === 'crouch' || (this.move?.crouch && this.state === 'attack') || (this.state === 'blockstun' && this.crouchGuard); }
  get raging() { return this.rageT > 0; }
  buff(k) { return this.buffs[k] && this.buffs[k].t > 0 ? this.buffs[k] : null; }
  dmgMul() {
    let m = this.def.stats.power * (this.raging ? 1.3 : 1) * (this.disarmed ? 0.6 : 1);
    if (this.buff('atk')) m *= this.buff('atk').mag;
    if (this.buff('deduce')) m *= this.buff('deduce').mag;
    if (this.buff('atkdown')) m *= 0.7;
    return m;
  }
  speedMul() { return this.buff('speed')?.mag ?? 1; }

  // Keep the sidestep window separate from general immunity (wake-up, specials, etc.).
  get invuln() { return this.invulnAgainst(null); }
  set invuln(ticks) { this.generalInvuln = ticks; }
  invulnAgainst(move) {
    if (this.state === 'taunt') return 0;
    const evade = EVADE[this.state];
    const evadeFrame = evade && this.sf >= evade.invulnStart && this.sf < evade.invulnEnd;
    const tracked = this.state === 'dodge' && move?.name === 'trackingStrike';
    return this.generalInvuln || Number(!!evadeFrame && !tracked);
  }

  hurtbox(move = null) {
    const s = this.scale;
    // A miss, not contact: a lingering swing or projectile can still catch recovery.
    if ((this.state === 'dodge' || this.state === 'roll') && this.invulnAgainst(move) > 0) return null;
    if (this.state === 'down' || this.state === 'ko' || this.state === 'getup') return null;
    if (this.y > 0.05 || this.state === 'jump') return { x0: this.x - 0.26, x1: this.x + 0.26, y0: this.y + 0.2 * s, y1: this.y + 1.6 * s };
    const h = this.crouching ? 1.1 : 1.72;
    return { x0: this.x - 0.28, x1: this.x + 0.28, y0: 0, y1: h * s };
  }

  // Tag the B edge at sampling time: an older held/buffered B cannot change
  // into a punish merely because the player later releases down.
  sampleButtons(it, frozen = false) {
    const ready = this.grounded && (this.free || (this.state === 'blockstun' && this.crouchGuard));
    if (!ready || it.down || it.up) {
      this.riseTicks = 0;
      if (this.buffer) this.buffer.rising = false;
    } else if (this.riseDown) this.riseTicks = 6; // release tick plus five more
    this.riseDown = !!(ready && it.down && (this.riseDown || this.crouching || !frozen));
    if (it.btn) this.buffer = { ...it, t: frozen ? 10 : 8, rising: it.btn === 'B' && this.riseTicks > 0 };
  }

  // ------------------------------------------------------------- per-frame update
  update(it, opp) {
    this.intent = it;
    this.vz = 0;
    this.sf++;
    for (const k in this.buffs) {
      const b = this.buffs[k];
      if (b.t > 0) { b.t -= 1 / 60; if (k === 'poison' && this.hp > 1 && this.sf % 30 === 0) this.hurtRaw(Math.min(12, this.hp - 1)); if (k === 'regen' && this.sf % 30 === 0) this.heal(this.maxHp * b.mag / 10); }
    }
    if (this.rageT > 0 && --this.rageT === 0) this.rage = 0;
    if (this.generalInvuln > 0) this.generalInvuln--;
    if (this.flash > 0) this.flash--;
    if (this.afterimage > 0) this.afterimage--;
    if (this.buffer && --this.buffer.t <= 0) this.buffer = null;
    this.sampleButtons(it);

    switch (this.state) {
      case 'taunt': // Match settles completion after this tick's contacts.
      case 'graspHold': case 'grasped': // Match owns the paired positions and release.
        this.buffer = null; break;
      case 'intro': case 'win': case 'ko': case 'down': break;
      case 'hitstun': case 'blockstun': case 'stunned':
        if (--this.stun <= 0) this.toNeutral();
        break;
      case 'knockdown':
        if (this.grounded && this.sf > 4) {
          this.state = 'down'; this.sf = 0; this.vx = 0;
          this.game.audio.sfx('slam', 0, .65);
        }
        break;
      case 'getup':
        if (this.sf > 22) this.toNeutral();
        break;
      case 'attack':
        if (this.cancelInto(it)) break;
        this.runMove(opp);
        break;
      case 'dodge': case 'roll':
        if (this.sf >= EVADE[this.state].frames) { this.toNeutral(); this.neutralInput(it, opp); }
        else this.runEvade();
        break;
      case 'dash':
        this.vx = this.facing * 7.5 / 60 * this.speedMul();
        if (this.sf > 14) this.toNeutral();
        else if (it.btn || it.motion) this.neutralInput(it, opp);
        break;
      case 'backstep':
        if (this.sf < 3) this.invuln = 6;
        if (this.grounded && this.sf > 4) this.toNeutral();
        break;
      case 'jump':
        if (it.btn && !this.airAttackUsed) {
          this.airAttackUsed = true;
          const n = (it.btn === 'D' || it.btn === 'HK') ? 'jKick' : it.btn === 'C' ? 'jHeavy' : 'jLight';
          this.startNormal(n, it.btn === 'B' ? 1.25 : 1);
        }
        if (this.grounded && this.sf > 2) { this.toNeutral(); this.land(); }
        break;
      default:
        this.neutralInput(it, opp);
    }
    if (this.riseTicks > 0) this.riseTicks--;
    this.frozenEvade = null; // Evade is a press edge, not a recovery buffer.
    if (this.state === 'down') {
      if (this.hp <= 0) { this.state = 'ko'; }
      else if (this.sf > 36) { this.state = 'getup'; this.sf = 0; this.invuln = 24; }
    }
    // physics
    if (!this.grounded || this.vy > 0) {
      this.vy += GRAV * (this.move?.floaty ? 0.6 : 1);
      this.y += this.vy;
      if (this.y <= 0) { this.y = 0; if (this.vy < 0) this.vy = 0; }
    }
    this.x += this.vx;
    this.z = Math.max(-STAGE_DEPTH, Math.min(STAGE_DEPTH, this.z + this.vz));
    if (this.grounded && !['dash', 'attack', 'knockdown'].includes(this.state)) this.vx *= 0.7;
    if (this.state === 'knockdown' && this.grounded) this.vx *= 0.8;
    this.x = Math.max(-STAGE_HALF, Math.min(STAGE_HALF, this.x));
    // weapon pickup
    if (this.disarmed && this.weaponDrop && this.grounded && Math.hypot(this.x - this.weaponDrop.x, this.z - this.weaponDrop.z) < 0.5 && this.free) {
      this.disarmed = false; this.game.onPickup(this);
    }
    this.frame = this.pickFrame();
  }

  runEvade() {
    const { travelFrames, distance } = EVADE[this.state];
    // Differences of smoothstep give fixed travel, then a stationary recovery.
    const progress = frame => { const t = Math.min(1, frame / travelFrames); return t * t * (3 - 2 * t); };
    const delta = this.evadeDir * distance * (progress(this.sf + 1) - progress(this.sf));
    this.vx = this.state === 'roll' ? this.facing * delta : 0;
    this.vz = this.state === 'dodge' ? delta : 0;
  }

  neutralInput(it, opp) {
    const g = this.grounded;
    if (!g) return;
    if (it.taunt && this.free) {
      this.state = 'taunt'; this.sf = 0; this.vx = 0; this.buffer = null;
      return;
    }
    const evade = it.evade ? it : this.frozenEvade;
    if (evade && this.free) {
      this.state = evade.depth || !evade.x ? 'dodge' : 'roll';
      this.evadeDir = Math.sign(evade.depth || evade.x || 1);
      this.sf = 0; this.buffer = null;
      return this.runEvade();
    }
    const want = it.btn ? it : this.buffer;
    // super
    if (want && want.superReq && this.raging && this.def.super) { this.buffer = null; return this.startSpecial(this.def.super, 2, true); }
    if (want && want.motion && want.btn !== 'HK') {
      const sp = this.def.specials.find(s => s.input === want.motion && (s.btn === 'S' ? want.btn !== 'D' : want.btn === 'D'));
      if (sp && !(this.buff('blind'))) { this.buffer = null; return this.startSpecial(sp, want.strength, false); }
    }
    if (it.dash > 0 && this.state !== 'dash') { this.state = 'dash'; this.sf = 0; this.game.fx.dust(this.x, 0, -this.facing, this.z); return; }
    if (it.dash < 0) { this.state = 'backstep'; this.sf = 0; this.vy = 4.5 / 60; this.vx = -this.facing * 5 / 60; return; }
    if (want && want.btn) {
      const rising = this.buffer?.rising && this.riseTicks > 0;
      this.buffer = null;
      if (want.btn === 'B' && rising) return this.startNormal('risingMid');
      const close = Math.abs(opp.z - this.z) < MELEE_DEPTH && Math.abs(opp.x - this.x) < 0.95 && opp.grounded && !['knockdown', 'down', 'getup'].includes(opp.state);
      if (want.btn === 'C' && want.x && close) return this.startNormal('throw');
      // A buffered heavy kick keeps the direction at the press, even across hitstop.
      if (want.btn === 'HK') return this.startNormal(want.down ? 'sweep' : want.x > 0 ? 'trackingStrike' : 'heavyKick');
      const cr = it.down;
      const n = cr ? { A: 'crLight', B: 'crMedium', C: 'crHeavy', D: 'crKick' }[want.btn] : { A: 'light', B: 'medium', C: 'heavy', D: 'kick' }[want.btn];
      return this.startNormal(n);
    }
    if (it.up) {
      this.state = 'jump'; this.sf = 0; this.airAttackUsed = false;
      this.vy = 10.4 / 60; this.vx = it.x * this.facing * 3.0 / 60 * this.speedMul();
      return;
    }
    if (it.down) { this.state = 'crouch'; this.vx = 0; return; }
    if (it.x || it.depth) {
      this.state = 'walk';
      const sp = (it.x > 0 ? this.def.stats.walk : this.def.stats.walk * 0.78) * this.speedMul();
      const depth = it.depth ?? 0;
      const diagonal = Math.max(1, Math.hypot(it.x, depth));
      this.vx = it.x * this.facing * sp / (60 * diagonal);
      this.vz = depth * this.def.stats.walk * this.speedMul() * .84 / (60 * diagonal);
      return;
    }
    this.state = 'idle';
  }

  toNeutral() {
    this.state = this.y > 0.01 ? 'jump' : 'idle'; this.sf = 0; this.move = null; this.countering = false;
    if (this.state === 'idle') this.vx = 0;
  }
  land() { this.game.fx.dust(this.x, 0, 0, this.z); this.game.audio.sfx('land', 0, .37); }

  // ------------------------------------------------------------- moves
  startNormal(name, dmgMul = 1) {
    const N = NORMALS[name], W = this.weapon;
    const slow = name === 'heavy' || name === 'crHeavy' ? W.speed : Math.round(W.speed / 2);
    const reach = (N.reach ?? W.reach * N.reachMul) * this.scale;
    const m = { ...N, name, normal: true, startup: Math.max(2, N.startup + slow), dmg: N.dmg * W.power * dmgMul,
      reach: [0.15, reach], hits: 1 };
    if (name === 'trackingStrike' && (this.disarmed || this.def.weapon === 'fists')) {
      m.kick = true; m.frames = NORMALS.heavyKick.frames;
    }
    if (name === 'throw' && this.def.weapon === 'fists') m.active = 4;
    if (this.disarmed && !m.kick && !['kick', 'crKick', 'jKick', 'throw'].includes(name)) m.dmg *= 0.75;
    this.begin(m);
  }

  startSpecial(sp, s, isSuper) {
    const W = this.weapon;
    const m = {
      name: sp.id, special: true, super: isSuper, def: sp, type: sp.type, frames: [sp.anim + '_w', sp.anim + '_s'],
      startup: sp.startup ?? 10, active: sp.active ?? 2, recovery: sp.recovery ?? 18,
      dmg: (sp.dmg ?? sp.proj?.dmg ?? 0), hits: sp.hits ?? 1, guard: sp.unblockable ? 'unblockable' : 'mid',
      reach: [0.1, (W.reach + 0.2) * this.scale], y: [0.0, 1.9], hs: 22, bs: 14, push: 0.9, stop: isSuper ? 16 : 10,
      knock: true, invulnTo: sp.invuln ?? 0, armor: !!sp.armor, guardBreak: !!sp.guardBreak, strength: s, effect: sp.effect,
      chip: true, hooks: {},
    };
    if (isSuper) {
      m.frames = ['super_w', 'super_s'];
      this.rage = 0; this.rageT = 0;
      this.game.superFlash(this, sp);
    }
    if (sp.usesFocus && this.focus) { m.dmg *= 1 + 0.35 * this.focus; m.usedFocus = this.focus; this.focus = 0; }
    const st = m.startup;
    switch (sp.type) {
      case 'projectile':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => this.game.spawnProjectile(this, sp.proj, s, isSuper, sp.returnWeapon);
        if (sp.selfDmg) m.hooks[st - 1] = () => this.hurtRaw(this.maxHp * sp.selfDmg);
        break;
      case 'song':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => { this.heal(this.maxHp * sp.heal); this.game.fx.notes(this); this.game.spawnProjectile(this, sp.proj, s, isSuper); };
        break;
      case 'rush':
        m.vx = pick(sp.dist, s) / m.active; m.through = !!sp.through;
        m.hitInterval = Math.max(2, Math.floor(m.active / m.hits));
        m.reach = [-0.2, (W.reach * 0.85 + 0.3) * this.scale];
        break;
      case 'leap':
        m.leap = { dist: pick(sp.dist, s) }; m.y = [-0.6, 1.6];
        m.hitInterval = Math.max(3, Math.floor(m.active / m.hits));
        break;
      case 'rising':
        m.rise = { vy: (sp.vy ?? 9) / 60, vx: (sp.vx ?? 1) / 60 }; m.y = [0.4, 2.5]; m.floaty = true;
        m.hitInterval = Math.max(3, Math.floor(m.active / m.hits)); m.launch = true;
        m.reach = [-0.1, (W.reach * 0.7 + 0.2) * this.scale];
        break;
      case 'counter':
        m.counter = [st, st + sp.window]; m.active = sp.window; m.dmg = 0; m.counterDmg = sp.dmg; m.counterAnim = sp.counterAnim;
        break;
      case 'buff':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => this.applyBuff(sp);
        break;
      case 'heal':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => { this.heal(this.maxHp * sp.amount); if (sp.regen) this.buffs.regen = { t: 4, mag: sp.regen }; this.game.fx.aura(this, sp.color ?? 0x88ffcc, 40); };
        break;
      case 'teleport':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => this.game.teleportBehind(this);
        break;
      case 'grab':
        m.active = 2; m.dmg = 0;
        m.contact = () => this.game.tryGrab(this, sp);
        break;
      case 'shout':
        m.active = 1; m.dmg = 0;
        m.contact = () => this.game.shout(this, sp);
        break;
      case 'pillar':
        m.active = 1; m.dmg = 0;
        m.hooks[st] = () => { this.game.spawnPillar(this, sp); if (sp.selfDmg) this.hurtRaw(this.maxHp * sp.selfDmg); };
        break;
      case 'breath':
        m.breath = { range: sp.range, color: sp.color, dragon: sp.dragon }; m.reach = [0.2, sp.range];
        m.y = [0.3, 1.9]; m.hitInterval = Math.max(3, Math.floor(m.active / m.hits));
        if (sp.selfDmg) m.hooks[st] = () => this.hurtRaw(sp.selfDmg);
        break;
    }
    if (isSuper && m.dmg) m.unblockable = !!sp.unblockable;
    this.begin(m);
    const si = this.def.specials.indexOf(sp);
    this.game.audio.voice(this.def.id, isSuper ? 'super' : `special${Math.max(0, si)}`, this.side);
    this.afterimage = isSuper ? 60 : 20;
  }

  begin(m) {
    m.total = m.startup + m.active + m.recovery;
    this.move = m; this.mf = 0; this.state = 'attack'; this.sf = 0; this.hitCount = 0; this.lastHitF = -99;
    this.hitDone = false; this.hitDoneFrame = -1;
    if (!m.air) this.vx = 0;
    if (!m.special && !m.super) this.game.audio.voice(this.def.id, m.heavy ? 'heavy' : 'attack', this.side, m.heavy ? 0.85 : 0.4);
  }

  // a slash that made contact (hit or guard) can be cancelled into a special or the super, early in its recovery
  cancelInto(it) {
    const m = this.move, want = it.motion || it.superReq ? it : this.buffer;
    if (!want || !m?.normal || m.heavy || m.air || m.name === 'throw' || this.hitCount === 0 || this.disarmed) return false;
    if (this.mf > m.startup + m.active + 8) return false;
    if (want.superReq && this.raging && this.def.super) { this.buffer = null; this.startSpecial(this.def.super, 2, true); return true; }
    if (!want.motion || want.btn === 'HK' || this.buff('blind')) return false;
    const sp = this.def.specials.find(s => s.input === want.motion && (s.btn === 'S' ? want.btn !== 'D' : want.btn === 'D'));
    if (!sp) return false;
    this.buffer = null; this.game.fx.aura?.(this, sp.color ?? 0xffffff, 12);
    this.startSpecial(sp, want.strength, false);
    return true;
  }

  runMove(opp) {
    const m = this.move; const f = ++this.mf;
    if (m.def?.anim === 'iai' && f === Math.max(1, m.startup - 7)) this.game.audio.sfx('drawSteel', 0, .52);
    if (f === Math.max(1, m.startup - 3) && !m.breath && m.dmg && !m.counter) {
      const swing = swingSound(this, m);
      if (swing) this.game.audio.sfx(swing, 0, m.heavy || m.super ? .81 : .56);
    }
    if (f === m.startup + 1 && m.breath) this.game.audio.sfx(m.breath.dragon ? 'dragonBreath' : 'fireball');
    if (m.hooks?.[f]) m.hooks[f]();
    if (m.invulnTo && f <= m.invulnTo) this.invuln = Math.max(this.invuln, 1);
    const act = f > m.startup && f <= m.startup + m.active;
    this.countering = !!(m.counter && f >= m.counter[0] && f <= m.counter[1]);
    if (m.vx && act) this.vx = this.facing * m.vx * this.speedMul();
    else if (m.vx && f === m.startup + m.active + 1) this.vx = 0;
    if (m.rise && f === m.startup + 1) { this.vy = m.rise.vy; this.vx = this.facing * m.rise.vx; }
    if (m.leap && f === m.startup + 1) {
      const t = 2 * (8.5 / 60) / -GRAV;
      this.vy = 8.5 / 60; this.vx = this.facing * m.leap.dist / t;
    }
    if (m.breath && act && f % 3 === 0) this.game.fx.breath(this, m.breath);
    if (m.air && this.grounded && f > 2) { this.toNeutral(); this.land(); return; }
    // airborne specials: recover on landing
    if ((m.rise || m.leap) && f > m.startup + 2) {
      if (this.grounded) {
        if (m.leap && !m.landed) { m.landed = true; this.game.fx.quake(this.x, m.def?.color ?? 0xaaaaaa, this.z); this.game.shake(10); }
        if (f > m.startup + m.active) { this.vx = 0; if (f >= m.total) this.toNeutral(); return; }
      } else if (f >= m.total) { this.mf = m.total - 1; return; }   // hold recovery until landing
    }
    if (f >= m.total) this.toNeutral();
  }
  isActive() {
    const m = this.move; if (!m || this.state !== 'attack' || !m.dmg) return false;
    const f = this.mf;
    if (m.leap) return f > m.startup && this.vy < 0.02 && (f <= m.startup + m.active + 30) && this.hitCount < m.hits;
    return f > m.startup && f <= m.startup + m.active && this.hitCount < m.hits && (f - this.lastHitF >= (m.hitInterval ?? 99));
  }
  hitbox(depthGap = 0) {
    const m = this.move;
    const r = m.reach, s = this.scale;
    // Elliptical sweep: reaching farther across lanes costs forward reach.
    const arc = m.depthArc ? Math.sqrt(Math.max(0, 1 - (depthGap / m.depthArc) ** 2)) : 1;
    const xa = this.x + this.facing * r[0] * arc, xb = this.x + this.facing * r[1] * arc;
    return { x0: Math.min(xa, xb), x1: Math.max(xa, xb), y0: this.y + m.y[0] * s, y1: this.y + m.y[1] * s };
  }

  applyBuff(sp) {
    const b = sp.buff;
    if (b.kind === 'focus') { this.focus = Math.min(b.stacks, this.focus + 1); this.buffs.focus = { t: b.dur, mag: this.focus }; }
    else this.buffs[b.kind] = { t: b.dur, mag: b.mag ?? 1 };
    if (b.kind === 'armor') this.armorT = b.dur * 60;
    this.game.fx.aura(this, sp.color ?? 0xffffff, 45);
    this.game.popup(this, sp.name, sp.color);
  }

  heal(n) { this.hp = Math.min(this.maxHp, this.hp + n); this.game.fx.healNumbers?.(this, n); }
  hurtRaw(n) { this.hp = Math.max(1, this.hp - n); }

  blocking(guard) {
    if (guard === 'unblockable' || guard === 'throw') return false;
    const canState = ['idle', 'walk', 'crouch', 'blockstun'].includes(this.state);
    if (!canState || !this.grounded) return false;
    if (this.intent.x >= 0 && this.state !== 'blockstun') return false;
    if (this.state === 'blockstun' && this.intent.x >= 0) return false;
    const crouch = this.intent.down;
    if (guard === 'low' && !crouch) return false;
    if (guard === 'high' && crouch) return false;
    this.crouchGuard = crouch;
    return true;
  }

  // ------------------------------------------------------------- sprite frame selection
  pickFrame() {
    const st = this.state, sf = this.sf;
    if (st === 'attack') {
      const m = this.move;
      if (this.disarmed && m.normal && !m.kick && !['kick', 'crKick', 'jKick', 'throw'].includes(m.name)) {
        // bare-handed fallback uses the grab / kick frames
        return this.mf <= m.startup ? 'grab_w' : 'grab_s';
      }
      if (m.counter) return this.countering ? m.frames[0] : m.frames[1];
      if (m.normal && m.name === 'light') return 'light';
      const strikeAt = m.startup - Math.min(3, Math.floor(m.startup / 3));
      if (this.mf <= strikeAt) return m.frames[0];
      if (m.rise && this.mf > m.startup + m.active && !this.grounded) return 'jump';
      if (m.type === 'rush' && m.hits > 2 && this.mf > m.startup && this.mf <= m.startup + m.active) {
        return Math.floor(this.mf / 4) % 2 ? m.frames[1] : m.frames[0];
      }
      if (this.mf > m.total - 5) return this.grounded ? 'idle' : 'jump';
      return m.frames[1];
    }
    switch (st) {
      case 'idle': case 'intro': return Math.floor(this.game.time * 1.6 + this.side) % 2 ? 'idle2' : 'idle';
      case 'walk': {
        const seq = ['walk1', 'walk2', 'walk3', 'walk4'];
        const i = Math.floor(sf / 8) % 4;
        return seq[this.intent.x > 0 ? i : 3 - i];
      }
      case 'crouch': return 'crouch';
      case 'jump': return 'jump';
      case 'dash': return 'walk1';
      case 'backstep': return 'jump';
      case 'graspHold': return 'grab_s';
      case 'grasped': return 'hit';
      case 'blockstun': return this.crouchGuard ? 'cblock' : 'block';
      case 'hitstun': case 'stunned': return 'hit';
      case 'knockdown': return this.vy > 0 ? 'hit' : 'down';
      case 'down': case 'ko': return 'down';
      case 'getup': return sf < 12 ? 'crouch' : 'idle';
      case 'win': return 'victory';
    }
    return 'idle';
  }
}
