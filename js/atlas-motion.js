import { GRAV } from './fighter.js';

const unit = t => Math.max(0, Math.min(1, t));
const ease = t => { t = unit(t); return t * t * (3 - 2 * t); };
const quarterTurn = Math.PI / 2;
const idleCycleTicks = 80;
const casts = new Set(['buff', 'heal', 'breath', 'pillar', 'song', 'shout', 'teleport']);
const kicks = new Set(['kick', 'jKick', 'crKick', 'throw']);
const strikeWeight = {
  hand: { chamber: .35, lean: .09, reach: .06, settle: .045 },
  staff: { chamber: .52, lean: .105, reach: .11, settle: .07 },
  spear: { chamber: .45, lean: .085, reach: .13, settle: .05 },
  club: { chamber: .68, lean: .19, reach: .073, settle: .095 },
  blade: { chamber: .56, lean: .125, reach: .08, settle: .06 },
};
const contacts = new WeakMap();
let probe;

// Crops include the weapon and transparent corners. When rolling, support the *visible*
// outline, not the plane's bottom-left corner. Sample each used crop only once per sheet.
function floorLift(fr, t, meta, roll, sy) {
  let edge = contacts.get(t);
  if (!edge) {
    if (!probe) {
      const c = document.createElement('canvas'); c.width = c.height = 64;
      probe = c.getContext('2d', { willReadFrequently: true });
    }
    const [ox, oy, w, h] = fr.crop, im = t.image;
    probe.clearRect(0, 0, 64, 64);
    probe.drawImage(im, Math.round(t.offset.x * im.width), Math.round((1 - t.offset.y - t.repeat.y) * im.height),
      w, h, 0, 0, 64, 64);
    const rgba = probe.getImageData(0, 0, 64, 64).data;
    edge = [];
    for (let x = 0; x < 64; x++) for (let y = 63; y >= 0; y--) {
      if (rgba[(y * 64 + x) * 4 + 3] < 48) continue;
      edge.push((ox + (x + .5) * w / 64) / meta.size - meta.anchor[0],
        meta.anchor[1] - (oy + (y + 1) * h / 64) / meta.size);
      break;
    }
    contacts.set(t, edge);
  }
  const s = Math.sin(roll), c = Math.cos(roll) * sy;
  let bottom = Infinity;
  for (let i = 0; i < edge.length; i += 2) bottom = Math.min(bottom, s * edge[i] + c * edge[i + 1]);
  return edge.length ? -bottom : 0;
}

