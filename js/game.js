// A match: two fighters, rounds, hit resolution, projectiles, supers, disarms, camera and events.
import * as THREE from 'three';
import { Fighter, STAGE_HALF, MELEE_DEPTH } from './fighter.js';
import { createFighterVisual } from './live-fighter.js';
import { restoreOpponentGaze, applyOpponentGaze } from './anim/opponent-gaze.js';
import { restoreStandingBack, applyStandingBack } from './anim/standing-back.js';
import { restoreEquippedStance, applyEquippedStance } from './anim/sachiko-equipped-stance.js';
import { restoreYasurugiChestCap, applyYasurugiChestCap } from './anim/yasurugi-chest-cap.js';
import { CommandReader } from './input.js';
import { AI } from './ai.js';
import { attackMaterial, guardSound, impactSound, releaseSound } from './audio.js';
import { settings } from './settings.js';
import { Rng } from './rng.js';

const TAUNT_TICKS = 60;
const LENS_SHIFT = 0.19;   // share of the screen height the view is shifted down (see render)
const overlap = (a, b) => a && b && a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0;
const pick = (v, s) => Array.isArray(v) ? v[Math.min(s, v.length - 1)] : v;
export const GRASP_HOLD_TICKS = 45;
export const GRASP_BREAK_TICKS = 10;

export class Match {
  constructor(opts, ctx) {
    this.opts = { rounds: 2, timer: 60, difficulty: 2, ...opts };
    Object.assign(this, ctx);   // scene, camera, fx, audio, hud, input, events
    this.rng = new Rng(opts.seed);   // seeded stream: Match + both AI (ADR-007)
    this.time = 0;
    this.f = [new Fighter(opts.p1, 1, this), new Fighter(opts.p2, 2, this)];
    this.sprites = this.f.map((f,i) => createFighterVisual(f,this.scene,this.visuals.views[i]));
    this.readers = [new CommandReader(), new CommandReader()];
    this.ai = [opts.cpu?.[1] ? new AI(this, 0, opts.difficulty) : null, opts.cpu?.[2] ? new AI(this, 1, opts.difficulty) : null];
    this.projectiles = []; this.pillars = []; this.drops = [];
    this.round = 1; this.hitstop = 0; this.freeze = 0; this.slow = 0; this.shakeT = 0; this.shakeMag = 0;
    this.camX = 0; this.camZ = 12.6; this.camDepth = 0;
    this.over = false;
    // training dojo: player 1's input history and the frame data of their last move
    this.train = this.opts.training ? { hist: [], info: null, lastMove: null, last: '', combo: 0, comboDmg: 0, t: 0, dummy: 'none', dummyT: 0, boxes: false } : null;
    this.startRound();
  }

  emit(type, data) { this.events?.(type, data); }

  // Choose the gesture even when voices are disabled or not decoded yet. Both
  // languages ship two intro lines per fighter except the Silent Blade's one.
  speakIntro(f) {
    const index = Math.floor(this.rng.next() * (f.def.id === 'yasurugi' ? 1 : 2));
    f.emoteCue = { kind: 'intro', index, startFrame: f.sf };
    return this.audio.voice(f.def.id, 'intro', f.side, 1, index) ?? 0;
  }

  startRound() {
    this.grasp = null;
    for (const p of this.projectiles) this.scene.remove(p.mesh);
    for (const d of this.drops) this.scene.remove(d.mesh);
    this.projectiles = []; this.pillars = []; this.drops = [];
    this.f[0].reset(-2.2); this.f[1].reset(2.2);
    for (const f of this.f) f.emoteCue = null;
    this.phase = 'intro'; this.pf = 0; this.clock = this.opts.timer;
    this.hud.victoryOff?.();
    const final = this.f.every(f => f.wins === this.opts.rounds - 1) && this.opts.rounds > 1;
    const NUM = ['壱', '弐', '参', '肆', '伍', '陸', '漆'];
    this.hud.stamp?.(final ? '決' : NUM[this.round - 1] ?? this.round, final ? 'Final Round' : `Round ${this.round}`);
    this.firstBlood = false; this.combo = [0, 0];
    this.audio.sfx('taiko');
    this.fightFrame = 100;
    this.replyFrame = 0;
    if (this.round === 1) {
      const seconds = this.speakIntro(this.f[0]);
      this.replyFrame = Math.max(16, Math.ceil(seconds * 60) + 9);
      this.fightFrame = Math.max(100, this.replyFrame + 35);
    }
    this.emit('roundStart', { round: this.round });
  }

