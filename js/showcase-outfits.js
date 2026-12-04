export function titleOutfit(looks) {
  return looks.find(({costume}) => costume.startsWith('01-'))?.costume ?? looks[0]?.costume ?? 'default';
}

export function demoOutfit(looks, random = Math.random) {
  return looks[Math.floor(random() * looks.length)]?.costume ?? 'default';
}