export class AtlasMotion {
  sample(f, tr, nWalk, hasPose, nIdle) {
    const { state, sf } = f, changed = state !== this.state || sf < this.tick;
    if (changed) {
      this.state = state;
      if (state !== 'walk' && state !== 'dash') this.stride = .25;
    }
    const ticks = changed ? 0 : sf - this.tick;
    this.tick = sf;
    this.roll = this.shift = this.floor = 0; this.sy = 1;
    if (state === 'idle' || state === 'walk' || state === 'crouch') {
      // One reversible path: stand -> lower the hips -> close the low guard.
      const target = state === 'crouch' ? (f.intent.x < 0 ? 2 : 1) : 0;
      const step = (changed ? 1 : ticks) / 4, prev = this.duck ?? 0;
      this.duck = prev + Math.max(-step, Math.min(step, target - prev));
      if (this.duck > 1) return tr('crouch', 'cblock', this.duck - 1);
      if (this.duck > 0) return tr('idle', 'crouch', this.duck);
    } else this.duck = 0;
    if ((state === 'idle' || state === 'intro') && nIdle > 0) {
      const frame = Math.floor(sf % idleCycleTicks * nIdle / idleCycleTicks);
      return `idle~${String(frame).padStart(2, '0')}`;
    }

    if (state === 'jump' || (state === 'attack' && f.move?.air && f.grounded)) {
      // Height, rather than time since entering 'jump': an air attack can end halfway down.
      const rising = f.vy > 0;
      const tuck = ease(rising ? f.y / .65 : (f.y - .18) / .72);
      this.roll = -.10 * Math.sign(f.vx * f.facing) * tuck;
      this.sy = 1 + .055 * (1 - tuck) * ease(f.y / .18);
      if (!rising && f.y < .18) {
        this.duck = 1 - ease(f.y / .18);
        // Physics can touch down on a live strike frame; show the hit before the knees settle.
        if (state === 'attack' && f.mf > f.move.startup && f.mf <= f.move.startup + f.move.active)
          return this.attack(f, tr, hasPose);
        return tr('idle', 'crouch', this.duck);
      }
      return tr('idle', 'jump', tuck);
    }

    if (state === 'knockdown' || state === 'down' || state === 'ko' || state === 'getup') {
      this.floor = 1;
      if (state === 'knockdown') {
        // The arc may start on the ground or in midair. Time the turn to *this*
        // landing, including launches and KO slow motion, rather than render calls.
        const remaining = (f.vy + Math.sqrt(f.vy * f.vy - 2 * GRAV * f.y)) / -GRAV;
        const p = unit(sf / Math.max(1, sf + remaining));
        const tip = .28 * ease(p / .45) + .72 * ease((p - .26) / .74);
        const tuck = ease((p - .18) / .36) * (1 - ease((p - .60) / .40));
        this.roll = .16 + (quarterTurn - .16) * tip;
        this.sy = 1 - .09 * tuck;
        if (p <= .12) return 'hit';
        if (p < .32) return tr('hit', 'idle', ease((p - .12) / .20));
        if (p < .56) return tr('idle', 'jump', ease((p - .32) / .24));
        if (p < .78) return tr('jump', 'idle', ease((p - .56) / .22));
        return tr('idle', 'hit', ease((p - .78) / .22));
      }
      if (state !== 'getup') {
        // A small settling rock, then dead still; a KO never starts the rise.
        const settle = Math.sin(Math.PI * unit(sf / 7));
        this.roll = quarterTurn - .075 * settle;
        this.sy = 1 - .055 * settle;
        return 'hit';
      }
      // Roll up onto the crouched base before straightening; don't stand by rotating the hit pose alone.
      const gather = ease(sf / 6), brace = ease((sf - 6) / 7), stand = ease((sf - 15) / 7);
      this.roll = quarterTurn * (1 - .28 * gather - .72 * brace);
      this.sy = 1 - (.07 * gather + .045 * brace) * (1 - stand);
      this.shift = .045 * brace * (1 - stand);
      this.floor = 1 - stand;
      if (sf < 6) return tr('hit', 'idle', gather);
      if (sf < 13) return tr('idle', 'crouch', brace);
      return tr('crouch', 'idle', stand);
    }
    if (state === 'hitstun' || state === 'stunned' || state === 'blockstun') {
      const guard = state === 'blockstun', low = guard && f.crouchGuard;
      const rest = low ? 'crouch' : 'idle', key = guard ? (low ? 'cblock' : 'block') : 'hit';
      const release = guard ? ease(Math.min(sf / 3, 1 - f.stun / 5)) : ease(1 - f.stun / 7);
      if (low) this.duck = 2 - release;
      const impulse = (1 - release) * (.58 + .42 * (1 - ease((sf - 2) / 8)));
      this.roll = (guard ? .065 : .255) * impulse;
      this.shift = (guard ? -.025 : -.085) * impulse;
      this.sy = 1 - (guard ? .082 : .045) * impulse;
      if (guard) return tr(key, rest, release);
      return release ? tr(key, rest, release) : tr(rest, key, .72 + .28 * ease(sf / 2));
    }
    if (state === 'attack' && f.move) {
      if (f.move.crouch) this.duck = 1;
      return this.attack(f, tr, hasPose);
    }
    if (state === 'walk' || state === 'dash') {
      const dash = state === 'dash';
      // Stride by signed simulation travel. Reversing unwinds the same cycle;
      // a held frame or hitstop cannot advance the feet.
      this.stride = ((this.stride ?? .25) + ticks * f.vx * f.facing / (dash ? 1.65 : 1.22)) % 1;
      if (dash) {
        const drive = ease(sf / 4) * (1 - ease((sf - 8) / 5));
        const brake = ease((sf - 9) / 3) * (1 - ease((sf - 12) / 2));
        this.roll = -.20 * drive + .09 * brake;
        this.shift = .045 * drive - .035 * brake;
        this.sy = 1 - .04 * drive - .07 * brake;
      } else {
        this.roll = f.intent.x < 0 ? .045 : -.035;
      }
      return `walk~${String(Math.floor(((this.stride + 1) % 1) * nWalk)).padStart(2, '0')}`;
    }
    if (state === 'backstep') {
      const rising = f.vy > 0;
      const tuck = ease(rising ? f.y / .19 : (f.y - .06) / .16);
      this.roll = .16 * tuck;
      if (!rising && f.y < .06) {
        this.duck = .65 * (1 - ease(f.y / .06));
        this.sy = 1 - .06 * this.duck;
        return tr('idle', 'crouch', this.duck);
      }
      return tr('idle', 'jump', tuck);
    }
    return null;
  }