  // ---------------------------------------------------------------- main step (60 Hz)
  step() {
    this.time += 1 / 60;
    // players' sticks and buttons are read every frame, hitstop included: a motion or a press made during the
    // freeze is kept in the fighter's buffer and comes out on the first frame they can act (cancels, punishes)
    const human = this.readHumans();
    if (this.train) { this.trainInput(human[0]); if (this.train.dummy !== 'none' && human[1]) human[1] = this.dummyIntent(); }
    const held = () => {
      this.f.forEach((f, i) => {
        if (this.grasp) {
          if (f === this.grasp.att && human[i]?.btn === 'C') this.grasp.press = human[i];
          if (f === this.grasp.def && human[i]?.btn === 'A') this.grasp.breakPress = true;
          return; // Never leak buttons pressed while attached into the neutral buffer.
        }
        if (human[i]) f.sampleButtons(human[i], true);
        if (human[i]?.evade && this.phase === 'fight') f.frozenEvade = human[i];
      });
      this.render();
    };
    if (this.freeze > 0) { this.freeze--; return held(); }
    if (this.hitstop > 0) { this.hitstop--; return held(); }
    if (this.slow > 0) { this.slow--; if (this.slow % 3) return held(); }
    this.pf++;
    if (this.phase === 'intro') {
      if (this.pf === this.replyFrame) {
        this.f[0].emoteCue = null;
        const seconds = this.speakIntro(this.f[1]);
        this.fightFrame = Math.max(100, this.pf + Math.ceil(seconds * 60) + 35);
      }
      if (this.pf === this.fightFrame - 30) { this.hud.announce('参る！ Fight!', 'fight'); this.audio.sfx('fight'); }
      if (this.pf >= this.fightFrame) {
        this.phase = 'fight'; this.pf = 100;
        for (const f of this.f) { f.emoteCue = null; f.toNeutral(); }
      }
    }
    if (this.phase === 'fight' && this.pf % 60 === 0 && this.opts.timer > 0 && !this.opts.training) {
      this.clock--; if (this.clock <= 0) return this.timeUp();
    }
    // intents
    const intents = this.f.map((f, i) => {
      if (this.phase !== 'fight') return { x: 0 };
      if (this.ai[i]) return this.ai[i].think();
      return human[i];
    });
    if (this.opts.training) for (const f of this.f) { if (f.hp < f.maxHp && f.state === 'idle') f.hp = Math.min(f.maxHp, f.hp + 8); if (this.opts.training === 'rage') { f.rage = 100; if (!f.raging) f.rageT = 600; } }
    const [a, b] = this.f;
    a.update(intents[0], b); b.update(intents[1], a);
    // a body hitting the floor: a burst of dust and a thud in the camera
    for (const f of this.f) {
      if (f.prevState === 'knockdown' && (f.state === 'down' || f.state === 'ko')) {
        for (let k = 0; k < 3; k++) this.fx.dust(f.x + (k - 1) * 0.35, 0, (k - 1) * 0.8, f.z);
        this.shake(f.hp <= 0 ? 9 : 4);
      }
      // a move that starts on the first frames out of guard / hit / wake-up is a reversal
      if (f.state === 'attack' && ['blockstun', 'hitstun', 'getup', 'stunned'].includes(f.prevState)) f.reversalMove = f.move;
      f.prevState = f.state;
    }
    if (this.combo) this.f.forEach((f, i) => { if (!['hitstun', 'knockdown', 'stunned', 'down', 'ko'].includes(this.f[1 - i].state) && this.combo[i]) { this.combo[i] = 0; this.hud.comboEnd?.(i + 1); } });
    this.faceEachOther();
    if (this.grasp) this.updateGrasp();
    this.pushApart();
    // Grabs and shouts, like melee, must see both fighters' current positions and i-frames.
    for (const f of this.f) if (f.state === 'attack' && f.mf === f.move.startup) f.move.contact?.();
    this.resolveHits();
    this.updateProjectiles();
    this.updatePillars();
    // Entry is tick one (sf 0). Keep even the final tick vulnerable until every contact resolves.
    for (const f of this.f) if (f.state === 'taunt' && (this.phase !== 'fight' || f.sf + 1 >= TAUNT_TICKS)) {
      if (this.phase === 'fight') this.gainRage(f, 15);
      f.toNeutral();
    }
    for (const f of this.f) if (f.raging && this.pf % 2 === 0) this.fx.rageFlame(f);
    for (const f of this.f) if (f.state === 'attack' && f.move && f.mf === f.move.startup + 1 && f.move.dmg && !f.move.breath && !f.move.kick && f.move.guard !== 'throw') {
      const m = f.move; this.fx.slash(f, m.super ? (m.def.color ?? 0xffffff) : m.special ? (m.def.color ?? 0xe8f0ff) : 0xffffff, m.heavy || m.super, m.crouch || m.guard === 'low', m.name === 'heavy' || m.name === 'jHeavy' ? -0.8 * a.facing : 0);
    }
    if (this.train) {
      const f = this.f[0];
      if (f.state === 'attack' && f.move && f.move !== this.train.lastMove) {
        const m = f.move; this.train.lastMove = m;
        this.train.info = { name: m.special ? (m.def?.name ?? m.name) : m.name, startup: m.startup + 1, active: m.active, recovery: m.recovery, onBlock: null, onHit: null, dmg: 0 };
      }
      if (!['hitstun', 'knockdown', 'stunned', 'down'].includes(this.f[1].state) && this.f[1].state !== 'ko') this.train.comboEnded = true;
    }
    if (this.phase === 'ko') this.koStep();
    this.render();
  }
  trainInput(it) {
    const T = this.train; T.t++;
    if (!it) return;
    const ARROW = { 1: '↙', 2: '↓', 3: '↘', 4: '←', 5: '●', 6: '→', 7: '↖', 8: '↑', 9: '↗' };
    const tok = ARROW[it.dir ?? 5] + (it.taunt ? ' A+B' : it.btn ? ' ' + it.btn : '') + (it.evade ? ' Evade' + (it.depth ? it.depth > 0 ? ' near' : ' far' : '') : '');
    if (tok !== T.last || it.btn) {
      T.hist.unshift({ tok, f: 0 }); if (T.hist.length > 16) T.hist.pop(); T.last = tok;
    } else if (T.hist[0]) T.hist[0].f++;
  }
  // advantage = frames the defender is still stuck minus frames the attacker still needs to recover
  trainFrames(att, def, m, blocked, dmg, wasHurt) {
    const T = this.train; if (!T || att.side !== 1 || !T.info || !m) return;
    const left = Math.max(0, (m.total ?? 0) - att.mf);
    const adv = def.state === 'knockdown' ? 'KD' : (def.stun ?? 0) - left;
    if (blocked) T.info.onBlock = adv; else T.info.onHit = adv;
    if (!blocked) {
      if (!wasHurt || T.comboEnded) { T.combo = 0; T.comboDmg = 0; }
      T.combo++; T.comboDmg += dmg; T.comboEnded = false; T.info.dmg = Math.round(dmg);
    }
  }

