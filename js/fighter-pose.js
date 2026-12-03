// Showdown's authored action poses retargeted to the measurements of each live body.
import * as THREE from 'three';

const V = (...xyz) => new THREE.Vector3(...xyz);
const Y = V(0,1,0), X = V(1,0,0), Z = V(0,0,1);
const rad = THREE.MathUtils.degToRad;
const mix = THREE.MathUtils.lerp;
const clamp = THREE.MathUtils.clamp;
const smooth = t => { t = clamp(t, 0, 1); return t * t * (3 - 2 * t); };
const rot = (x, y, z) => new THREE.Quaternion().setFromEuler(new THREE.Euler(rad(x),rad(y),rad(z),'YXZ'));
const fromAuthor = v => V(v.z,v.y,v.x);
// rest-upright head turned 10 degrees toward the camera side of the lane: where the gaze hold brings the face back to
const GAZE = rot(0,-10,0);

function interpolate(a, b, value) {
  const t = smooth(value);
  return Object.fromEntries(Object.entries(a).map(([key, value]) =>
    [key, Array.isArray(value) ? value.map((x,i) => mix(x,b[key][i],t)) : mix(value,b[key],t)]));
}

export function samplePose(bank, classes, f) {
  const weapon = f.disarmed ? 'fists' : f.def.weapon;
  const lib = bank[classes[weapon]];
  const key = name => lib[name] ?? bank.sword[name] ?? lib.idle;
  const idle = () => interpolate(key('idle'),key('idle2'),(1-Math.cos(f.sf*.066+f.side))*.5);
  const state = f.state;
  if (state === 'intro' || state === 'idle') return idle();
  if (state === 'walk') {
    const phase = ((f.sf * (f.intent?.x === f.facing ? 1 : -1) / 8)%4+4)%4;
    const frame = Math.floor(phase);
    return interpolate(key('walk'+(frame+1)),key('walk'+((frame+1)%4+1)),phase%1);
  }
  if (state === 'getup') {
    const getting = interpolate(key('down'),key('crouch'),f.sf/12);
    return f.sf <= 12 ? getting : interpolate(key('crouch'),idle(),(f.sf-12)/13);
  }
  if (state !== 'attack' || !f.move) return key(f.frame);
  const m = f.move;
  const home = f.grounded ? (m.crouch ? key('crouch') : idle()) : key('jump');
  if ((f.disarmed && m.normal) || m.counter) return interpolate(home,key(f.frame),f.mf/Math.max(3,m.startup));
  const a = key(m.frames[0]), b = key(m.frames[1]);
  const wind = m.startup - Math.min(3,Math.floor(m.startup/3));
  if (m.frames[0] !== m.frames[1] && f.mf < wind) return interpolate(home,a,f.mf/Math.max(1,wind));
  if (f.mf <= m.startup) {
    return m.frames[0] === m.frames[1] ? interpolate(home,b,f.mf/Math.max(1,m.startup)) :
      interpolate(a,b,(f.mf-wind)/Math.max(1,m.startup-wind));
  }
  if (f.frame === 'jump') return interpolate(b,home,(f.mf-m.startup-m.active)/7);
  if (m.type === 'rush' && m.hits > 2 && f.mf <= m.startup+m.active) {
    return interpolate(a,b,(1-Math.cos((f.mf-m.startup)*Math.PI/4))*.5);
  }
  return interpolate(b,home,(f.mf-m.startup-m.active)/Math.max(3,m.total-m.startup-m.active-2));
}

function direction(a, b) {
  return b.clone().sub(a).normalize();
}

function aim(a, b, sourceA, sourceB, roll) {
  const rest = direction(sourceA,sourceB).applyQuaternion(roll);
  return new THREE.Quaternion().setFromUnitVectors(rest,direction(a,b)).multiply(roll);
}

// A limit keeps both forearms and shins their original lengths, even on exaggerated poses.
function joint(root, target, first, second, pole) {
  const d = target.clone().sub(root);
  const span = clamp(d.length(),Math.abs(first-second)+.001,first+second-.001);
  if (d.lengthSq()<1e-8) d.copy(Y).negate();
  d.normalize();
  const plane = pole.clone().addScaledVector(d,-pole.dot(d));
  if (plane.lengthSq()<1e-8) plane.copy(Z).addScaledVector(d,-d.z);
  plane.normalize();
  const along = (first*first+span*span-second*second)/(2*span);
  const middle = root.clone().addScaledVector(d,along).addScaledVector(plane,Math.sqrt(Math.max(0,first*first-along*along)));
  return [middle,root.clone().addScaledVector(d,span)];
}

// Two-bone arm IK onto a grip goal (model space). Exported so a hand can be re-seated after the weapon is corrected.
const segDist = (p, a, b) => {
  const d = b.clone().sub(a), t = clamp(p.clone().sub(a).dot(d) / Math.max(1e-6, d.lengthSq()), 0, 1);
  return p.distanceTo(a.clone().addScaledVector(d, t));
};