  attack(f, tr, hasPose) {
    const m = f.move, tick = f.mf;
    if (f.def.weapon === 'yumi' && m.def?.proj?.kind === 'arrow') {
      if (tick < m.startup) {
        const draw = ease(tick / Math.max(1, m.startup - 3));
        return `bow_draw~${Math.round(8 * draw)}`;
      }
      // The projectile appears on startup itself; that frame must no longer carry a nocked arrow.
      const settle = ease((tick - m.startup) / Math.max(1, m.total - m.startup - 1));
      return `bow_loose~${Math.round(6 * settle)}`;
    }
    const bare = f.disarmed && m.normal && !kicks.has(m.name);
    let [wind, strike] = bare ? ['grab_w', 'grab_s'] : m.frames;
    if (m.super && m.type === 'rush' && m.def?.anim && hasPose) {
      const style = [`${m.def.anim}_w`, `${m.def.anim}_s`];
      if (style.every(hasPose)) [wind, strike] = style;
    }
    const base = m.air ? 'jump' : m.crouch && !bare ? 'crouch' : 'idle';
    const end = m.startup + m.active;
    if (m.type === 'counter') {
      const recovery = unit((tick - end) / Math.max(1, m.total - end - 1));
      if (m.counter) {
        const [opens] = m.counter;
        const ready = ease(tick / opens);
        const brace = ease((tick - opens) / 4) * (1 - ease(recovery * 2));
        const unwind = ease(recovery * 2 - 1);
        this.shift = -.045 * ready * (1 - unwind);
        this.sy = 1 - .04 * ready * (1 - unwind) - .03 * brace;
        if (tick <= opens) return tr(base, wind, ready);
        if (recovery < .5) return tr(wind, strike, brace);
        return tr(wind, base, unwind);
      }
      // The match jumps directly to the impact tick and holds it during hitstop.
      const settle = ease(recovery);
      const follow = 1 - settle;
      const plant = ease(recovery * 4) * (1 - ease(recovery * 2 - .5));
      this.roll = -.16 * follow + .13 * plant;
      this.shift = .07 * follow;
      this.sy = 1 + .025 * follow - .09 * plant;
      const impact = hasPose && !hasPose(strike) && hasPose('heavy_s') ? 'heavy_s' : strike;
      return tr(impact, base, settle);
    }
    if (m.normal && !m.air && !kicks.has(m.name)) {
      const weapon = f.disarmed ? 'fists' : f.def.weapon;
      const weight = strikeWeight[weapon === 'fists' ? 'hand'
        : weapon === 'yumi' || weapon === 'bo' ? 'staff'
        : weapon === 'yari' ? 'spear' : weapon === 'tetsubo' ? 'club' : 'blade'];
      const contact = m.startup + 1;
      const chamber = Math.max(1, Math.round(contact * weight.chamber));
      const load = ease(tick / chamber);
      const drive = ease((tick - chamber) / (contact - chamber));
      const recover = ease((tick - end) / Math.max(1, m.total - end - 1));
      const recoil = ease((tick - contact) / Math.max(1, m.active));
      const force = m.heavy ? 1 : wind === strike ? .55 : .8;
      const pull = load * (1 - drive);
      const extension = drive * (1 - recover);
      this.shift = force * (-.04 * pull + weight.reach * extension * (1 - .45 * recoil));
      this.roll = force * (.085 * pull - weight.lean * extension * (1 - .35 * recoil));
      this.sy = 1 - force * (.045 * pull + weight.settle * extension * recoil);
      if (tick <= chamber && wind !== strike) return tr(base, wind, load);
      if (tick < contact) return tr(wind === strike ? base : wind, strike, drive);
      return tr(strike, base, recover);
    }
    const cast = casts.has(m.type) || (m.type === 'projectile' && ['cast', 'palm'].includes(m.def?.anim));
    const quick = bare || f.def.weapon === 'fists' || m.name === 'light';
    // Effects fire on startup; melee first connects on the following simulation tick.
    const contact = m.startup + (cast || m.type === 'projectile' || m.type === 'grab' ? 0 : 1);
    const draw = Math.max(1, Math.floor(contact * (cast ? .7 : quick ? .45 : .62)));
    const leaping = m.leap && !f.grounded && tick > m.startup;
    const release = leaping ? 0 : ease((tick - end) / Math.max(1, m.total - end - 1));
    const gather = ease(tick / draw);
    let drive = ease((tick - draw) / Math.max(1, contact - draw));
    if (m.leap && tick <= m.startup) drive = 0;
    if (leaping) drive = ease(1 - (f.vy - .02) / .11);
    let replant = 0;
    const rushing = m.type === 'rush' && m.hits > 1 && tick >= contact && tick <= end;
    if (rushing) {
      const interval = m.hitInterval;
      const lastBeat = Math.min(end, contact + (m.hits - 1) * interval);
      // Replant between swings, not after the last swing. A late impact still shows the strike.
      const phase = ((tick - contact) % interval) / interval;
      replant = tick < lastBeat && f.hitCount < m.hits && f.lastHitF !== tick
        ? ease(1 - Math.abs(phase * 2 - 1)) : 0;
    }
    const load = gather * (1 - drive) * (1 - release), follow = drive * (1 - release);
    this.roll = (cast ? .05 : quick ? .055 : .12) * load - (cast ? .055 : quick ? .09 : .145) * follow + .21 * replant;
    this.sy = 1 - load * (cast ? .075 : .048) + follow * (cast ? .028 : .012) - .07 * replant;
    this.shift = (cast ? .018 : quick ? .043 : .078) * follow * (1 - .8 * replant);
    if (rushing) return tr(strike, wind, .72 * replant);
    if (tick <= draw && wind !== strike) return tr(base, wind, gather);
    if (tick < contact || leaping) return tr(wind === strike ? base : wind, strike, drive);
    const rest = (m.rise || m.leap) && !f.grounded ? 'jump' : base;
    return tr(strike, rest, release);
  }

  place(sprite, fr) {
    const { f, W } = sprite, roll = this.roll, scale = W / sprite.meta0.metersPerFrame;
    const visibleLayer = sprite.garmentStage === 3 && fr?.b ? fr.b : fr?.t;
    const lift = this.floor && visibleLayer ? this.floor * W * floorLift(fr, visibleLayer, sprite.sheet.meta, roll, this.sy) : 0;
    const turn = this.floor ? Math.sin(roll) : 0;
    sprite.group.position.set(f.x + f.facing * scale * (this.shift + .64 * turn), f.y + lift, f.side === 1 ? .02 : -.02);
    sprite.pivot.rotation.z = f.facing * roll;
    sprite.pivot.scale.set(f.facing, this.sy, 1);
    const s = Math.max(.35, 1 - f.y * .35);
    sprite.shadow.position.set(f.x + f.facing * scale * (.08 - .32 * turn), .02, .05);
    sprite.shadow.scale.set(s * (1 + .85 * turn), s, 1);
  }
}