  readHumans() {
    const inp = this.input;
    return this.f.map((f, i) => {
      if (this.ai[i]) return null;
      const p = i + 1;
      const pressed = { A: inp.pressed(p, 'A'), B: inp.pressed(p, 'B'), C: inp.pressed(p, 'C'), D: inp.pressed(p, 'D'), evade: inp.pressed(p, 'evade') };
      const intent = this.readers[i].read(inp.cur[p], pressed, f.facing);
      // While held, the A edge is the only legal button, even in a chord.
      if (f.state === 'grasped' && pressed.A) intent.btn = 'A';
      return intent;
    });
  }
  // Training dummy behavior: synthesize a pad state and run it through the side-2 reader,
  // so the dummy gets the same facing-relative intent a real controller would produce.
  dummyIntent() {
    const T = this.train; T.dummyT++;
    const d = T.dummyT, beh = T.dummy, f = this.f[1], opp = this.f[0];
    const cur = { depth: 0, up: false, down: false, left: false, right: false,
      A: false, B: false, C: false, D: false, HK: false, evade: false, start: false,
      costume: false, back: false, hkPressed: false };
    const pressed = { A: false, B: false, C: false, D: false, evade: false };
    const away = f.x >= opp.x; // hold the direction that walks away from the opponent = guard
    if (beh === 'crouch') cur.down = true;
    else if (beh === 'block') {
      // Crouch guard: down+back is stationary (blocking() allows crouch/walk/idle, not backstep).
      // Guards mid and low; high attacks correctly beat it, like a real training dummy.
      cur.down = true;
      if (Math.abs(opp.x - f.x) < 2.6 || opp.state === 'attack') { if (away) cur.right = true; else cur.left = true; }
    }
    else if (beh === 'jump') { if (d % 150 < 8) cur.up = true; }
    else if (beh === 'attack') { if (d % 70 === 1) { cur.A = true; pressed.A = true; } }
    return this.readers[1].read(cur, pressed, f.facing);
  }
  faceEachOther() {
    const [a, b] = this.f;
    for (const [f, o] of [[a, b], [b, a]]) {
      if ((f.free || f.state === 'intro') && f.grounded) f.facing = o.x >= f.x ? 1 : -1;
    }
  }
  pushApart() {
    if (this.grasp) return;
    const [a, b] = this.f;
    const through = (f) => f.state === 'attack' && f.move?.through && f.mf > f.move.startup && f.mf <= f.move.startup + f.move.active;
    if (through(a) || through(b)) return;
    if (['down', 'ko'].includes(a.state) || ['down', 'ko'].includes(b.state)) return;
    const dx = b.x - a.x;
    const min = Math.sqrt(Math.max(0, .55 ** 2 - (b.z - a.z) ** 2));
    if (Math.abs(dx) < min && Math.abs(a.y - b.y) < 1.3) {
      const push = (min - Math.abs(dx)) / 2 * (dx >= 0 ? 1 : -1);
      a.x -= push; b.x += push;
      for (const f of this.f) f.x = Math.max(-STAGE_HALF, Math.min(STAGE_HALF, f.x));
    }
    // keep both on screen
    const span = 8.4;
    if (b.x - a.x > span) { const c = (a.x + b.x) / 2; a.x = c - span / 2; b.x = c + span / 2; }
    if (a.x - b.x > span) { const c = (a.x + b.x) / 2; b.x = c - span / 2; a.x = c + span / 2; }
  }

  // ---------------------------------------------------------------- hits
  resolveHits() {
    const [a, b] = this.f;
    const dz = Math.abs(a.z - b.z);
    const reaches = (att, def) => att.isActive() && dz < (att.move.depthArc ?? MELEE_DEPTH) &&
      overlap(att.hitbox(dz), def.hurtbox(att.move));
    const aAct = reaches(a, b), bAct = reaches(b, a);
    // A strike interrupts a reaching hand. Simultaneous grabs cannot pick a winner by player slot.
    const aGrab = aAct && a.move.name === 'throw', bGrab = bAct && b.move.name === 'throw';
    if (aGrab || bGrab) {
      if (aGrab && bGrab) { a.hitCount++; b.hitCount++; return; }
      if (aGrab && bAct) return this.hit(b, a, b.move);
      if (bGrab && aAct) return this.hit(a, b, a.move);
      return this.catchGrasp(aGrab ? a : b, aGrab ? b : a);
    }
    // sword clash: both armed attacks meet on the same frame
    if (aAct && bAct && !a.disarmed && !b.disarmed && a.move.normal && b.move.normal && !a.move.kick && !b.move.kick && a.def.weapon !== 'fists' && b.def.weapon !== 'fists') {
      return this.clash();
    }
    const bMove = b.move;
    if (aAct) this.hit(a, b, a.move);
    if (bAct && bMove && b.state === 'attack') this.hit(b, a, bMove);
  }

  catchGrasp(att, def) {
    if (this.phase !== 'fight' || !def.grounded || def.invuln || ['knockdown','down','getup','ko'].includes(def.state)) return;
    const gap = (def.x - att.x) * att.facing;
    if (gap <= 0 || gap >= .95) return;
    this.grasp = {att, def};
    att.state = 'graspHold'; def.state = 'grasped'; def.move = null;
    for (const f of [att, def]) {
      f.sf = 0; f.y = f.vx = f.vy = f.vz = 0; f.buffer = null; f.countering = false; f.frame = f.pickFrame();
    }
    this.alignGrasp(att, def);
  }

  alignGrasp(att, def) {
    // Slide the pair together at a wall rather than clamping the victim onto the attacker.
    const offset = att.facing * .56;
    def.x = Math.max(-STAGE_HALF, Math.min(STAGE_HALF, att.x + offset));
    att.x = def.x - offset; def.z = att.z; def.facing = -att.facing;
  }

  updateGrasp() {
    const {att, def} = this.grasp;
    if (att.state !== 'graspHold' || def.state !== 'grasped') return this.breakGrasp();
    this.alignGrasp(att, def);
    // Both fighters have updated: the defender wins simultaneous decisions, even out of hitstop.
    if (def.sf <= GRASP_BREAK_TICKS && (def.intent.btn === 'A' || this.grasp.breakPress)) {
      this.breakGrasp();
      this.popup(def, 'Throw Break!');
      this.emit('throwBreak', { attacker: att.def.id, defender: def.def.id, side: def.side });
      return;
    }
    const press = att.intent.btn === 'C' ? att.intent : this.grasp.press;
    if (!press) {
      if (att.sf >= GRASP_HOLD_TICKS) this.breakGrasp();
      return;
    }
    this.grasp = null;
    const dir = Math.sign(press.x) || 1;
    if (dir < 0) [att.x, def.x] = [def.x, att.x]; // pivot around the pair, including at a wall
    att.facing *= dir; def.facing = -att.facing;
    const m = att.move;
    m.graspRelease = dir; m.launch = true;
    att.state = 'attack'; att.mf = m.startup + m.active; att.sf = att.mf;
    this.hit(att, def, m);
    if (def.state === 'knockdown') { def.vx = att.facing * 6 / 60; def.vy = 6 / 60; }
    att.frame = att.pickFrame(); def.frame = def.pickFrame();
  }

  breakGrasp() {
    if (!this.grasp) return;
    for (const f of [this.grasp.att, this.grasp.def]) {
      // Directions/buttons sampled while attached must not arm a neutral move.
      this.readers[f.side - 1] = new CommandReader();
      f.buffer = f.frozenEvade = null;
      if (f.state === 'graspHold' || f.state === 'grasped') {
        f.toNeutral(); f.frame = f.pickFrame();
      }
    }
    this.grasp = null;
  }