// If the elbow ends up inside the torso capsule {a, b, r}, swivel it about the shoulder-wrist line (hand unchanged)
// by the smallest angle that brings it out.
function clearElbow(shoulder, elbow, wrist, avoid) {
  if (!avoid || segDist(elbow, avoid.a, avoid.b) >= avoid.r) return elbow;
  const axis = wrist.clone().sub(shoulder).normalize();
  let best = elbow, bestD = segDist(elbow, avoid.a, avoid.b);
  for (let deg = 10; deg <= 100; deg += 10) {
    for (const s of [1, -1]) {
      const e = elbow.clone().sub(shoulder).applyAxisAngle(axis, rad(deg * s)).add(shoulder);
      const d = segDist(e, avoid.a, avoid.b);
      if (d > bestD) { best = e; bestD = d; }
    }
    if (bestD >= avoid.r) break;
  }
  return best;
}

export function solveArm(rest, chestQ, shoulder, side, goal, close, avoid = null, unarmed = false) {
  const r = rest['upperArm'+side], e = rest['forearm'+side], h = rest['hand'+side], g = rest['grip'+side];
  const sign = side === 'R' ? -1 : 1;
  const bend = V(sign*.58,-.43,-.37).applyQuaternion(chestQ);
  const handVector = g.clone().sub(h);
  const reach = goal.clone().sub(shoulder);
  if (rest.minElbowAngle) {
    const upper = r.distanceTo(e), lower = e.distanceTo(h);
    const minWrist = Math.sqrt(upper*upper + lower*lower - 2*upper*lower*Math.cos(rad(rest.minElbowAngle)));
    const minGrip = minWrist + handVector.length()*.84;
    if (reach.lengthSq() < minGrip*minGrip) {
      // Move an unreachable close guard forward of the shoulder. Extending it
      // radially would lift a high target above the brow and flare the elbow.
      const forward = V(0,0,1).applyQuaternion(chestQ);
      const axial = reach.dot(forward);
      const projected = Math.sqrt(Math.max(0,minGrip*minGrip-reach.lengthSq()+axial*axial));
      reach.addScaledVector(forward,projected-axial);
      goal = shoulder.clone().add(reach);
    }
  }
  const reachPastWrist = reach.normalize().multiplyScalar(handVector.length()*.84);
  let [elbow,wrist] = joint(shoulder,goal.clone().sub(reachPastWrist),r.distanceTo(e),e.distanceTo(h),bend);
  elbow = clearElbow(shoulder, elbow, wrist, avoid);
  const upper = aim(shoulder,elbow,r,e,chestQ);
  const fore = aim(elbow,wrist,e,h,upper);
  let hand = aim(wrist,goal,h,g,fore);
  if (wrist.distanceToSquared(goal) < .00003) hand = fore.clone();
  if (unarmed) {
    const bend = fore.angleTo(hand);
    if (bend > rad(38)) hand.slerp(fore,1-rad(38)/bend);
  }
  const palm = handVector.clone().applyQuaternion(hand).add(wrist);
  return { palm, bones: {
    ['upperArm'+side]: { pos: shoulder, quaternion: upper },
    ['forearm'+side]: { pos: elbow, quaternion: fore },
    ['hand'+side]: { pos: wrist, quaternion: hand },
    ['grip'+side]: { pos: palm, quaternion: close ? hand.clone().multiply(rot(sign*12,0,-sign*31)) : hand },
  } };
}

export function weaponRotation(p) {
  const forward = Y.clone().applyAxisAngle(Z,-rad(p.wa)).applyAxisAngle(X,rad(p.wb)).applyAxisAngle(Y,rad(p.wy));
  const dir = fromAuthor(forward).normalize();
  return new THREE.Quaternion().setFromUnitVectors(Y,dir);
}

