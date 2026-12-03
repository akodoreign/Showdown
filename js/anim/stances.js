// Weapon stances and per-fighter victory performances, as sparse edits over the shared pose bank.

// Guard edits applied on top of idle / walk / dash (ground) poses, per weapon kind.
export const STANCE = {
  // iai fighters: knees bent, right hand resting on the hilt, left hand holding the saya mouth
  sheathed: { hy: -.13, lean: 12, twist: -12, wh: [-.04, .99, .15], oh: [.03, .96, .19], gripW: 0, fl: [-.34], fr: [.3] },
  // tetsubo carried on the right shoulder, wide sumo-like base
  tetsubo: { hy: -.12, lean: 9, twist: -18, wh: [.14, 1.36, -.22], wa: -34, fl: [-.3], fr: [.3] },
  // nodachi in hasso: hands high by the right shoulder, the long blade standing up
  nodachi: { hy: -.08, lean: 4, twist: -20, wh: [.16, 1.36, -.1], wa: 14, fl: [-.28], fr: [.26] },
  // bow held low and forward in the bow hand, string hand free near the hip
  yumi: { hy: -.07, lean: 4, twist: -10, wh: [.3, 1.08, -.04], wa: 8, oh: [.04, 1.02, .2] },
  // spear: long low guard, point at the chest of the opponent
  yari: { hy: -.1, lean: 8, wh: [.22, 1.03, -.05], fl: [-.32], fr: [.3] },
  // staff: middle guard
  bo: { hy: -.08, lean: 7, fl: [-.28], fr: [.26] },
  // one-hand blades: knife held forward and low, off hand up
  kodachi: { hy: -.12, lean: 14, twist: -10, wh: [.36, 1.08, -.06], wa: 70, oh: [.26, 1.22, .18], fl: [-.3], fr: [.28] },
  tanto: { hy: -.16, lean: 18, twist: -10, wh: [.3, 1.08, -.08], wa: 165, oh: [.28, 1.2, .2], fl: [-.32], fr: [.26] },  // reverse grip
  fists: { hy: -.1, lean: 8, wh: [.24,1.49,-.18], oh: [.31,1.53,.16] },
};

// Per-fighter flavour on top of the weapon stance.
export const FLAVOUR = {
  yosai: { hy: -.14, lean: 4, twist: -26, oh: [.36, 1.3, .12], wh: [.12, 1.08, -.12] },     // calm monk guard, open hands
  akuro: { hy: -.08, lean: 14, twist: -24, wh: [.36, 1.3, -.1], oh: [.48, 1.42, .1] },       // hunched brawler
  shogen: { hy: -.08, lean: 8 },                                                              // old lion: upright
  gendo: { wh: [.26, 1.04, -.1], wa: 96, oh: [.38, 1.16, .2] },                              // bo tucked, jitte forward
  natsuko: { lean: 10 },
  sayo: { hy: -.16, lean: 15 },
  mitsue: { hy: -.2, lean: 22 },
  chihaya: { hy: -.14, lean: 12, twist: -6 },
};

// Breathing size per fighter (big bodies heave more, monks and the silent blade less).
export const BREATH = { yosai: .7, yasurugi: .6, sachiko: 1.4, akuro: 1.35, shogen: 1.2, katsuo: .8 };

// Victory: list of beats {key, edit, d (frames to reach), draw (1 = blade out for sheathed fighters)}.
// The last beat is held with breathing.
export const VICTORY = {
  // chiburi (flick the blood off) then noto (slow resheathe), head bowed
  iai: [
    { key: 'heavy_s', edit: { hy: -.18 }, d: 10, draw: 1 },
    { key: 'med_w', edit: { wa: 100, wy: 60, hy: -.12 }, d: 18, draw: 1 },
    { key: 'sheathe_w', d: 16, draw: 1 },
    { key: 'sheathe_s', d: 22, draw: 0 },
    { key: 'sheathe_s', edit: { hy: -.08, lean: 6, head: [18, 0] }, d: 26, draw: 0 },
  ],
  sachiko: [
    { key: 'slam_w', d: 12 },
    { key: 'slam_s', d: 7 },
    { key: 'idle', edit: { hy: -.02, lean: -6, wh: [.3, 1.05, -.1], wa: 2, head: [-14, 6], fl: [-.24], fr: [.26] }, d: 28 },
  ],
  natsuko: [
    { key: 'spin_w', d: 10 },
    { key: 'spin_s', d: 10 },
    { key: 'idle', edit: { hy: 0, lean: -4, wh: [.2, 1.15, -.05], wa: 0, head: [-10, 8], fl: [-.18], fr: [.18] }, d: 20 },
  ],
  yosai: [{ key: 'pray_w', d: 16 }, { key: 'pray_s', d: 24 }],
  akuro: [{ key: 'roar_w', d: 14 }, { key: 'roar_s', d: 14 }, { key: 'victory', edit: { wh: [.3, 1.6, -.2] }, d: 30 }],
  gendo: [{ key: 'study_s', d: 20 }, { key: 'point_s', d: 12 }],
  haruki: [{ key: 'pray_w', d: 18 }, { key: 'pray_s', d: 26 }],
  tamotsu: [{ key: 'openarms_w', d: 14 }, { key: 'openarms_s', d: 20 }],
  katsuo: [{ key: 'cast_w', d: 16 }, { key: 'cast_s', d: 18 }, { key: 'charm_s', edit: { head: [8, 0] }, d: 26 }],
  mitsue: [{ key: 'vanish_w', d: 14, draw: 1 }, { key: 'sheathe_s', d: 18, draw: 0 }, { key: 'vanish_s', edit: { hy: -.42 }, d: 18 }],
  chihaya: [{ key: 'flurry_s', d: 10, draw: 1 }, { key: 'sheathe_s', d: 18, draw: 0 }, { key: 'charm_s', d: 16 }],
  shizue: 'iai+command',
  shogen: 'iai+roar',
  rensei: 'iai',
  yasurugi: 'iai',
  sayo: 'iai+remedy',
};