  clash() {
    const [a, b] = this.f;
    const mx = (a.x + b.x) / 2, z = (a.z + b.z) / 2;
    this.fx.sparks(mx, 1.3, 0xffffff, 50, 9, z); this.fx.ring(mx, 1.3, 0xffffff, 3, .4, z);
    this.fx.impact(mx, 1.3, 1, { z, color: 0xfff4c0, heavy: true, block: true }); this.fx.impact(mx, 1.3, -1, { z, color: 0xfff4c0, block: true });
    const clashSound = [a,b].some(f => attackMaterial(f, f.move) === 'wood') ? 'woodGuard' : 'clang';
    this.audio.sfx(clashSound); this.hitstop = 18; this.shake(8); this.punch = 0.6; this.hud.flash(0.3);
    this.hud.announce('鍔迫り合い Clash!', 'small');
    for (const f of this.f) { f.toNeutral(); f.state = 'blockstun'; f.stun = 16; f.vx = -f.facing * 5 / 60; }
    this.emit('clash', {});
  }

  hit(att, def, m, proj = null) {
    if (!m || this.phase === 'ko') return;
    const wasHurt = ['hitstun', 'knockdown', 'stunned'].includes(def.state);
    const toss = !proj && !!m.graspRelease;
    if (!proj && att.hitDoneFrame === att.mf) return;
    const pos = { x: (proj ? proj.x : def.x + Math.sign(att.x - def.x || def.facing) * 0.16), y: proj ? proj.y : def.y + 1.15 * def.scale };
    // A lingering projectile has its own contact ledger; don't spend the new grab's catch.
    if (!proj || att.move?.guard !== 'throw') {
      att.hitCount++; att.lastHitF = att.mf; att.hitDoneFrame = att.mf;
    }
    if (def.invulnAgainst(proj ? null : m) > 0 || def.state === 'ko') return;
    // counter stances (Razor's Edge, Kakita's First Stance, Wolf's Bite, When the Veil Moves)
    if (def.countering && !proj) return this.counterStrike(def, att);
    if (def.countering && proj && def.move?.def?.id === 'razor') { this.popup(def, 'Evaded'); proj.dead = true; return; }
    if (!toss && def.state !== 'taunt' && def.buff('evade') && !m.super && this.rng.next() < def.buff('evade').mag) { this.popup(def, 'Evade!'); def.afterimage = 12; return; }
    const dir = Math.sign(def.x - (proj ? proj.x - proj.vx : att.x)) || att.facing;
    const material = attackMaterial(att, m, proj);
    // guard
    if (def.blocking(m.guard) && !m.unblockable) {
      if (m.guardBreak) {
        def.toNeutral(); def.state = 'stunned'; def.stun = 45; this.popup(def, 'Guard Break!', 0xffd34a);
        this.fx.sparks(pos.x, pos.y, 0xffd34a, 40, 8, def.z); this.audio.sfx('break'); this.hitstop = 10;
        return;
      }
      def.state = 'blockstun'; def.sf = 0; def.stun = m.bs ?? 12; def.vx = dir * (m.push ?? 0.8) * 4 / 60;
      if (m.special || m.super) def.hurtRaw(Math.max(2, this.damageOf(att, def, m) * 0.12));
      def.rage = Math.min(100, def.rage + 2);
      this.fx.impact(pos.x - dir * 0.15, pos.y, -dir, { z: def.z, color: 0x9ad0ff, block: true, heavy: m.heavy || m.special });
      this.shakeHit(def, 4);
      this.audio.sfx(guardSound(material, def)); this.hitstop = Math.max(this.hitstop, 5);
      if (att.state === 'attack' && !proj) att.vx = -att.facing * 1.5 / 60;
      for (const ai of this.ai) ai?.noteBlock?.(def);
      if (!proj) this.trainFrames(att, def, m, true, 0, wasHurt);
      this.emit('block', { attacker: att.def.id, defender: def.def.id });
      return;
    }
    // damage
    let dmg = this.damageOf(att, def, m);
    const counterHit = def.state === 'attack' && def.mf <= (def.move?.startup ?? 0);
    if (counterHit) dmg *= 1.25;
    const armored = !toss && (def.buff('armor') || (def.state === 'attack' && def.move?.armor && def.mf <= def.move.startup + def.move.active));
    if (armored && def.buff('armor')) dmg *= def.buff('armor').mag;
    def.hp = Math.max(0, def.hp - dmg);
    def.flash = 4;
    def.combo = (def.combo || 0) + 1;
    this.gainRage(def, dmg * 0.3);
    // effects
    const heavy = m.heavy || m.super || dmg > 120;
    const bladed = !m.kick && !toss && att.def.weapon !== 'fists' && !att.disarmed && !proj;
    this.fx.impact(pos.x, pos.y, dir, { z: def.z, color: m.def?.color ?? 0xfff0b0, heavy, cut: bladed || !!m.super });
    if (bladed) this.fx.blood(pos.x, pos.y, dir, heavy ? 64 : 26, def.z);
    this.punch = Math.max(this.punch ?? 0, heavy ? 1 : 0.35);
    this.shakeHit(def, heavy ? 10 : 6);
    const spr = this.sprites.find(s => s.f === def);
    const hasPlates = spr?.breakable?.some(([,section]) => section.visible);
    this.audio.sfx(impactSound(material, heavy, armored), 0, proj && material === 'element' ? .42 : 1);
    if (!armored && material !== 'element' && hasPlates) this.audio.sfx('armorHit', 0, .32);
    if (def.hp > 0) this.audio.voice(def.def.id, 'hurt', def.side, heavy ? 0.9 : 0.45);
    // battle damage: pieces fly on heavy hits, a big burst as damage crosses each quarter (armor coming off)
    const before = (def.dmgTaken ?? 0) / (def.maxHp * 1.6);
    def.dmgTaken = (def.dmgTaken ?? 0) + dmg;
    const after = def.dmgTaken / (def.maxHp * 1.6);
    if (spr) {
      if (!spr.usesGarmentLayers && Math.floor(after * 4) > Math.floor(before * 4)) {
        spr.burst?.(12, 1.3);
        if (hasPlates) this.audio.sfx('break', 3, .57);
      }
      else if (heavy && !spr.usesGarmentLayers) spr.burst?.(4, 1);
      if (dmg>0 && (heavy || m.name==='crHeavy' || m.name==='jHeavy' || m.name==='throw')) spr.wearDamage?.(undefined, proj?.sourceMove ?? m);
    }
    this.hitstop = Math.max(this.hitstop, (m.stop ?? 8) + (heavy ? 6 : 0) + (counterHit ? 4 : 0));
    if (heavy) { this.shake(heavy && m.super ? 14 : 8); this.hud.flash(m.super ? 0.7 : 0.35); }
    this.input.rumble(def.side, heavy ? 0.8 : 0.4, heavy ? 220 : 90);
    this.input.rumble(att.side, 0.3, 60);
    // effects carried by the move
    const eff = m.effect || proj?.effect;
    if (eff?.poison) def.buffs.poison = { t: eff.poison, mag: 1 };
    if (eff?.blind) { def.buffs.blind = { t: eff.blind, mag: 1 }; this.popup(def, 'Blinded'); }
    if (eff?.text) this.popup(def, eff.text, 0xffd34a);
    // disarm on a landed super (Samurai Shodown weapon break)
    if (m.super && def.def.weapon !== 'fists' && !def.disarmed && def.hp > 0) this.disarm(def);
    if (this.grasp && (!armored || m.super || def.hp <= 0)) this.breakGrasp();
    if (def.hp <= 0) return this.ko(att, def, m);
    if (armored && !m.super && def.state !== 'taunt') { this.emit('hit', { attacker: att.def.id, defender: def.def.id, dmg }); return; }
    def.move = null; def.countering = false;
    if (eff?.pull && proj) { def.x = att.x + att.facing * 0.9; def.z = att.z; }
    if (eff?.stun) { def.state = 'stunned'; def.stun = eff.stun; def.sf = 0; }
    else if (m.knock || m.launch || !def.grounded || heavy && m.special) {
      def.state = 'knockdown'; def.sf = 0; def.vy = (m.launch ? 7 : 4.5) / 60; def.vx = dir * 3.2 / 60;
    } else {
      def.visualHitRole = m.guard==='low' ? 'low-reaction' : heavy && !proj ? 'side-reaction' : 'standing-reaction';
      def.state = 'hitstun'; def.sf = 0; def.stun = m.hs ?? 16; def.vx = dir * (m.push ?? 0.8) * 4 / 60;
      // Presentation cue only. Record the incoming side before either fighter moves.
      def.visualHeadHit = {x:proj?.x ?? att.x, z:proj?.z ?? att.z, ticks:def.stun, heavy:!!heavy, kick:!!m.kick, projectile:!!proj};
    }
    if (!proj) this.trainFrames(att, def, m, false, dmg, wasHurt);
    const ci = att.side - 1;
    this.combo[ci] = wasHurt ? this.combo[ci] + 1 : 1;
    if (this.combo[ci] >= 2) this.hud.comboCount?.(att.side, this.combo[ci]);
    if (!this.firstBlood) { this.firstBlood = true; this.hud.callout?.(att.side, '先手', 'First Strike'); }
    else if (att.reversalMove && att.reversalMove === att.move && !proj) { this.hud.callout?.(att.side, '返し', 'Reversal'); att.reversalMove = null; }
    else if (counterHit) this.hud.callout?.(att.side, '迎撃', 'Counter Hit');
    this.emit('hit', { attacker: att.def.id, defender: def.def.id, dmg: Math.round(dmg), move: m.name, super: !!m.super });
  }

