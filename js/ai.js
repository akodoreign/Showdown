// CPU opponent that fights like a person: it keeps its weapon's tip range, reacts to what it sees after a human
// reaction delay, guards high / low correctly, punishes whiffs and blocked heavies, anti-airs jump-ins, zones with
// projectiles on a cooldown, cancels its pokes into specials, waits out knockdowns and spends Rage on openings.
// Difficulty 1 (easy) .. 4 (master) scales reaction time, guard / punish rates and how often it slips up.
import { NORMALS, STAGE_HALF, STAGE_DEPTH } from './fighter.js';
import { EVADE } from './evasion.js';

export class AI {
  constructor(match, idx, difficulty = 2) {
    this.m = match; this.i = idx;
    this.rng = match.rng;   // shared per-match stream (ADR-007)
    const d = this.d = Math.max(1, Math.min(4, difficulty | 0 || 2));
    this.react = [22, 15, 11, 8][d - 1];            // frames before it "sees" an attack start
    this.blockP = [0.3, 0.55, 0.75, 0.88][d - 1];
    this.punishP = [0.25, 0.5, 0.75, 0.92][d - 1];
    this.antiAirP = [0.2, 0.45, 0.65, 0.82][d - 1];
    this.cancelP = [0.1, 0.3, 0.55, 0.75][d - 1];
    this.style = 0.3 + this.rng.next() * 0.5;           // 0 patient .. 1 reckless, per match
    this.hold = null; this.holdT = 0;                 // a footsie decision held for a few frames, like a hand on a stick
    this.guardT = 0; this.guardLow = false;
    this.judged = null;                               // the opponent move already judged (one roll per move)
    this.cd = {};                                     // cooldowns, frames
    this.queued = null;                               // an action to fire the moment we can act
    this.opBlocks = 0;                                // how often the opponent has been guarding (opens throws)
    this.superCd = 0;                                 // the super is a finisher, not a habit: ~1-3 per match
    this.plan = null;
    this.graspWalk = 0;
    this.lateralRead = 0;
  }
  // a game plan from the fighter's weapon and kit
  //   keepaway: long poles, the bow, projectile users -- fight at the far tip, zone, back off when crowded
  //   rushdown: short blades and fists -- close in, dash, press, throw, jump in
  //   power:    tetsubo, nodachi -- patient, wait at the tip for the one big heavy, punish hard
  //   duelist:  katana -- balanced footsies, whiff punishes
  get gamePlan() {
    if (this.plan) return this.plan;
    const me = this.me, w = me.def.weapon, hasProj = me.def.specials.some(s => s.type === 'projectile' || s.type === 'pillar');
    const P = {
      keepaway: { name: 'keepaway', tip: 0.98, crowd: 0.6, proj: 1.5, dash: 0.4, jump: 0.5, heavy: 1.0, poke: 0.8 },
      rushdown: { name: 'rushdown', tip: 0.7, crowd: 0, proj: 0.5, dash: 2.2, jump: 1.6, heavy: 0.6, poke: 1.4 },
      power:    { name: 'power', tip: 0.95, crowd: 0.4, proj: 0.8, dash: 0.6, jump: 0.4, heavy: 2.0, poke: 0.7 },
      duelist:  { name: 'duelist', tip: 0.9, crowd: 0.2, proj: 1.0, dash: 1.0, jump: 0.8, heavy: 1.2, poke: 1.0 },
    };
    const kind = ['yari', 'yumi', 'bo'].includes(w) || (hasProj && me.weapon.reach >= 1.6) ? 'keepaway'
      : ['tanto', 'kodachi', 'fists'].includes(w) ? 'rushdown'
      : ['tetsubo', 'nodachi'].includes(w) ? 'power' : 'duelist';
    return (this.plan = P[kind]);
  }
  get me() { return this.m.f[this.i]; }
  get op() { return this.m.f[1 - this.i]; }
  sp(...kinds) { return this.me.def.specials.find(s => kinds.includes(s.type)); }
  ready(k) { return !(this.cd[k] > 0); }
  cool(k, n) { this.cd[k] = n; }
  roll(p) { return this.rng.next() < p; }
  special(s, strength = 1) { return { btn: ['A', 'B', 'C'][strength] ?? 'B', motion: s.input, strength }; }