export function retarget(rest, height, p, weapon, anchors = {}, offhand = false) {
  const scale = height/1.78;
  const pelvisQ = rot(p.hp,0,0);
  const chestQ = rot(p.lean*.76,-p.twist*.77,-p.tilt).premultiply(pelvisQ);
  // Gaze: the head holds most of its upright, forward rest orientation while the torso leans and twists (up to
  // 16 degrees of the torso turn is taken back), so the face reads like the original model instead of looking at the
  // floor or turning to a profile. p.gaze (animator) fades this out for hit reactions, falls and bows.
  const torsoTurn = 2*Math.acos(Math.min(1,Math.abs(chestQ.w)));
  const level = torsoTurn>1e-4 ? Math.min(.7,rad(16)/torsoTurn)*clamp(p.gaze ?? 1,0,1) : 0;
  const headQ = rot(p.head[0]*.43,-p.head[1]*.61,0).premultiply(chestQ.clone().slerp(GAZE,level));
  const hip = rest.pelvis.clone().add(V(0,p.hy*scale*.79,p.hx*scale*.73));
  const lower = v => v.clone().sub(rest.pelvis).applyQuaternion(pelvisQ).add(hip);
  const torso = v => v.clone().sub(rest.pelvis).applyQuaternion(chestQ).add(hip);
  const p0 = {};
  const set = (name, pos, quaternion) => p0[name] = { pos, quaternion };
  set('pelvis',hip,pelvisQ);
  set('spine',lower(rest.spine).lerp(torso(rest.spine),.46),pelvisQ.clone().slerp(chestQ,.55));
  set('chest',torso(rest.chest),chestQ);
  const neck = torso(rest.neck);
  // The neck carries the head turn: the jaw and chin are skinned between the neck and head bones, so any turn
  // between those two bones shears the lower face. The bend happens at the base of the neck (chest to neck).
  const neckQ = headQ.clone();
  set('neck',neck,neckQ);
  set('head',rest.head.clone().sub(rest.neck).applyQuaternion(neckQ).add(neck),headQ);
  // torso capsule the elbows keep out of (hips to the base of the neck)
  const avoid = { a: hip.clone(), b: torso(rest.neck), r: .125*scale };
  const handSide = weapon === 'yumi' ? 'L' : 'R';
  const otherSide = handSide === 'R' ? 'L' : 'R';
  const weaponQ = weaponRotation(p);
  const toHand = tuple => {
    return V(clamp(tuple[2],-.48,.48)*(weapon==='yumi'?-1:1)*scale,
      torso(rest.chest).y+(tuple[1]-1.24)*scale,
      tuple[0]*scale*.86);
  };
  const rightGoal = toHand(p.wh);
  const leftGoal = toHand(p.oh);
  const grip = {};
  const arm = (side, goal, close) => {
    const shoulder=torso(rest['upperArm'+side]);
    // Let the clavicle follow a high or extended reach before solving the fixed-length
    // upper/lower arm. Keeping that socket pinned made the deltoid fold into the ribs.
    const clavicle=rest['upperArm'+side].distanceTo(rest.neck);
    const lift=smooth((goal.y-shoulder.y+.09*scale)/(.43*scale));
    const forward=smooth((goal.z-shoulder.z-.15*scale)/(.40*scale));
    shoulder.add(V(0,clavicle*.18*lift,clavicle*.105*forward).applyQuaternion(chestQ));
    const collar = rest['clavicle'+side];
    if (collar) {
      const pivot = torso(collar);
      const reach = rest['upperArm'+side].clone().sub(collar);
      const lifted = aim(pivot,shoulder,collar,rest['upperArm'+side],chestQ);
      const angle = chestQ.angleTo(lifted);
      if (angle > rad(20)) lifted.slerp(chestQ,1-rad(20)/angle);
      set('clavicle'+side,pivot,lifted);
      shoulder.copy(reach.applyQuaternion(lifted).add(pivot));
    }
    const out = solveArm(rest, chestQ, shoulder, side, goal, close, avoid, weapon === 'fists');
    for (const [name, bone] of Object.entries(out.bones)) set(name, bone.pos, bone.quaternion);
    grip[side] = out.palm;
  };
  arm(handSide,rightGoal,weapon!=='fists');
  if (anchors.support_grip && p.gripW > 0 && !offhand && weapon !== 'yumi') {
    const support = V(...anchors.support_grip).applyQuaternion(weaponQ).add(grip[handSide]);
    leftGoal.lerp(support,clamp(p.gripW,0,1));
  }
  if (weapon === 'yumi') {
    leftGoal.x = Math.min(leftGoal.x,-.14*scale);
  }
  arm(otherSide,leftGoal,!!anchors.support_grip || offhand);
  for (const [side,foot] of [['R',p.fr],['L',p.fl]]) {
    const r=rest['thigh'+side], e=rest['shin'+side], h=rest['foot'+side];
    const root=lower(r);
    const target=V(h.x+((side==='L'?.027:-.027)+(foot[2] ?? 0))*scale,h.y+Math.max(0,foot[1]-.05)*scale*.86,
      h.z+foot[0]*scale*.72);
    const [knee,ankle]=joint(root,target,r.distanceTo(e),e.distanceTo(h),V(side==='R'?-.04:.04,.05,1));
    const upper=aim(root,knee,r,e,pelvisQ);
    const shin=aim(knee,ankle,e,h,upper);
    set('thigh'+side,root,upper);
    set('shin'+side,knee,shin);
    set('foot'+side,ankle,rot(foot[1]>.12?-18:0,side==='R'?8:-8,0));
  }
  return { bones:p0, grip, weaponQ, supportQ:rot(-16,0,30), pelvisQ };
}