  gainRage(f, amount) {
    if (f.raging) return;
    f.rage = Math.min(100, f.rage + amount);
    if (f.rage < 100) return;
    f.rageT = 600;
    this.popup(f, '怒り RAGE', 0xff3020); this.audio.sfx('rage');
    this.audio.voice(f.def.id, 'rage', f.side); this.input.rumble(f.side, 0.9, 400);
  }

  damageOf(att, def, m) {
    return (m.dmg || 0) / (m.hits || 1) * att.dmgMul() / def.def.stats.defense;
  }

  counterStrike(def, att) {
    const m = def.move;
    this.popup(def, m.def.name, 0xffffff);
    this.fx.sparks(att.x, att.y + 1.2, 0xffffff, 50, 10, att.z); this.fx.ring(att.x, att.y + 1.2, 0xffffff, 2.5, .4, att.z);
    this.audio.sfx('counter'); this.hitstop = 18; this.shake(8); this.hud.flash(0.5);
    def.countering = false;
    def.x = att.x - att.facing * 0.2; def.x = Math.max(-STAGE_HALF, Math.min(STAGE_HALF, def.x + att.facing * 0.9));
    def.facing = att.x > def.x ? 1 : -1;
    def.move = { ...m, counter: null, frames: [(m.counterAnim ?? 'heavy') + '_w', (m.counterAnim ?? 'heavy') + '_s'], total: 22, startup: 2, active: 4, recovery: 16, dmg: 0 };
    def.mf = 3;
    const dmg = m.counterDmg * def.dmgMul() / att.def.stats.defense;
    att.hp = Math.max(0, att.hp - dmg); att.flash = 6; att.move = null;
    if (dmg>0) this.sprites[att.side-1].wearDamage?.(undefined, m);
    this.fx.blood(att.x, att.y + 1.2, def.facing, 30, att.z);
    if (att.hp <= 0) return this.ko(def, att, m);
    att.state = 'knockdown'; att.sf = 0; att.vy = 5 / 60; att.vx = def.facing * 3 / 60;
    this.emit('hit', { attacker: def.def.id, defender: att.def.id, dmg: Math.round(dmg), move: m.name, counter: true });
  }

  disarm(def) {
    def.disarmed = true;
    const x = Math.max(-STAGE_HALF + 0.5, Math.min(STAGE_HALF - 0.5, def.x - def.facing * (2 + this.rng.next() * 1.5)));
    const view=this.sprites[def.side-1];
    const mesh = view.dropped?.() ?? this.fx.dropWeapon(def.x, def.def.weapon);
    const d = { mesh, x, z: def.z, f: def, t: 0, x0: def.x };
    this.drops.push(d); def.weaponDrop = d;
    this.popup(def, 'Disarmed!', 0xffe0a0);
  }
  onPickup(f) {
    const d = f.weaponDrop; if (d) { this.scene.remove(d.mesh); this.drops = this.drops.filter(x => x !== d); }
    f.weaponDrop = null; this.popup(f, 'Weapon recovered'); this.audio.sfx('pickup');
  }