export function victoryFor(id) {
  let v = VICTORY[id];
  if (typeof v !== 'string') return v ?? [{ key: 'victory', d: 18 }];
  const [base, extra] = v.split('+');
  const out = VICTORY[base].slice();
  if (extra) out.push({ key: extra + '_s', d: 22, draw: 0 });
  return out;
}

// Weapon-specific key poses: sparse edits over the shared bank key of the same name (the bank's club / blade / bow
// classes reuse the sword keys). Applied whenever the animator reads a key for that weapon.
export const KEYS = {
  tetsubo: {
    // overhead smash: club cocked far behind the head, then driven into the ground in front
    heavy_w: { hy: -.02, lean: -14, twist: -26, wh: [-.04, 1.66, -.06], wa: -78, fl: [-.3], fr: [.22] },
    heavy_s: { hx: .14, hy: -.26, lean: 30, twist: 10, wh: [.64, .9, 0], wa: 126, fl: [-.4], fr: [.56] },
    // sweeping swing: club wound back to the right, then swept flat across the front
    med_w: { hy: -.12, lean: 4, twist: -48, wh: [-.08, 1.14, -.36], wa: 96, wy: 128, fl: [-.32], fr: [.26] },
    med_s: { hx: .08, hy: -.16, lean: 14, twist: 34, wh: [.5, 1.04, .12], wa: 98, wy: -58, fl: [-.34], fr: [.42] },
    light: { hy: -.1, lean: 16, twist: 8, wh: [.5, 1.08, 0], wa: 104, fl: [-.3], fr: [.38] },
    cr_heavy: { hy: -.42, lean: 26, twist: 20, wh: [.56, .58, .1], wa: 118, wy: -40, fl: [-.36], fr: [.5] },
    slam_w: { wh: [-.04, 1.7, -.06], wa: -82, lean: -16 },
    slam_s: { hx: .12, hy: -.28, lean: 30, wh: [.66, .86, 0], wa: 124, fl: [-.4], fr: [.54] },
  },
  tanto: {
    // reverse grip: blade runs down from the fist; quick stabs and slashes
    light: { hx: .06, hy: -.14, lean: 22, twist: 12, wh: [.62, 1.16, 0], wa: 150, oh: [.2, 1.18, .2], fl: [-.3], fr: [.4] },
    med_w: { hy: -.14, lean: 10, twist: -30, wh: [.12, 1.4, -.18], wa: 175, oh: [.3, 1.2, .2] },
    med_s: { hx: .08, hy: -.2, lean: 26, twist: 26, wh: [.6, .98, .08], wa: 150, wy: -40, oh: [.12, 1.16, .22], fr: [.44] },
    heavy_w: { hy: -.26, lean: 26, twist: -36, wh: [-.02, 1.08, -.24], wa: 172, oh: [.36, 1.22, .18], fl: [-.42], fr: [.2] },
    heavy_s: { hx: .2, hy: -.24, lean: 30, twist: 34, wh: [.78, 1.12, .02], wa: 120, oh: [-.05, 1.1, .24], fl: [-.5], fr: [.62] },
    lunge_s: { wa: 120 },
    flurry_w: { wa: 170 }, flurry_s: { wa: 140 },
    victory: { wa: 170 },
  },
  kodachi: {
    // forward grip, fencing stabs with the off hand up
    light: { hx: .06, hy: -.12, lean: 18, twist: 14, wh: [.68, 1.2, 0], wa: 92, oh: [.16, 1.28, .22], fl: [-.3], fr: [.42] },
    med_w: { hy: -.12, twist: -34, wh: [.1, 1.34, -.24], wa: 30, wy: 60, oh: [.3, 1.26, .2] },
    med_s: { hx: .08, hy: -.16, lean: 20, twist: 24, wh: [.6, 1.04, .08], wa: 118, wy: -40, oh: [.16, 1.22, .22], fr: [.44] },
    heavy_w: { hy: -.2, lean: 16, twist: -30, wh: [.06, 1.1, -.12], wa: 88, oh: [.38, 1.3, .16], fl: [-.42], fr: [.22] },
    heavy_s: { hx: .2, hy: -.24, lean: 28, twist: 30, wh: [.82, 1.18, 0], wa: 90, oh: [-.05, 1.14, .24], fl: [-.5], fr: [.64] },
  },
  yumi: {
    // kyudo: raise the bow (uchiokoshi), draw down to full (kai), release (hanare)
    draw_w: { hy: -.06, lean: -4, twist: -30, wh: [.1, 1.6, -.02], wa: 6, oh: [.08, 1.62, .1] },
    draw_s: { hy: -.08, lean: 2, twist: -38, wh: [.66, 1.34, 0], wa: 8, oh: [-.12, 1.38, .16], head: [0, 20] },
    // bow-limb strikes for the normals
    light: { hx: .05, lean: 14, twist: 10, wh: [.58, 1.24, 0], wa: 60, oh: [.1, 1.1, .2], fr: [.36] },
    heavy_w: { lean: -10, twist: -24, wh: [.02, 1.6, -.04], wa: -40 },
    heavy_s: { hx: .12, hy: -.16, lean: 24, twist: 14, wh: [.6, 1.0, 0], wa: 118, fr: [.5] },
  },
};
