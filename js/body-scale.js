// Standing height in arena meters, measured from the sole to the crown in bind pose.
export const standingHeight = Object.freeze({
  yosai: 1.9558, natsuko: 1.9050, sachiko: 1.8542,
  akuro: 1.8034, tamotsu: 1.8288, shogen: 1.8034, katsuo: 1.8034,
  yasurugi: 1.8034, rensei: 1.7272, haruki: 1.6764, gendo: 1.8034,
  shizue: 1.6510, mitsue: 1.6510, chihaya: 1.7018, sayo: 1.6256,
});

export const combatScale = id => (standingHeight[id] ?? 1.78) / 1.78;
