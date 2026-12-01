# Integrating Rokugan Showdown into Rokugan Traveler

The fighter is a self-contained web page (`index.html`). It does not read or change any RPG file. It offers four
hooks, so any of them can be wired in by hand later.

## 1. URL launch (simplest)

Open the page with match parameters. The title screen is skipped and the fight starts at once:

```
index.html?p1=natsuko&p2=akuro&arena=plains_of_thunder&cpu=2&difficulty=3&rounds=2&timer=60&return=<url>
```

| Param | Meaning | Default |
|---|---|---|
| `p1`, `p2` | Fighter ids (table below) | required |
| `fighters` | `live` opts into live combat bodies and the interchangeable wardrobe. Omit for the original pre-rendered 3D fight atlases. | atlas |
| `p1Outfit`, `p2Outfit` | In live mode, the wearer's costume id or RPG item id. For example, `fighters=live&p1=natsuko&p1Outfit=miko` selects Hiruma's ceremonial outfit. | default outfit |
| `arena` | Arena id; omitted means `p2`'s home arena | `p2.home` |
| `cpu` | Comma list of CPU-controlled sides: `2`, `1,2` (demo), or empty for two players | `2` |
| `difficulty` | 1 Easy, 2 Normal, 3 Hard, 4 Master | 2 |
| `rounds` | Round wins needed | 2 |
| `timer` | Seconds per round; 0 means no timer | 60 |
| `return` | When the player picks **Continue**, the page goes to this URL with `showdown_winner=<id>` and `showdown_player_won=1/0` appended | — |

Atlas costumes are baked in; `outfits(id)` returns an empty list in atlas mode. In live mode, every fighter has a menu-selectable alternative. Use `outfits(id)` to discover it; `default` selects the wearer's standard outfit. Both modes start each match intact, carry garment damage between rounds, and reach the covered layer by the end of round two. Garment damage does not change item IDs, stats, or weapon actions.

A Traveler event could open the page from a duel or boss trigger and read `showdown_player_won` back on return.

## 2. JavaScript API (same page or an iframe you control)

```js
const RS = window.RokuganShowdown;          // iframe: frame.contentWindow.RokuganShowdown
RS.roster;                                   // [{id, name, clan, weapon, boss}]
RS.arenas;                                   // [{id, name}]
await RS.outfits('rensei');                   // [{id, name, item}]
RS.start({ p1: 'rensei', p2: 'yasurugi', arena: 'kakita_garden', cpu: { 2: true }, difficulty: 3,
           p1Outfit: 'kabuki', rounds: 2, timer: 60, allowRetry: true,
           onReturn: (res) => { /* {winner, playerWon, p1, p2} */ } });
const off = RS.on('matchEnd', (d) => console.log(d)); // returns an unsubscribe function
RS.on('*', (type, data) => {});              // every event
RS.quit();                                    // back to the host (returnTo) or the title
```

## 3. postMessage (iframe or popup, any origin)

Send this message to the game window:
`{ target: 'rokugan-showdown', cmd: 'start', opts: { p1, p2, arena, cpu, difficulty, rounds, timer } }`. Send
`cmd: 'quit'` to leave.

The game posts every event to `window.parent` and `window.opener` as `{ source: 'rokugan-showdown', type, data }`.

## Events

| type | data |
|---|---|
| `matchStart` | `{p1, p2, arena, mode}` |
| `matchLoadError` | `{p1, p2, arena}` when a match asset cannot be loaded |
| `roundStart` | `{round}` |
| `hit` | `{attacker, defender, dmg, move, super?, counter?}` |
| `block` | `{attacker, defender}` |
| `clash` | `{}` |
| `super` | `{fighter, move}` |
| `ko` | `{winner, loser, super}` |
| `matchEnd` | `{winner, side, p1Wins, p2Wins, p1Hp, p2Hp, rounds}`; `winner` is null on a draw |
| `return` | `{winner, playerWon, p1, p2}` when the player leaves the results screen in embed mode |
| `arcadeClear` | `{fighter}` |
| `quit` | `{}` |

## Fighter ids

`natsuko`, `rensei`, `gendo`, `shizue`, `haruki`, `mitsue`, `tamotsu`, `sayo`, `yosai`, `sachiko`, and the bosses
`yasurugi`, `shogen`, `akuro`, `chihaya`, `katsuo`.

## Arena ids

`kaiu_wall`, `kakita_garden`, `dragon_monastery`, `lion_ford`, `phoenix_temple`, `scorpion_rooftops`, `unicorn_steppe`,
`river_bridge`, `squid_shrine`, `plains_of_thunder`.

## 4. Data hooks for an RPG-side port

- `js/roster.js`: names, stats, the 5 moves per fighter, and the RPG skill each move comes from. The weapon key
  matches the RPG's weapon families: yari, katana, tanto, tetsubo, yumi and bo.
- `art/True3d/`: live base, outfit, and equipment GLBs with fit receipts and the wearer-specific costume catalog.
  `js/showdown-rig.json` supplies their bind positions and combat poses.
- `assets/sprites3d/<id>/meta.json`: pre-rendered 3D fight frames. `pages` are outfit textures and `basePages`
  are the aligned covered-body textures. Frames share a root `anchor` and a width of `metersPerFrame` meters.
  `assets/sprites/<id>/` holds the optional `?sprites=2d` cut-outs.
- `assets/arenas/<id>.glb`: Hunyuan3D dioramas. `js/arena.js` sets their rotation, sky, fog, light and particles.
- `assets/music/<id>.ogg`: one looping theme per arena, with seamless loops.

Integration ideas: a dueling-hall side activity, the Lion Ch2 duel bracket (`b_bracket_*`), Rensei's iaijutsu duel
bosses, or a post-game "Road of Blades" unlock.