  ko(att, def, m) {
    this.finishRoundClothes();
    def.visualGroundKO=def.grounded && !m?.launch && !m?.super;
    def.state = 'knockdown'; def.sf = 0; def.vy = 6 / 60; def.vx = (Math.sign(def.x - att.x) || 1) * 4 / 60; def.move = null;
    this.phase = 'ko'; this.pf = 0; this.slow = 120; this.koWinner = att; this.koLoser = def;
    this.hitstop = 26; this.punch = 1.4;
    this.fx.impact(def.x, def.y + 1.1 * def.scale, Math.sign(def.x - att.x) || 1, { z: def.z, color: 0xffffff, heavy: true });
    this.hud.announce(m?.super ? '一閃 ISSEN' : '一本！ Ippon!', 'ko');
    this.audio.sfx('ko'); this.audio.duck?.(0.25, 2.4); this.hud.flash(0.9); this.shake(16);
    this.audio.voice(def.def.id, 'ko', def.side);
    this.emit('ko', { winner: att.def.id, loser: def.def.id, super: !!m?.super });
  }
  timeUp() {
    this.breakGrasp();
    this.finishRoundClothes();
    const [a, b] = this.f;
    this.hud.announce('Time!', 'ko');
    const ra = a.hp / a.maxHp, rb = b.hp / b.maxHp;
    this.phase = 'ko'; this.pf = 0;
    if (Math.abs(ra - rb) < 0.001) { this.koWinner = null; this.koLoser = null; }
    else { this.koWinner = ra > rb ? a : b; this.koLoser = ra > rb ? b : a; }
  }
  finishRoundClothes() {
    if (this.round===2) for (const sprite of this.sprites) sprite.wearDamage?.(3);
  }
  koStep() {
    if (this.pf === 110 && this.koWinner) {
      const winner = this.koWinner;
      winner.state = 'win'; winner.sf = 0;
      if (winner.wins + 1 < this.opts.rounds) winner.emoteCue = { kind: 'roundWin', index: winner.wins, startFrame: winner.sf };
      if (this.koWinner.hp >= this.koWinner.maxHp) this.popup(this.koWinner, '完勝 Perfect', 0xffd34a);
    }
    if (this.pf === 140 && this.koWinner && this.koWinner.wins + 1 >= this.opts.rounds) {   // the match is won: the winner speaks
      const winner = this.koWinner, quotes = winner.def.quotes ?? [];
      const index = Math.floor(this.rng.next() * quotes.length);
      this.quote = quotes[index];
      if (this.quote) winner.emoteCue = { kind: 'win', index, startFrame: winner.sf };
      this.hud.victory?.(winner.def, this.quote, winner.hp >= winner.maxHp);
      if (this.quote) this.audio.voice(winner.def.id, 'win', 0, 1, index);
    }
    if (this.pf === 188 && !this.quote && !this.f.some(f => f.wins + (f === this.koWinner ? 1 : 0) >= this.opts.rounds) &&
        !(!this.koWinner && this.round >= this.opts.rounds * 2 - 1)) this.hud.wipe?.();
    if (this.pf === (this.quote ? 320 : 220)) {
      if (this.koWinner) this.koWinner.wins++;
      const w = this.f.find(f => f.wins >= this.opts.rounds);
      const draw = !this.koWinner;
      if (w || (draw && this.round >= this.opts.rounds * 2 - 1)) {
        this.over = true; this.winner = w || null;
        for (const f of this.f) f.emoteCue = null;
        this.emit('matchEnd', { winner: w ? w.def.id : null, side: w ? w.side : 0, p1Wins: this.f[0].wins, p2Wins: this.f[1].wins,
          p1Hp: this.f[0].hp / this.f[0].maxHp, p2Hp: this.f[1].hp / this.f[1].maxHp, rounds: this.round });
      } else { this.round++; this.startRound(); }
    }
  }