  think() {
    const me = this.me, op = this.op;
    for (const k in this.cd) this.cd[k]--;
    if (this.superCd > 0) this.superCd--;
    const G = this.gamePlan;
    const it = { x: 0, up: false, down: false, btn: null, motion: null, strength: 1, dash: 0, superReq: false };
    const dz = op.z - me.z;

    // Observe completed simulation ticks, even during our own recovery. A sidestep leaves a
    // short read; a single sideways walking tick is not evidence of a habit.
    if (op.state === 'dodge' && op.sf >= 3) this.lateralRead = 25;
    else if (op.free && Math.abs(op.vz) > .01) this.lateralRead = Math.min(25, this.lateralRead + 2);
    else this.lateralRead = Math.max(0, this.lateralRead - 1);

    if (me.state === 'grasped') {
      // Match thinks once per unfrozen tick, before incrementing sf. The first ticks release A;
      // missing the one reaction roll means accepting the throw, not trying again next frame.
      if (me.sf === 11 - 2 * this.d && this.roll(.14 * this.d)) return { ...it, btn: 'A' };
      return it;
    }
    if (me.state === 'graspHold') {
      // Only a confirmed hold gets a second Heavy. Favor a throw toward the nearby corner.
      if (me.sf !== 12 - this.d) return it;
      const x = Math.abs(me.x) > 4 ? Math.sign(me.x) * me.facing : this.roll(.65) ? 1 : -1;
      return { ...it, btn: 'C', x };
    }
    if (!me.free || !op.free || Math.abs(dz) > .30) this.graspWalk = 0;
    const dist = Math.abs(op.x - me.x);
    const reach = me.weapon.reach * me.scale;
    const om = op.state === 'attack' ? op.move : null;
    const opReach = om?.reach?.[1] ?? op.weapon.reach * op.scale;
    const opRecovering = om && op.mf > om.startup + om.active;
    const opLeft = om ? om.total - op.mf : 0;

    // ---- stuck in blockstun: keep the guard at the right height, line up a punish
    if (me.state === 'blockstun') {
      it.x = -1; it.down = me.crouchGuard;
      if (om && (om.heavy || om.special) && om.recovery >= 18 && this.roll(this.punishP)) this.queued = { btn: 'C', why: 'punish', t: 20 };
      return it;
    }
    if (!me.free && me.state !== 'attack') { this.guardT = 0; return it; }

    // ---- our own attack in progress: cancel a connected poke into a special
    if (me.state === 'attack') {
      const m = me.move;
      if (m?.normal && !m.heavy && !m.air && me.hitCount > 0 && me.mf <= m.startup + m.active + 6 && !this.cancelled && this.roll(this.cancelP)) {
        this.cancelled = true;
        const s = op.state === 'hitstun' ? this.sp('rush', 'leap') : this.sp('projectile', 'rush');
        if (s) return { ...it, ...this.special(s, 2) };
      }
      return it;
    }
    this.cancelled = false;

    const proj = this.m.projectiles.find(p => p.owner === op && Math.abs(p.z - me.z) < p.size + .25 && Math.sign(me.x - p.x) === Math.sign(p.vx) && Math.abs(me.x - p.x) < 3.2);
    // Use the fighter's real crouch-release clock, including low guard. Don't cut a guard
    // short against a live attack. On a long whiff, B can beat our queued heavy to the punish.
    if ((me.riseDown || me.riseTicks > 0) && me.grounded && op.grounded && !proj && !op.invuln &&
        Math.abs(dz) <= .30 && dist < 1.05 * me.scale && this.ready('rise') &&
        ((op.free && this.guardT <= 0 && this.holdT <= 0) || (opRecovering && opLeft >= 15))) {
      const strike = this.roll(.25 + .08 * this.d);
      this.cool('rise', strike ? 70 : 20);
      if (strike) { this.queued = null; this.guardT = this.holdT = this.graspWalk = 0; return { ...it, btn: 'B' }; }
    }

    // ---- an action queued while we could not act (punish after a block, wake-up)
    if (this.queued) {
      const q = this.queued; this.queued = null;
      if (q.t > 0 && dist < reach + 0.35 && (opRecovering || op.state === 'blockstun' || op.state === 'hitstun')) return { ...it, ...q };
    }

    // ---- see the opponent's attack (after our reaction time) and decide once whether to guard it
    // A visible heavy windup can prompt a sidestep before the slower guard decision.
    // Judge each move only once, not once per frame until an evade succeeds.
    const winding = om && (om.heavy || om.name==='throw') && !om.graspRelease && op.mf < om.startup &&
      op.mf >= Math.max(3,this.react-9) && dist < opReach+.40;
    if (winding && this.evadeRead !== om && me.grounded && me.free) {
      this.evadeRead=om;
      if (this.ready('evade') && this.roll(.24+.07*this.d)) {
        this.cool('evade',84); this.holdT=this.guardT=0;
        // Retreat from close pressure only when the full backward roll fits behind us.
        const roomBehind=STAGE_HALF+me.x*me.facing;
        if (dist<1.65 && roomBehind>=EVADE.roll.distance && this.roll(.4+G.crowd*.35))
          return {...it,evade:true,x:-1};
        return {...it, evade:true, depth:me.z>.25?-1:me.z<-.25?1:this.roll(.5)?1:-1};
      }
    }
    const threat = om && om.dmg !== 0 && !opRecovering && op.mf >= this.react && dist < opReach + 0.7;
    if ((threat || proj) && this.judged !== (om || proj)) {
      this.judged = om || proj;
      if (op.y > 0.3 && dist < 2.8 && !proj && this.roll(this.antiAirP)) {          // jump-in: knock it down
        const rising = this.sp('rising');
        if (rising) return { ...it, ...this.special(rising, 2) };
        if (dist < reach + 0.2) return { ...it, btn: 'C' };
      }
      if (proj && me.free && me.grounded && this.ready('evade') && this.roll(.22 + .10 * this.d)) {
        this.cool('evade', 100);
        // Close-range fighters can roll in; other styles sidestep away from the arena edge.
        if (G.name === 'rushdown' && dist > reach && this.roll(.5)) return { ...it, evade: true, x: 1 };
        const depth = me.z > .4 ? -1 : me.z < -.4 ? 1 : this.roll(.5) ? 1 : -1;
        return { ...it, evade: true, depth };
      }
      if (proj && !threat && dist > 3.5 && this.roll(0.15 * this.d)) {            // hop the projectile, sometimes
        this.guardT = 0; return { ...it, up: true, x: 1 };
      }
      const counter = this.sp('counter');
      if (threat && counter && dist < 2 && this.ready('counter') && this.roll(0.06 * this.d)) { this.cool('counter', 240); return { ...it, ...this.special(counter, 1) }; }
      if (this.roll(this.blockP)) {
        const g = om?.guard ?? (proj?.low ? 'low' : 'mid');
        this.guardLow = g === 'low';
        this.guardT = om ? Math.max(8, om.total - op.mf + 4) : 20;
      }
    }
    if (!om && !proj && this.guardT > 0 && op.state !== 'attack') this.guardT = Math.min(this.guardT, 3);
    if (this.guardT > 0) { this.guardT--; it.x = -1; it.down = this.guardLow; return it; }


    // Try a tracking strike before walking back into alignment. Estimate the elliptical arc
    // to the near side of the target, rather than treating forward and lateral reach independently.
    const track = NORMALS.trackingStrike;
    if (!proj && me.grounded && op.grounded && (op.free || op.state === 'dodge') &&
        this.lateralRead >= 8 && this.ready('track') &&
        Math.hypot(Math.max(0,dist-.18)/(track.reach*me.scale), dz/track.depthArc) < 1) {
      const swing = this.roll(.25 + .08 * this.d);
      this.cool('track', swing ? 85 : 25);
      if (swing) { this.holdT = this.graspWalk = 0; this.flankZ = null; return { ...it, x: 1, btn: 'HK' }; }
    }

    // Take an outside line, then re-engage. Only one CPU leads the turn; its opponent
    // tracks diagonally rather than both walking away into opposite corners.
    const rearRoom = STAGE_HALF + me.x * me.facing;
    if (me.free && me.grounded && !this.graspWalk && !this.queued) {
      if (this.flankZ == null && !om && !proj && op.free && dist > 1.5 &&
          this.ready('flank') && this.m.ai?.[1-this.i]?.flankZ == null && this.roll(rearRoom < 1 ? .10 : .025)) {
        const dir = Math.abs(me.z) > .4 ? -Math.sign(me.z) : this.roll(.5) ? 1 : -1;
        this.flankZ = dir * STAGE_DEPTH * (.75 + this.rng.next() * .17);
        this.flankTicks = 65; this.cool('flank', 185); this.holdT = 0;
      }
      if (this.flankZ != null) {
        const gap = this.flankZ - me.z;
        if (--this.flankTicks <= 0 || Math.abs(gap) < .07 || proj || (om && Math.abs(dz)<.5 && dist<opReach+.35)) this.flankZ = null;
        else return { ...it, depth: Math.sign(gap), x: dist > reach + .45 ? 1 : dist < reach * .70 && rearRoom > .45 ? -1 : 0 };
      }
    } else this.flankZ = null;
    if (me.free && Math.abs(dz) > .30) return { ...it, depth: Math.sign(dz), x: dist > reach + .35 ? 1 : 0 };

    // ---- punish a whiff or a slow recovery
    if (opRecovering && this.judged !== 'p' + op.mf + om.name) {
      this.judged = 'p' + op.mf + om.name;
      if (opLeft >= 10 && this.roll(this.punishP)) {
        // Save the slower kicks for a grounded opponent's long recovery, inside foot range.
        if (me.grounded && op.grounded && opLeft >= 25 && dist < .85 * me.scale && this.roll(.3))
          return { ...it, btn: 'HK', down: !om.crouch };
        if (dist < reach + 0.25) return { ...it, btn: opLeft >= 20 ? 'C' : 'B' };
        const rush = this.sp('rush', 'leap');
        if (rush && dist < 4 && opLeft >= 18) return { ...it, ...this.special(rush, 2) };
        if (dist < reach + 1.6) { this.hold = { x: 0, dash: 1 }; this.holdT = 1; return { ...it, dash: 1, x: 1 }; }
      }
    }

    // ---- Rage: spend the super on an opening, or point blank
    const superReach = me.def.super?.dist ? Math.max(reach, (Array.isArray(me.def.super.dist) ? me.def.super.dist[1] : me.def.super.dist) * 0.8) : reach + 0.4;
    if (me.raging && me.def.super && this.superCd <= 0 && dist < superReach && (opRecovering && opLeft >= 14 || op.state === 'stunned' || me.rageT < 90 && this.roll(0.05))) {
      this.superCd = 1500 + Math.floor(this.rng.next() * 900);
      return { ...it, btn: 'C', superReq: true };
    }

    // ---- opponent on the floor: walk to the tip of our weapon and wait for the wake-up
    if (['knockdown', 'down', 'getup'].includes(op.state)) {
      if (dist > reach * 0.95) it.x = 1; else if (dist < reach * 0.6) it.x = -1;
      if (op.state === 'getup' && op.sf >= 18 && dist < reach && this.roll(0.25 + 0.1 * this.d)) this.queued = { btn: this.roll(0.5) ? 'B' : 'A', t: 1, why: 'meaty' };
      return it;
    }
    if (this.queued?.why === 'meaty' && op.free && dist < reach + 0.2) { const q = this.queued; this.queued = null; return { ...it, ...q }; }

    // Commit briefly to entering grasp range, especially against a habitual blocker.
    // A strike, a lane change, or an airborne target cancels the approach.
    const catchable=!proj && me.grounded && op.free && op.grounded && !op.invuln;
    if (!catchable || dist>1.65) this.graspWalk=0;
    if (catchable && this.ready('grasp') && (this.graspWalk>0 ||
        (dist>=.90 && dist<=1.48 && this.ready('walkIn') && this.roll(this.opBlocks>1?.40:G.name==='rushdown'?.07:.035)))) {
      if (!this.graspWalk){this.graspWalk=20;this.cool('walkIn',100);this.holdT=0;}
      if (dist<.90){this.graspWalk=0;this.cool('grasp',120);this.opBlocks=0;return {...it,btn:'C',x:1};}
      this.graspWalk--;return {...it,x:1};
    }
    // ---- a held footsie decision
    if (this.holdT > 0) { this.holdT--; return { ...it, ...this.hold, dash: 0 }; }

    // ---- footsies: decide what to do at this range
    const tip = reach * G.tip;
    // behind on life with the clock running out: everyone presses
    const urgent = this.m.opts.timer > 0 && this.m.clock < 25 && me.hp / me.maxHp < op.hp / op.maxHp;
    const agg = this.style * (me.raging ? 1.3 : 1) * (me.hp < op.hp * 0.6 ? 1.2 : 1) * (urgent ? 1.8 : 1);   // behind on life: press
    const pick = (x, n, extra = {}) => { this.hold = { x, ...extra }; this.holdT = n; return { ...it, ...this.hold }; };
    const projSp = this.sp('projectile', 'pillar');
    // Grasp is a point-blank mixup, independent of weapon reach. Favor it against a habitual blocker.
    if (!proj && me.grounded && op.free && op.grounded && !op.invuln && dist < .9 && this.ready('grasp') &&
        this.roll(this.opBlocks > 1 ? .42 : G.name === 'rushdown' ? .13 : .09)) {
      this.cool('grasp', 120); this.opBlocks = 0;
      return { ...it, btn: 'C', x: 1 };
    }
    // keep-away: crowded inside the tip -- step or hop back out (and sometimes slash on the way)
    if (G.crowd && !urgent && dist < reach * G.crowd && op.free && this.roll(0.08 * G.crowd)) {
      if (this.roll(0.35)) return { ...it, dash: -1, x: -1 };
      return pick(-1, 8 + Math.floor(this.rng.next() * 8));
    }
    if (dist > tip + 1.8) {                                         // far
      if (projSp && this.ready('proj') && this.roll((0.05 + 0.02 * this.d) * G.proj)) { this.cool('proj', (70 + this.rng.next() * 80) / Math.sqrt(G.proj)); return { ...it, ...this.special(projSp, Math.floor(this.rng.next() * 3)) }; }
      const self = this.sp('buff', 'heal', 'song');
      if (self && this.ready('self') && (self.type !== 'heal' || me.hp < me.maxHp * 0.55) && this.roll(0.02)) { this.cool('self', 600); return { ...it, ...this.special(self, 1) }; }
      if (this.roll((0.06 + 0.06 * agg) * G.dash)) return { ...it, dash: 1, x: 1 };
      if (this.roll(0.02 * agg * G.jump)) return { ...it, up: true, x: 1 };   // a rare jump-in from far
      if (G.name === 'keepaway' && projSp && this.roll(0.5)) return pick(this.roll(0.5) ? 0 : -1, 10 + Math.floor(this.rng.next() * 12));   // hold the range
      return pick(this.roll(0.85) ? 1 : 0, 8 + Math.floor(this.rng.next() * 14));
    }
    if (dist > tip + 0.25) {                                        // just outside: the footsie dance
      const rush = this.sp('rush', 'leap');
      if (rush && this.ready('rush') && dist < 3.6 && this.roll(0.02 + 0.03 * agg)) { this.cool('rush', 120); return { ...it, ...this.special(rush, Math.floor(this.rng.next() * 3)) }; }
      if (op.state === 'walk' && op.intent?.x > 0 && this.roll(0.25)) return { ...it, btn: this.roll(0.5) ? 'B' : 'D' };   // stuff their walk-in
      if (this.ready('jump') && this.roll(0.01 * agg * G.jump)) { this.cool('jump', 240); return { ...it, up: true, x: 1 }; }   // now and then, a jump-in
      const r = this.rng.next();
      if (G.name === 'rushdown' && this.roll(0.12)) return { ...it, dash: 1, x: 1 };
      if (r < (0.45 + agg * 0.25) * (G.name === 'keepaway' ? 0.6 : G.name === 'rushdown' ? 1.3 : 1)) return pick(1, 5 + Math.floor(this.rng.next() * 8));
      if (r < 0.8) return pick(-1, 6 + Math.floor(this.rng.next() * 10));
      return pick(0, 6 + Math.floor(this.rng.next() * 10));
    }
    // in range: poke, mix high / low, or back off and guard
    if (this.roll((0.12 + 0.18 * agg) * G.poke)) {
      if (G.heavy > 1 && dist > tip * 0.75 && this.roll(0.12 * G.heavy)) return { ...it, btn: 'C', down: this.roll(0.25) };   // the big tip-range swing
      const r = this.rng.next();
      if (r < 0.26) return { ...it, btn: 'B' };
      if (r < 0.44) return { ...it, btn: 'B', down: true };
      if (r < 0.56) return { ...it, btn: 'D', down: this.roll(0.4) };
      if (r < 0.68) return { ...it, btn: 'A', down: this.roll(0.3) };
      if (r < 0.8 && dist > tip * 0.7) return { ...it, btn: 'C', down: this.roll(0.3) };    // the big tip-range heavy
      const s = this.sp('rush', 'rising', 'grab', 'breath', 'shout');
      if (s && this.ready('close')) { this.cool('close', 90); return { ...it, ...this.special(s, Math.floor(this.rng.next() * 3)) }; }
      return { ...it, btn: 'B' };
    }
    if (this.roll(0.5)) return pick(-1, 6 + Math.floor(this.rng.next() * 8));   // step out, make them whiff
    this.guardLow = this.roll(0.4); return pick(-1, 8, { down: this.guardLow });   // sit in guard
  }

  // the match reports guards so the CPU can open a turtle with throws
  noteBlock(defender) { if (defender === this.op) this.opBlocks++; }
}