  // ---------------------------------------------------------------- specials support
  superFlash(f, sp) {
    this.freeze = 48;
    this.hud.cutIn(f.def, sp.name);
    this.audio.sfx('superFlash'); this.audio.duck?.(0.35, 1.1);
    this.fx.ring(f.x, f.y + 1.2, f.def.super?.color ?? 0xffffff, 2, 0.5, f.z);
    this.emit('super', { fighter: f.def.id, move: sp.name });
  }
  spawnProjectile(owner, P, s, isSuper, returnWeapon) {
    const count = P.count ?? 1;
    for (let i = 0; i < count; i++) {
      const speed = pick(P.speed, s) / 60;
      const y = P.ground ? 0.35 : (owner.y + 1.2 * owner.scale) + (count > 1 ? (i - (count - 1) / 2) * P.spread : 0);
      const p = {
        owner, sourceMove: owner.move, z: owner.z, x: owner.x + owner.facing * 0.6, y, vx: owner.facing * speed, vy: P.arc ? 5.5 / 60 : 0,
        kind: P.kind, dmg: P.dmg, hits: P.hits ?? 1, hitCount: 0, cd: 0, life: (P.life ?? 1.5) * 60, size: P.size ?? 0.3,
        ground: !!P.ground, low: !!P.low, arc: !!P.arc, effect: P.effect, color: P.color, super: isSuper, returnWeapon,
        move: { name: P.kind, dmg: P.dmg, hits: P.hits ?? 1, guard: P.low ? 'low' : 'mid', hs: 20, bs: 14, push: 1, stop: isSuper ? 12 : 8, knock: isSuper || P.dmg >= 90, special: true, super: isSuper, def: { color: P.color } },
      };
      p.mesh = this.sprites[owner.side-1].projectile?.(P.kind) ?? this.fx.projectileMesh(P.kind, P.color, p.size);
      this.fx.dressProjectile?.(p.mesh, P.kind, P.color, p.size);
      if (owner.facing < 0) p.mesh.scale.x = -1;
      this.projectiles.push(p);
    }
    if (returnWeapon) owner.hidden = false;
    this.audio.sfx(releaseSound(P.kind));
  }
  updateProjectiles() {
    for (const p of this.projectiles) {
      p.x += p.vx; if (p.arc) { p.vy += -18 / 3600; p.y += p.vy; if (p.y <= 0.15) { p.life = 0; this.fx.sparks(p.x, 0.2, p.color, 20, 4, p.z); if (p.effect?.poison) this.puff(p); } }
      p.life--; if (p.cd > 0) p.cd--;
      p.mesh.position.set(p.x, p.y, p.z + 0.3);
      if (p.kind==='shuriken') p.mesh.rotation.z+=.44;
      this.fx.projTrail(p);
      const target = this.f[p.owner.side === 1 ? 1 : 0];
      const hb = { x0: p.x - p.size, x1: p.x + p.size, y0: p.y - p.size, y1: p.y + p.size };
      if (p.cd <= 0 && Math.abs(p.z - target.z) < p.size + .25 && overlap(hb, target.hurtbox())) {
        p.hitCount++; p.cd = 6;
        this.hit(p.owner, target, p.move, p);
        if (p.hitCount >= p.hits) p.dead = true;
      }
      if (Math.abs(p.x) > STAGE_HALF + 3 || p.life <= 0) p.dead = true;
    }
    // projectiles cancel each other
    for (const p of this.projectiles) for (const q of this.projectiles) {
      if (p !== q && !p.dead && !q.dead && p.owner !== q.owner && Math.abs(p.z - q.z) < p.size + q.size && Math.abs(p.x - q.x) < p.size + q.size && Math.abs(p.y - q.y) < 0.8) {
        if (p.super && !q.super) q.dead = true; else if (q.super && !p.super) p.dead = true; else { p.dead = q.dead = true; }
        this.fx.sparks((p.x + q.x) / 2, (p.y + q.y) / 2, 0xffffff, 30, 7, (p.z + q.z)/2);
        const materials = [p, q].map(shot => attackMaterial(shot.owner, shot.move, shot));
        this.audio.sfx(materials.includes('element') ? 'impactDust' : materials.includes('edge') ? 'block' : 'woodGuard', 0, .66);
      }
    }
    this.projectiles = this.projectiles.filter(p => { if (p.dead) { this.scene.remove(p.mesh); const u = p.mesh.userData; u.halo?.material.dispose(); u.streak?.material.dispose(); } return !p.dead; });
  }
  puff(p) { for (let i = 0; i < 20; i++) this.fx.norm.emit(p.x, 0.4, p.z + 0.3, (this.rng.next() - 0.5) * 2, this.rng.next() * 1.5, 0, p.color, 0.5, 0.8, 0, 1.5); }
  spawnPillar(owner, sp) {
    const target = this.f[owner.side === 1 ? 1 : 0];
    const x = target.x;
    this.fx.warn(x, sp.color, target.z);
    this.pillars.push({ owner, x, z: target.z, t: sp.delay, sp });
  }
  updatePillars() {
    for (const p of this.pillars) {
      if (--p.t === 0) {
        this.fx.pillarMesh(p.x, p.sp.kind, p.sp.color, p.z); this.audio.sfx('pillar'); this.shake(5);
        const target = this.f[p.owner.side === 1 ? 1 : 0];
        if (Math.abs(p.z - target.z) < .8 && overlap({ x0: p.x - 0.55, x1: p.x + 0.55, y0: 0, y1: 2.2 }, target.hurtbox()))
          this.hit(p.owner, target, { name: p.sp.id, dmg: p.sp.dmg, hits: 1, guard: 'mid', hs: 22, bs: 14, push: 0.5, stop: 10, knock: true, launch: true, special: true, def: { color: p.sp.color } }, { x: p.x, y: 1, vx: 0 });
      }
    }
    this.pillars = this.pillars.filter(p => p.t > 0);
  }
  teleportBehind(f) {
    const o = this.f[f.side === 1 ? 1 : 0];
    this.fx.aura(f, f.def.specials.find(s => s.type === 'teleport')?.color ?? 0x6a1020, 30);
    let nx = o.x + o.facing * -0.9;
    if (Math.abs(nx) > STAGE_HALF) nx = o.x + o.facing * 0.9;
    f.x = nx; f.z = o.z; f.facing = o.x > f.x ? 1 : -1;
    this.fx.aura(f, 0x6a1020, 30); this.audio.sfx('vanish');
  }
  tryGrab(f, sp) {
    if (this.phase === 'ko') return;
    const o = this.f[f.side === 1 ? 1 : 0];
    if (Math.abs(o.z - f.z) >= MELEE_DEPTH || Math.abs(o.x - f.x) > (sp.range ?? 1) || !o.grounded || o.invuln > 0 || ['knockdown', 'down', 'getup', 'ko'].includes(o.state)) return;
    const dmg = sp.dmg * f.dmgMul() / o.def.stats.defense;
    o.hp = Math.max(0, o.hp - dmg); o.flash = 6;
    if (dmg>0) this.sprites[o.side-1].wearDamage?.(undefined, f.move);
    if (sp.drain) f.heal(dmg * sp.drain);
    this.popup(o, sp.name, sp.color ?? 0xffffff);
    this.fx.sparks(o.x, 1.2, sp.color ?? 0xffffff, 40, 8, o.z); this.audio.sfx('slam'); this.shake(10); this.hitstop = 12;
    if (o.hp <= 0) return this.ko(f, o, { name: sp.id });
    o.move = null; o.state = 'knockdown'; o.sf = 0; o.vy = 6 / 60; o.vx = f.facing * 2 / 60;
    o.x = f.x + f.facing * 0.6; o.z = f.z;
    this.emit('hit', { attacker: f.def.id, defender: o.def.id, dmg: Math.round(dmg), move: sp.id });
  }
  shout(f, sp) {
    if (this.phase === 'ko') return;
    const o = this.f[f.side === 1 ? 1 : 0];
    this.fx.ring(f.x + f.facing * 0.5, f.y + 1.3, sp.color ?? 0xffffff, sp.range ?? 2.5, 0.45, f.z);
    if (Math.hypot(o.x - f.x, o.z - f.z) > (sp.range ?? 2.5) || o.invuln > 0 || o.state === 'ko') return;
    if (sp.dmg) { const d = sp.dmg * f.dmgMul() / o.def.stats.defense; o.hp = Math.max(1, o.hp - d); o.flash = 4; }
    if (sp.debuff?.atkdown) o.buffs.atkdown = { t: sp.debuff.atkdown, mag: 0.7 };
    if (sp.push) o.vx = f.facing * sp.push / 60;
    if (sp.stun && o.grounded && (o.state === 'taunt' || !o.buff('armor'))) { o.move = null; o.state = 'stunned'; o.stun = sp.stun; o.sf = 0; }
    if (sp.text) this.popup(o, sp.text, sp.color);
  }

  popup(f, text, color = 0xffffff) { this.hud.popup(f.side, text, color); }
  // the struck fighter trembles through the hitstop (render-only offset, see render())
  shakeHit(f, frames) { f.hitShake = Math.max(f.hitShake ?? 0, frames); }
  shake(n) { if (!settings.shake) return; this.shakeT = Math.max(this.shakeT, n); this.shakeMag = Math.max(this.shakeMag, n * 0.012); }

  // ---------------------------------------------------------------- camera + render sync
  render() {
    const [a, b] = this.f;
    const jit = this.f.map(f => (f.hitShake > 0 ? (f.hitShake--, (f.hitShake % 2 ? 1 : -1) * 0.035) : 0));
    this.f.forEach((f, i) => { f.x += jit[i]; });
    restoreYasurugiChestCap(this);
    restoreStandingBack(this);
    restoreEquippedStance(this);
    restoreOpponentGaze(this);
    for (const s of this.sprites) s.update(this.time);
    this.f.forEach((f, i) => { f.x -= jit[i]; });
    applyOpponentGaze(this);
    applyEquippedStance(this);
    applyStandingBack(this);
    applyYasurugiChestCap(this);
    for (const sprite of this.sprites) sprite.finishPortraitHair?.(this.time);
    for (const d of this.drops) {
      const inAir = d.t < 1;
      d.t = Math.min(1, d.t + 1 / 30);
      const floor = d.mesh.userData.liveWeapon ? .11 : .55;
      d.mesh.position.set(d.x0 + (d.x - d.x0) * d.t, floor + Math.sin(d.t * Math.PI) * 2.2, d.z + 0.2);
      d.mesh.rotation.z = d.t < 1 ? d.t * 12 : d.mesh.userData.liveWeapon ? 0 : 0.25;
      if (inAir && d.t === 1) {
        const weapon = d.f.def.weapon;
        if (weapon === 'tetsubo') this.audio.sfx('clubHit');
        else this.audio.sfx(['bo', 'yumi'].includes(weapon) ? 'woodHit' : 'weaponDrop');
      }
    }
    const mid = (a.x + b.x) / 2, dist = Math.abs(a.x - b.x);
    let focusZ = (a.z + b.z) / 2;
    const airborne=Math.max(a.y,b.y);
    let tx = Math.max(-STAGE_HALF + 3.2, Math.min(STAGE_HALF - 3.2, mid));
    // fighters at half their old on-screen size (user): the camera stands twice as far back -- full resolution, and
    // hit boxes stay true, since nothing in the world is scaled
    const VIEW = 2.0;
    let tz = (6.3 + Math.max(0, dist - 2.2) * 0.7 + airborne*.38) * VIEW + Math.abs(a.z - b.z) * .42;
    let ty = 1.7 + airborne*.68;
    let aim = 1.15 + airborne*.73;
    // KO: the camera leans in on the fallen during the slow motion
    if (this.phase === 'ko' && this.koLoser && this.pf < 110) {
      const k = Math.min(1, this.pf / 25), L = this.koLoser;
      tx += (Math.max(-STAGE_HALF + 2, Math.min(STAGE_HALF - 2, (L.x * 2 + mid) / 3)) - tx) * k;
      tz *= 1 - 0.38 * k; ty -= 0.25 * k; aim = aim - 0.25 * k;
    }
    if (this.freeze > 0 && this.hud.cutFighter) {
      const f = this.f.find(x => x.def.id === this.hud.cutFighter.id) || a;
      tx = f.x; focusZ = f.z; tz = 5.4; ty = 1.55 + f.y; aim = 1.5 + f.y;
    }
    this.camX += (tx - this.camX) * 0.12; this.camZ += (tz - this.camZ) * 0.08;
    this.camY = (this.camY ?? ty) + (ty - (this.camY ?? ty)) * 0.1;
    this.camAim = (this.camAim ?? aim) + (aim - (this.camAim ?? aim)) * .23;
    let sx = 0, sy = 0;
    if (this.shakeT > 0) { this.shakeT--; sx = (this.rng.next() - 0.5) * this.shakeMag; sy = (this.rng.next() - 0.5) * this.shakeMag; if (!this.shakeT) this.shakeMag = 0; }
    const pz = this.punch > 0 ? 1 - 0.07 * this.punch : 1;          // impact: a quick push-in that eases back
    if (this.punch > 0) this.punch = Math.max(0, this.punch - 0.05);
    this.camDepth += (focusZ - this.camDepth) * .12;
    this.camera.position.set(this.camX + sx, this.camY + sy, this.camDepth + this.camZ * pz);
    this.camera.lookAt(this.camX + sx * 0.5, this.camAim + sy * 0.5, this.camDepth);
    // Samurai Shodown composition: a lens shift (not a tilt, not a zoom -- the fighters keep their on-screen size)
    // drops the fighters' feet to ~82% of the screen height, so the stage and sky fill the frame above them and
    // only a strip of floor shows below; eased off during the close-up super cut-in
    const shift = this.freeze > 0 && this.hud.cutFighter ? 0.06 : LENS_SHIFT;
    this.lens = (this.lens ?? shift) + (shift - (this.lens ?? shift)) * 0.15;
    const v = this.camera.view;
    const asp = this.camera.aspect;                    // setViewOffset sets aspect = fullWidth / fullHeight: keep it
    if (!v || !v.enabled || Math.abs(v.offsetY + this.lens) > 1e-4 || Math.abs(v.fullWidth - asp) > 1e-4) this.camera.setViewOffset(asp, 1, 0, -this.lens, asp, 1);
    if (this.arena) this.arena.dimTo = this.freeze > 0 ? 0.75 : (this.phase === 'ko' && this.slow > 0 ? 0.55 : 0);
    this.hud.update(this);
  }

  dispose() {
    this.camera.clearViewOffset?.();
    for (const s of this.sprites) s.dispose(this.scene);
    for (const p of this.projectiles) this.scene.remove(p.mesh);
    for (const d of this.drops) this.scene.remove(d.mesh);
    this.visuals?.dispose();
  }
}
