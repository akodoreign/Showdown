# ui-native.md — DOM/CSS UI inventory + the native UI stack decision (unit U7)

Status: RESEARCH COMPLETE 2026-12-05. Every repo fact below was measured this session against the
working tree (branch `Qwen-4-test`) with targeted grep/sed/read; every external claim cites a
primary source (docs.rs, GitHub, crates.io, official license pages). Scope: U7 (UI/screens) —
`js/ui.js` (474 lines), `css/style.css` (261 lines, the only project stylesheet), the menu-nav half
of `js/input.js` (232 lines), plus the DOM-coupled modules `js/showcase.js`, `js/tour.js`,
`js/anim/motion-browser.js`, `js/train-viz.js`. Prereq: read `renderer-wgpu.md` (U4) and
`input-motion-clip.md` (U6) before porting any U7 screen — the compositing and input seams both
land there. No builds were run; no repo file was modified.

Decision in one line: **drive egui 0.37 + egui-wgpu 0.37 from the port's own winit 0.30.13 / wgpu 30
loop (no eframe host, no WebView), render the 3D scene first and egui's paint jobs onto the same
swapchain pass via `egui_wgpu::Renderer::render`, hand-paint the HUD with epaint shapes/meshes,
feed every screen a `MenuNav` struct produced by the U6 action layer instead of DOM events, bundle
Shippori Mincho (OFL-1.1) for the brush/mincho family and discover system fonts (fontique) for the
sans — floem and iced are set aside (pre-v1 / wrong shape for UI-over-own-3D), `makeui` does not
exist as a Rust crate.**

---

## 1. Measured fact base (the current UI)

### 1.1 Composition model — DOM stacked over the WebGL canvas

The game is one canvas plus one overlay root, composited by the browser:

- `index.html:12-13`: `<canvas id="view">` (the Three.js scene) and `<div id="ui">` are siblings in
  `<body>`; the only stylesheet is `css/style.css` (`index.html:8`).
- `css/style.css:8`: `#view { position: fixed; inset: 0; … }` — the 3D scene fills the window.
- `css/style.css:9-10`: `#ui { position: fixed; inset: 0; pointer-events: none; }` and
  `#ui > * { pointer-events: auto; }` — the UI root is transparent to the mouse except its children.
- Stacking order inside `#ui` (all `position: absolute; inset: 0` unless noted):
  `.screen` base layer (`style.css:12`) → `.hud` with `pointer-events: none !important`
  (`style.css:105`) → `.overlay` at `z-index: 20` (`style.css:93`) → `.toast` at `z-index: 50`
  (`style.css:16`); the attract-tour bar is appended to `document.body` at `z-index: 50`
  (`js/tour.js:11-12`), the motion-browser overlay reuses `.overlay` (`js/anim/motion-browser.js:10`).
- `UI.clear()` (`js/ui.js:26`) removes every screen child but keeps the HUD element; `UI.screen(cls)`
  (`js/ui.js:27`) is the "replace the base screen" primitive.

**Port implication:** there is no z-index system to reproduce — the Rust frame loop simply draws in
order: 3D scene → HUD → screens/overlays → toast. One wgpu swapchain, explicit draw order
(§2.4). Pointer transparency (`pointer-events: none` on `#ui`/`.hud`) maps to "the HUD consumes no
mouse input"; egui areas are interactive only where widgets exist.

### 1.2 Screen and state inventory (every screen, with file:line)

| Screen / state | Builder | Styles | Notes |
|---|---|---|---|
| Title | `js/ui.js:30-36` (`UI.title`) | `style.css:24-31` | 剣風録 kanji 92px red (`:26`), h1 54px (`:27`), gold uppercase tagline letterspacing .3em (`:28`), dim footer (`:29`); radial scrim (`:24`); 3D showcase fighters behind (`js/main.js:138-143`, FRAME `title` = dist 5.6 / ndc 0.64 / shift −0.15, `js/showcase.js:9-14`) |
| Menu list (shared widget) | `js/ui.js:37-49` (`UI.menu`) | `style.css:19-21` | row scrim gradient + double text-shadow (`:20`, strengthened by 01f59c8), selected row = red gradient + glow (`:21`); nav = up/down wrap, ok/start pick (`js/ui.js:43-47`) |
| Title menu items | `js/main.js:144-155` | — | 9 items: Arcade, Versus 2P, Versus CPU, Training Dojo, Move List, Controls, Options, Difficulty cycle, Voices cycle |
| Character select | `js/ui.js:52-148` (`UI.select`) | `style.css:34-59` + live variant `:224-232` | 15 roster cells, 5 columns (`js/ui.js:138` `cols = 5`), `aspect-ratio: 108/136` (`style.css:38`), clan-tinted gradient via `color-mix(in srgb, var(--clan) 35%, #111)` (`:38`), BOSS badge (`:41`, 5 of 15 fighters are bosses — `grep -c "boss: true" js/roster.js` = 5); P1/P2 cursors red `#ff4a3a` / blue `#3a9aff`, both = `#c86aff` (`:42-44`); preview panels with bust, name/title/clan/weapon, outfit `<select>`, 4 palette swatches, special-move list (`js/ui.js:78-100`); confirm+palette with 350 ms lock cue (`js/ui.js:113-125`); mirror match shifts P2 palette (`:122`); per-player nav via `menuFor` (`:131-146`) |
| Stage select | `js/ui.js:170-190` (`UI.stage`) | `style.css:62-68` | Random tile with 運 kanji (`js/ui.js:174,177`), 10 arena tiles `assets/stages/<id>.webp` (`:177`; 30 webps = 10 arenas × base/far/middle, `ls assets/stages/*.webp | wc -l` = 30), 4-column nav (`:186`), random pick uses `Math.random` (`:182`) |
| VS / intro card | `js/ui.js:193-201` (`UI.versus`) | `style.css:71-83` + live variant `:233-234` | split diagonal gradient `linear-gradient(100deg, …)` (`:71`), busts slide in (slideL/slideR `.5s ease-out`, `:74,81-82`), VS mark `pop .6s` scale 3→1 (`:78,83`), loading bar width transition `.2s` (`:80`, driven by `UI.loading(p)`, `js/ui.js:202`) |
| Results | `js/ui.js:205-213` (`UI.results`) | `style.css:86-90` | winner bust + quote on clan-tinted gradient (`color-mix`, `:87`), loser bust grayscale+mirrored (`:88`); mode-dependent items built in `js/main.js:315-328` (arcade: Next opponent / The road is walked; versus: Rematch / Character select / Title) |
| Pause overlay | `js/ui.js:215-219` (`UI.pause`) | `style.css:93-99` | items in `js/main.js:280-287`: Resume, Step one frame + Motion library (training only), Move List, Options, Restart, Quit to Title |
| Options overlay | `js/ui.js:222-249` (`UI.options`, commit b37131b) | `style.css:253-259` | Music/SFX/Voices range sliders 0–1 step 0.05 (`:227-229`), voice-language cycle ja/en/off (`:230,239-243`), screen-shake + screen-flash checkboxes (`:231-232,244-245`), gold `accent-color: #e8b84a` on native inputs (`style.css:255-256`), Done button, click-outside closes (`:247`) |
| Move list overlay | `js/ui.js:251-260` (`UI.moveList`) | `style.css:100-101, 260-261` | per-fighter bust + frame-data table (startup/active/recovery/dmg), UNIVERSAL moves, `font-variant-numeric: tabular-nums` on frame cells (`:261`) |
| Controls overlay | `js/ui.js:261-313` (`UI.controls`) | `style.css:102` | key tables per player, pad-preset `<select>`, Heavy-Kick remap `<select>` with collision rules (`:264-273`), pad-assign buttons (`:289`); left/right cycles pad presets unless a `<select>` has focus (`:292-296`) |
| Interstitial cards (arcade) | `js/ui.js:167` (`UI.card`); content in `js/main.js:337-360` | `style.css:235-244` | bossIntro 最後の敵 · The Final Opponent (`main.js:350`), ending 終 · The Road of Blades is walked + `— fin —` (`main.js:357`); cardin `.7s` slide (`style.css:236-237`); live 3D fighter on the left via showcase `ending` mode (`main.js:342`, FRAME `ending` = 4.2/0.42/−0.06) |
| Toast | `js/main.js:73` | `style.css:16` | bottom-center, gold border, auto-removes after 2500 ms |
| Attract-tour bar | `js/tour.js:11-12` | inline `cssText` | fixed bottom bar, `rgba(0,0,0,.6)`, `z-index:50`, `font:14px Segoe UI`; drives the game through synthetic `KeyboardEvent`s |
| Motion browser (training debug) | `js/anim/motion-browser.js:6-16` | inline `cssText` | transparent `.overlay` + `#17171a` bottom bar, search input + select + buttons |
| Error card | `js/main.js:243-245` | `style.css:235-244` | "Could not load this match" + Return to title |

Dead CSS worth dropping in the port: `.title-art` (`style.css:30-31`) references `../art/title.png`,
which does not exist (`ls art/` has no `title.png`), and no JS ever creates a `.title-art` element
(grep across `js/` → zero hits).

### 1.3 In-match HUD inventory (`js/ui.js:341-474`, the `HUD` class; `css/style.css:104-219`)

The HUD DOM is built once (`js/ui.js:343-353`) and updated every tick from `Match.render()` →
`hud.update(this)` (`js/game.js:721`, call site inside `render()` at `js/game.js:655`); the JS side
caches nodes and only writes on change (`js/ui.js:355-359, 375`). Elements, with the exact look:

- **Life bars** (`style.css:110-116, 212-213`): skewed `skewX(∓18deg)` (`:110-111`), red
  "damage-taken" bar that waits 30 frames then drains 0.006/frame (`js/ui.js:378-381`), gold hp bar
  `linear-gradient(180deg,#fff4a0,#e8b020 60%,#b07010)` with `transition: width .05s` (`:114`),
  white gloss stripe `::after` (`:213`), danger state < 25 % hp blinks `brightness(1.5)` `.4s
  infinite alternate` (`:115-116`, `js/ui.js:386`); arcade finish = 3px lacquer `#120c06` border +
  2px gold `#c89a48` outline + inset shadow (`:212`).
- **Portraits** (`style.css:108-109, 214`): 74×92 bust, clan-colored border, mirrored for P2; mood
  swaps neutral → hurt (< 30 % hp) → angry (raging) with onerror fallback (`js/ui.js:387-388`).
- **Names** (`style.css:117-118, 215`): brush font, `#f6e2a8`, triple text-shadow (glow + 2px hard
  offset + −1px counter-offset).
- **Round pips** (`js/ui.js:389`, `style.css:119-120`): `●`×wins + `○`×remaining, gold / `#665`.
- **Rage bars** (`style.css:121-127`, `js/ui.js:384`): 30 % width, red gradient `#801010→#ff4020`,
  怒 label above; while raging the fill tracks `rageT/600` and the bar glows `#ff3010`.
- **Buffs line** (`js/ui.js:390-393`, `style.css:128-129`): `focus ×n`, `disarmed`, `#9ad8ff`.
- **Clock** (`js/ui.js:396-397`, `style.css:130, 162, 216-218`): brush font 46px; arcade finish =
  92×70 plaque, radial-gradient background, octagonal `clip-path: polygon(12% 0, 88% 0, 100% 30%, …)`
  (`:218`); ≤ 10 s → `#ff6040` + blink `.5s` (`:162`); training shows `∞`.
- **Announcements** (`js/ui.js:457-461`, `style.css:131-140`): `ann` keyframe scale 2.2→1 over 1.4s;
  kinds: `参る！ Fight!` at fightFrame−30 (`js/game.js:104`), `鍔迫り合い Clash!` small
  (`game.js:331`), KO = `一閃 ISSEN` / `一本！ Ippon!` at 110px with a brush-stroke `clip-path`
  `::before` that scales in `.35s` (`style.css:134-139`, `game.js:494`), `Time!` (`game.js:503`).
- **Damage popups** (`js/ui.js:462-465`, `style.css:141-144`): brush font 26px, `popup` keyframe
  rise+fade 1.2s, removed on a 1200 ms timeout; colors from `game.js:649` (e.g. rage `0xff3020`,
  perfect `0xffd34a` per prior measurement).
- **Super cut-in** (`js/ui.js:466-472`, `style.css:145-160`): band at top 9 % height 25 % with
  angled `clip-path: polygon(0 18%, 100% 0, 100% 82%, 0 100%)` (`:155`), clan-color
  `color-mix` gradient (`:156`), moving highlight lines `repeating-linear-gradient` animated
  `cutlines .8s linear` (`:157-158`), angry bust slides in `cutimg .8s` (`:149,151`), move name 58px;
  clears after 820 ms (`js/ui.js:471`). The 3D side reacts: lens shift drops to 0.06 while
  `hud.cutFighter` is set during freeze (`js/game.js:715-719`).
- **Round stamp** (`js/ui.js:438-442`, `style.css:178-186`): 120×120 hanko, radial red gradient
  `#d8302a→#9a1410`, 5px `#f2d8c8` border, radius 10px, `rotate(-7deg)`, slam-in
  `cubic-bezier(.2,1.6,.5,1)` overshoot `.42s` + 1.5s fade (`:183,185-186`); kanji 壱弐参肆伍陸漆,
  final round 決 + "Final Round" (`js/game.js:61-62`).
- **Brush wipe** (`js/ui.js:444` + `brushStroke()` at `js/ui.js:316-338`, `style.css:187-189`): a
  1400×360 canvas-generated dry-brush texture (520 bristle streaks, ragged edges, red undertone via
  `source-atop`) sweeps `translateX(280vw)` over 1.05s `cubic-bezier(.5,0,.5,1)` between rounds
  (`js/game.js:528`).
- **Combo counter** (`js/ui.js:445-450`, `style.css:190-194`): `<b>n</b><span>連撃 hits</span>`,
  `cpop .2s` scale punch on each hit, fade-out `opacity .5s .3s` delay.
- **Callouts** (`js/ui.js:451-455`, `style.css:195-202`): 先手 First Strike / 返し Reversal /
  迎撃 Counter Hit (`js/game.js:435-437`), slide-in keyframes mirrored per side, 1.3s.
- **Victory banner** (`js/ui.js:400-406`, `style.css:203-209`): lacquer box with gold outline at
  bottom 7 %, happy bust, name + `· 完勝 Perfect` when hp full, quote; opacity/transform `.4s`
  transition (`js/game.js:524`).
- **Screen flash** (`js/ui.js:473`, `style.css:152`): full-white overlay, JS-driven opacity
  transition `.35s`, gated on `settings.flash`; screen shake gated on `settings.shake`
  (`js/game.js:652`).
- **Training dojo panel** (`js/ui.js:408-436`, `style.css:164-176`, commit 44ac181): input-history
  list (refreshed every 4 ticks, `:411`), frame-data table with pos/neg colors (`:414-419, 176`),
  three tool buttons with `<kbd>` chips — Dummy T / Boxes G / Step 1f F (`:420-423`); the hitbox
  wireframes themselves are 3D-scene objects (`js/train-viz.js:6,17,20`: HURT `0x39d7ff`, HIT
  `0xff3355`, `depthTest:false`, `renderOrder 999`), not DOM.

Re-trigger pattern throughout: `classList.remove('go'); void el.offsetWidth; classList.add('go')`
(`js/ui.js:441,444,448,454,460,470`) — the Rust port replaces this with an explicit animation
clock restart (§3.3).

### 1.4 Design tokens

- Palette (`style.css:2`): `--ink #f4ecdc`, `--dim #b9ab92`, `--red #c0272d`, `--gold #e8b84a`,
  `--panel rgba(14,10,8,.82)`; page background `#08060a` (`:7`). Per-fighter accent colors flow in
  as `--clan` / `--c` custom properties from `js/roster.js` colors (`js/ui.js:59,81,84,195,207`;
  cut-in `js/ui.js:469`).
- Fonts (`style.css:3-4`): `--brush: "Yu Mincho", "Hiragino Mincho ProN", "MS Mincho", serif`;
  `--sans: "Segoe UI", system-ui, sans-serif`. **Zero `@font-face`, zero webfonts** — grep for
  `@font-face|fonts.googleapis|@import` across `css/`, `index.html`, `js/` returns nothing; the only
  other font reference is the tour bar's inline `Segoe UI` (`js/tour.js:12`). The approved look is
  therefore a *system-font* look (§2.3 for the licensing consequence).
- Radii: almost entirely 0 (sharp corners); exceptions: toast 4px (`:16`), kbd 3px (`:175`), hanko
  10px (`:181`).
- Borders: 1–3px solids; the arcade HUD finish is black lacquer `#120c06` + gold piping `#c89a48` /
  bronze `#8a6038` (`:212,214,217,219`); portrait borders take the clan color (`:108,214`).
- Shadows: **23 `text-shadow` and 10 `box-shadow` declarations** (counts verified with grep this
  session) — legibility over bright 3D art is a first-class concern (commits 01f59c8, 270b923 exist
  solely for this).
- Modern-CSS dependencies to re-express as computed values in Rust: `color-mix(in srgb, …)`
  (`:38,87,145,156`), `:has()` selectors (`:224-226,234`), `clip-path` polygons (`:137,155,218`),
  `aspect-ratio` (`:38`), `accent-color` (`:255-256`), `font-variant-numeric: tabular-nums`
  (`:261`), `skewX` transforms (`:110-111`), fluid sizing `min()/max()/vw/vh` (`:35,37,95,203`).
  None of these need a CSS engine — each is a few lines of Rust (lerp, polygon mesh, clamp).

### 1.5 Animation inventory

- **17 `@keyframes`** (grep count verified): slideL `:81`, slideR `:82`, pop `:83`, blink `:116`,
  brush `:139`, ann `:140`, popup `:144`, cut `:150`, cutimg `:151`, cutlines `:158`, stamp `:185`,
  stampfade `:186`, wipe `:189`, cpop `:194`, callout `:201`, callout2 `:202`, cardin `:237`.
- **6 CSS `transition:` declarations**: menu row color `.1s` (`:20`), VS loading width `.2s` (`:80`),
  hp width `.05s` (`:114`), combo-out opacity `.5s .3s` (`:193`), victory opacity/transform `.4s`
  (`:205`), VS live-img opacity `.3s` (`:233`); plus the JS-driven flash transition `.35s`
  (`js/ui.js:473`).
- **JS-driven timing**: popup removal 1200 ms (`js/ui.js:464`), cut-in clear 820 ms (`:471`), select
  lock cue 350 ms (`:124`), toast 2500 ms (`js/main.js:73`), card min-dismiss 1200/2500 ms
  (`js/main.js:339,358`), results delay 600 ms (`js/main.js:116`).
- Easings that must be transcribed, not approximated: `cubic-bezier(.2,1.6,.5,1)` (stamp overshoot,
  `style.css:183`), `cubic-bezier(.5,0,.5,1)` (wipe, `:188`), `ease-out` (most others).

### 1.6 UI ↔ 3D coupling (the showcase seam)

The menus pose live 3D fighters *behind* the DOM, positioned by DOM measurement:

- `UI.selectTarget()` (`js/ui.js:152-158`) reads `getBoundingClientRect()` of each `.pv` panel and
  the `.nm` name lines, then calls `showcase.setTarget({ top, bottom, width, cx })`.
- `Showcase.setTarget` (`js/showcase.js:107`) → `layout()` converts the pixel centers to NDC:
  `ndcX = T.cx.map(x => 2 * x / W - 1)` (`js/showcase.js:126`), fighter x = `ndcX[i] * half`
  (`:132`), per-screen camera distance from the FRAME table (`js/showcase.js:9-14`).
- `UI.markLive()` (`js/ui.js:159-162`) toggles `.live` classes; the `:has(.pv.live)` CSS variants
  (`style.css:224-232`) make the select panels transparent so the 3D fighter shows through, and
  `.vs .side.live img { opacity: 0 }` (`:233`) hides busts once the live model loads.
- Title and interstitial cards also run the showcase (`js/main.js:138-143, 342`) with their own
  FRAME entries.

**Port implication:** the UI layout must publish anchor rects (or equivalent NDC targets) to the 3D
showcase *before* the scene pass of the same frame, or the select grid's deterministic layout can
compute anchors analytically. Either way the frame order is layout → 3D → UI-overlay, and the
`live`/transparent-panel states become plain booleans on the UI state (§3.2).

### 1.7 Approved-look commits (the ADR-002 oracle on this branch)

All four are dated 2026-12-04 (`git show --stat`):

- **b37131b** "Add an Options menu with audio volumes and accessibility toggles" — css/style.css +9
  (`.optrow`/`.optdone` rows, gold accent), js/ui.js +34 (`UI.options`), js/settings.js new (13
  lines, `rs_settings`), js/audio.js 2, js/game.js 3 (shake/flash gating), js/main.js 2.
- **01f59c8** "Strengthen title menu and subtitle contrast over bright stage art" — css/style.css
  only (2+/2−): deeper center scrim (74 %) + base text-shadow on `.menu li` (`style.css:20`),
  shadow on `.title .tag` (`:28`).
- **270b923** "Select screen: help-line contrast and vertical grid balance" — CHANGELOG-live.md +1,
  css/style.css 3 (2+/1−): `.select .hint` color `#b3a382` (`style.css:14`), `.sel-wrap .grid`
  vertical centering (`:36`).
- **44ac181** "Training dojo: dummy behaviors, hitbox overlay, frame step" — css/style.css +4
  (`.ttools` buttons + `kbd` chips, `style.css:172-175`), js/train-viz.js new (44 lines), js/ui.js
  +18 (tool buttons), js/game.js +25 (dummy cycle, frame step), js/main.js +26 (T/G/F shortcuts).

These four commits + the current `style.css`/`ui.js` *are* the approved look: the Rust UI's parity
gate is screenshot comparison against the JS game running these exact rules (ADR-002).

### 1.8 Persistence surface (localStorage → ADR-006 appdata JSON)

Seven keys, measured:

| Key | Shape | Code |
|---|---|---|
| `rs_settings` | `{ shake: bool, flash: bool }` | `js/settings.js:3-4,12` |
| `rs_audio` | `{ m, s, v, lang }` (music/sfx/voice volumes + voice language) | `js/audio.js:63,164` |
| `rs_diff` | number 1–4 | `js/main.js:52,152` |
| `rs_keys` | per-player keymap overrides | `js/input.js:36,68` |
| `rs_pad` | custom pad map | `js/input.js:37,86` |
| `rs_pad_preset` | `'modern' \| 'classic' \| 'custom'` | `js/input.js:39,82,86` |
| `rs_padowner` | gamepad index → player number | `js/input.js:45,67` |

ADR-006 (`rust/DECISIONS.md:78-88`): fresh saves, identical semantics, JSON under
`%LOCALAPPDATA%\Rokugan Showdown`. **Note:** ADR-006's enumeration lists six keys and omits
`rs_pad_preset` — it must be included (open question 4).

### 1.9 Menu input model (what the UI actually consumes)

Menus are driven by *game inputs*, not DOM events (DOM events only exist for mouse):

- `Input.menu()` (`js/input.js:153-164`) OR-merges pressed-edge nav across **both** players:
  `{ up, down, left, right, ok: A|C, back: B|back, start, costume }`.
- `Input.menuFor(p)` (`js/input.js:165-170`) is the per-player variant plus `palette` edges
  (A→0, C→1, D→2, start→3, else −1) — used by character select so two players cursors simultaneously
  (`js/ui.js:131-146`).
- Routing in `App.tick()` (`js/main.js:102-121`): overlay first (ok/back/start closes it, else
  `overlay.nav?.(m)`) → pause (`paused.nav(m)`) → match (`start` pauses) → `screen?.nav?.(m)`.
- Button semantics come from U6: `pressed(p, name)` = fresh edge (`js/input.js:150`); the pad map is
  the standard mapping with `CLASSIC_PAD`/`DEFAULT_PAD` presets (`js/input.js:15-16`); PlayStation
  glyphs ✕○□△ live in `PAD_LABELS.ps` (`js/input.js:20`).
- Numpad arrow glyphs for the move lists: `ARROWS = {1:'↙',2:'↓',3:'↘',4:'←',5:'',6:'→',7:'↖',8:'↑',9:'↗'}`
  (`js/ui.js:13`), air inputs prefixed `(air) ` (`:15`), `S` → "Slash" else "Kick" (`:16`).

**Port implication:** U7 consumes a `MenuNav { up, down, left, right, ok, back, start, costume,
palette: i8 }` struct emitted by the U6 action layer — a 1:1 port of `menu()`/`menuFor()`. No DOM
events, no synthetic key dispatch (the tour's `KeyboardEvent` hack, `js/tour.js`, becomes direct
`MenuNav` injection; see open question 6).

### 1.10 Content scale (what must render, and the glyph set)

- **15 fighters** (`js/roster.js`, 5 bosses), **10 arenas** (`js/arena.js:11-21`, each with
  yaw/sky/fog/light/amb/music + `dark`/`night` flags), 30 stage webps, bust moods: 8 travelers ship
  5 expressions (angry/determined/happy/hurt/neutral — `ls assets/busts/natsuko/` = 5 files), the
  rest neutral-only (`MOODS` set, `js/ui.js:11`).
- **Japanese strings the UI must render** (glyph-coverage checklist for the bundled font):
  剣風録 (`js/ui.js:33`), 怒 (`:345,347`), 連撃 (`:447`), 完勝 (`:403`), 決 + 壱弐参肆伍陸漆
  (`js/game.js:61-62`), 参る！ (`:104`), 鍔迫り合い (`:331`), 一閃 / 一本！ (`:494`), 先手 / 返し /
  迎撃 (`:435-437`), 運 (`js/ui.js:177`), 最後の敵 (`js/main.js:350`), 終 (`:357`), 日本語
  (`js/ui.js:224`, `js/main.js:153`).
- **Symbol set:** ↙↓↘←→↖↑↗ (`js/ui.js:13`), ● ○ (`:389`), ✕ ○ □ △ (`js/input.js:20`), ✔
  (`style.css:55`), · — — " " (quotes, `style.css:209`), ∞ (`js/ui.js:396`).
- **Determinism aside:** the UI uses unseeded `Math.random` in three cosmetic places — random arena
  pick (`js/ui.js:182`), title-screen showcase pair (`js/main.js:138`), brush-stroke texture
  (`js/ui.js:324-332`). These are outside the sim (ADR-007 governs `Match.rng`), but for
  reproducible parity screenshots the port should seed them from the session Rng or a fixed seed
  (open question 5).

---

## 2. Options (primary-source research)

### 2.1 Candidates judged

Criteria: (1) per-pixel transparency over the 3D scene at 60 fps; (2) custom-widget fidelity
(skewed bars, clip-path polygons, hanko, brush wipe); (3) text quality (custom fonts, CJK,
hinting/kerning); (4) animation-timeline control; (5) size/maintenance in 2025–26; (6) ADR-001
(no WebView, own winit+wgpu loop).

| Candidate | Verdict | Deciding facts (sources) |
|---|---|---|
| **egui 0.37 + egui-wgpu 0.37 on the port's own loop** | **RECOMMENDED** | Immediate mode; `Renderer::render` draws "onto an existing wgpu renderpass" (docs.rs/egui-wgpu/latest/egui_wgpu/struct.Renderer.html); maintainer explicitly blesses "an egui window … on top of your own content … you'd be in charge of drawing egui" (github.com/emilk/egui/issues/3369); epaint = standalone 2D shape/text tessellation (docs.rs/epaint); version-aligned: egui-wgpu 0.37.0 deps = `wgpu ^30.0`, `winit ^0.30.13` (optional), `epaint ^0.37.0` (docs.rs/crate/egui-wgpu/latest; wgpu-30 upgrade PR #8289, github.com/emilk/egui/commits/0.37.0/crates/egui-wgpu); very active: 0.37.0 published 2026-10-15, monthly cadence through 2026 (docs.rs/crate/egui-wgpu/latest version list; github.com/emilk/egui/releases/tag/0.37.0); headless UI testing + video recording via egui_kittest (github.com/emilk/egui/blob/main/CHANGELOG.md) |
| Hand-written immediate mode on the swapchain (epaint-as-library or fully custom) | FALLBACK, only for text-fidelity failure | epaint is designed to be used without egui's widget layer (docs.rs/epaint), but then layout, focus, text editing, scaling, and a11y are all yours to rebuild — the options/controls screens need real widgets (sliders, checkboxes, dropdowns, key-capture) |
| eframe (egui's app framework) | REJECTED as host | Owns window + surface + event loop; ADR-001 requires the port's own winit loop and the U4 swapchain decisions live there (`rust/research/renderer-wgpu.md:269`). Its egui usage remains a valid reference (system-font provider, transparent viewports) |
| floem 0.2 | SET ASIDE (pre-v1) | Latest release still 0.2.0, published 2024-11-14 (crates.io/crates/floem); README: "The project is still maturing. We will make occasional breaking changes and add missing features on our way to v1" (github.com/lapce/floem); maintainer on 0.3/1.0 plans, Apr 2026: "V 1.0.0 is unlikely to happen any time soon. (probably not in the next 2-4 years)" (github.com/lapce/floem/issues/1050); owns its own window/surface — embedding into an existing wgpu swapchain is not a first-class path |
| iced 0.14.0 | SET ASIDE (wrong shape) | Retained Elm architecture; owns window + renderer (iced_winit/iced_wgpu); 0.14.0 published 2025-12-07 with wgpu 27 (#3097) and a **winit fork** ("Updated our winit fork with 0.30.8 fixes", #2737) — version friction against the port's winit 0.30.13 pin (`rust/research/input-motion-clip.md:172`) and wgpu 30; strong features (Animation API #2757, headless testing #2698, e2e #3059, IME #2777) but compositing into someone else's swapchain is not its model (github.com/iced-rs/iced/releases/tag/0.14.0) |
| `makeui` | DOES NOT EXIST (as a Rust crate) | crates.io/GitHub searches for a Rust GUI crate named `makeui` resolve to unrelated products: makeui.app / makeui.xyz are React + Tailwind component libraries; nearest Rust hits are different projects (github.com searches, 2026-12-05) |
| wgpui / oxui (surfaced during research) | NOTED, too young | wgpui: community GPUI fork with a `WgpuSurface` double-buffered compositing texture, 612 downloads, MSRV 1.100 (crates.io/crates/wgpui); oxui: immediate-mode "Dear ImGui in Rust", wgpu ^29 + winit ^0.30.13, MIT, "experimental; APIs may change before 1.0", 143 downloads (crates.io/crates/oxui). Neither has egui's maturity, release cadence, or kittest story |
| softbuffer + custom CPU 2D | REJECTED | CPU software presentation with "no rendering primitives" — full-screen text rasterization at 60 fps plus GPU compositing with the 3D scene is the wrong tool (docs.rs/softbuffer) |
| WebView (Tauri/wry/etc.) | EXCLUDED by ADR-001 | "No WebView, no JS, no V8 at runtime" (`rust/DECISIONS.md:6-19`) |

### 2.2 The six criteria, applied to the recommendation

1. **Transparency over 3D at 60 fps.** egui-wgpu's `Renderer::render(&self, render_pass,
   paint_jobs, screen_descriptor)` executes "onto an existing wgpu renderpass" (lifetime-forgotten,
   resources kept alive internally) — the port renders the 3D scene into the swapchain texture, then
   egui's clipped primitives on top, same encoder, same frame. `Renderer::new` prefers gamma-space
   output formats (Rgba8Unorm/Bgra8Unorm); the port's `B8G8R8A8Unorm` swapchain
   (`rust/research/renderer-wgpu.md:269`) is the same BGRA layout with in-shader sRGB encoding, so
   UI colors must be written pre-encoded (one conversion rule, documented at integration time).
   Issue #3369 confirms this is the sanctioned pattern for "egui on top of your own content" —
   `egui_wgpu::Renderer` deliberately does *not* own the Surface (github.com/emilk/egui/issues/3369).
2. **Custom-widget fidelity.** epaint draws meshes, convex/concave paths, images, and callbacks
   (docs.rs/epaint): skewed life bars = sheared quad meshes; clip-path polygons (clock octagon
   `style.css:218`, cut-in band `:155`, KO brush `:137`) = tessellated convex paths; hanko =
   rotated rounded-rect + image; brush wipe = textured quad sweeping in x. CSS `color-mix` is a
   two-color lerp computed in Rust. Nothing here needs a CSS engine.
3. **Text quality.** See §2.3 — bundled OFL mincho + system-font discovery; epaint rasterizes via
   ab_glyph coverage values (github.com/emilk/egui/pull/1412). Text *shadows* are the one gap
   (§2.3, workaround cited).
4. **Animation control.** Immediate mode = you own the timeline: a tween table ported from the 17
   keyframes + 6 transitions, advanced by the **sim tick** (not wall clock) so record/replay
   screenshots are deterministic. egui's helpers (`Context::request_repaint` — "call this if there
   is need to repaint the UI, i.e. if you are showing an animation", docs.rs/egui/latest/egui/struct.Context.html;
   `Ui::animate_value_with_time` — linear interpolation over a given time,
   docs.rs/egui/latest/egui/struct.Ui.html) exist but the CSS easings
   (`cubic-bezier(.2,1.6,.5,1)` etc.) need a hand-rolled bezier evaluator anyway.
5. **Size/maintenance.** egui 0.37.0 (2026-10-15) follows 0.36.x monthly through 2026
   (docs.rs/crate/egui-wgpu/latest); 0.37.0 highlights include system-glyph rendering via
   `Context::add_glyph_rasterizer` / `Context::add_font_provider`, with native eframe using the new
   `egui_system_font_provider` crate (fontique) (#8512), plus kittest video recording
   (github.com/emilk/egui/blob/main/CHANGELOG.md). epaint's bundled fonts (Ubuntu-Light, Hack,
   egui-icons) sit behind the `default_fonts` feature and are used "first, before falling back to
   any system fonts (if configured)" (docs.rs/epaint/latest/src/epaint/text/font_definitions.rs.html).
6. **ADR-001.** egui/egui-wgpu/epaint are pure Rust, draw textured triangles, and integrate into
   "any existing game engine" — the README's integration contract is exactly input → GUI code →
   output handling → paint the triangle mesh (github.com/emilk/egui). No WebView anywhere.

### 2.3 Text and fonts in Rust (including the licensing trap)

- **The oracle's fonts are proprietary system fonts.** `--brush` = Yu Mincho / Hiragino Mincho ProN /
  MS Mincho (`style.css:3`); `--sans` = Segoe UI / system-ui (`:4`). Yu Mincho and MS Mincho ship
  with Windows; the Microsoft typography license permits creating/displaying/printing content within
  the terms of the product the font shipped with, and **prohibits redistribution** — including
  copying the font file to another machine
  (learn.microsoft.com/typography/font-list/yu-mincho). Hiragino Mincho ProN is Apple-proprietary.
  ⇒ **The Rust app may *use* these fonts at runtime where installed (same as the browser does
  today) but may not bundle them.**
- **Runtime discovery:** egui 0.37 renders "any glyph that is supported on your system, including
  colored emojis and non-Latin scripts" through `Context::add_glyph_rasterizer` /
  `Context::add_font_provider`; native eframe uses `egui_system_font_provider`, which lists system
  fonts with **fontique** (#8512) (github.com/emilk/egui/blob/main/CHANGELOG.md). This is how
  Windows gets Segoe UI/Yu Mincho and macOS gets Hiragino Mincho ProN without bundling.
- **Bundled fallback (the determinism play):** epaint's defaults (Ubuntu-Light under the Ubuntu Font
  Licence 1.0 — ubuntu.com/legal/font-licence; Hack under MIT + Bitstream Vera —
  github.com/source-foundry/Hack; both shipped via `epaint_default_fonts`,
  docs.rs/epaint/latest/src/epaint/text/font_definitions.rs.html) contain **no CJK**. The game's UI
  is littered with kanji (§1.10), so bundle one OFL mincho: **Shippori Mincho, OFL-1.1** —
  "The Kanji are based on the SIL licensed font, Genryu Mincho", © 2021 The Shippori Mincho Project
  Authors (fontsource.org/fonts/shippori-mincho/about; github.com/fontdasu/ShipporiMincho;
  fonts.google.com/specimen/Shippori+Mincho; OFL text: openfontlicense.org). OFL explicitly permits
  bundling/embedding/redistribution with software. Custom-font install path: `FontDefinitions` +
  `FontData::from_static` + family insert (docs.rs/epaint/latest/src/epaint/text/font_definitions.rs.html).
- **Verification step (before the parity gate):** render-test the full kanji/symbol set from §1.10
  in Shippori Mincho and in the system stacks; any gap (e.g. 鍔 U+9354) decides whether a second
  OFL face is needed.
- **The one real gap — text shadows.** epaint has CSS-like shadows for *shapes* (PR #4232 "CSS-like
  shadows with offset, spread, and blur", merged 2024-03-26; PR #4267 `RectShape::blur_width`,
  merged 2024-03-29 — github.com/emilk/egui/pull/4232, /pull/4267; `Shadow` sized to i8/u8 in
  #5568, raw.githubusercontent.com/emilk/egui/main/crates/epaint/CHANGELOG.md) but **no native text
  shadow/stroke**: issue #3075 "add stoke to text" is open (github.com/emilk/egui/issues/3075), the
  tracking issue #56 "Improve text" is open, and PR #2564 "add an optional custom shadow
  implementation setting" is still draft (github.com/emilk/egui/pull/2564). The CSS oracle uses 23
  `text-shadow` declarations (§1.4). Proven workaround: re-stamp the same galley at offsets in the
  shadow color — the `egui_styled` crate's `text_effects.rs` implements exactly this, including
  8-compass outline offsets (docs.rs/egui_styled/latest/src/egui_styled/widgets/text_effects.rs).
  Hard-offset shadows (the majority: `2px 2px 0 #000` etc.) reproduce exactly; blurred glows
  (`0 0 24px`) approximate with multi-stamp or pre-rendered textures — flag for screenshot review
  (open question 3).
- **Escape hatch if egui's text fails parity:** `cosmic-text` (harfrust shaping, fontdb discovery,
  optional swash rasterization; `Shaping::Advanced` required for font fallback and complex scripts —
  docs.rs/cosmic-text) is the upgrade path, but adopting it means replacing epaint's text layer or
  going hand-rolled (§2.1 fallback row). iced uses cosmic-text 0.15 (#3098) — evidence the stack is
  production-grade, not a reason to switch frameworks (github.com/iced-rs/iced/releases/tag/0.14.0).

### 2.4 Compositing UI over the wgpu-rendered 3D scene

The sanctioned single-pass pattern, assembled from primary sources:

- Own the surface (ADR-001 loop): "There is ofc a different kind of usage pattern where an egui
  window is on top of your own content. In that case you'd be in charge of drawing egui …
  `egui_wgpu::Renderer` itself does *not* take care of the `Surface` handling" — Wumpf, maintainer
  (github.com/emilk/egui/issues/3369, 2023-09-21).
- Each frame: `command_encoder` → 3D scene pass into the swapchain texture → build egui
  (`egui::Context::run` + `Renderer::update_buffers`) → `Renderer::render(render_pass,
  paint_jobs, screen_descriptor)` — "Executes the egui renderer onto an existing wgpu renderpass";
  the `'static` render-pass lifetime requires `wgpu::RenderPass::forget_lifetime`, and
  `update_buffers` must have run or `render` panics (docs.rs/egui-wgpu/latest/egui_wgpu/struct.Renderer.html).
- If a 3D element ever needs to interleave *within* the UI (none does today — the UI is always on
  top), `CallbackTrait`'s three stages (prepare / finish_prepare / paint) issue draw commands into
  egui's main render pass; the full pattern is the `custom3d_wgpu` demo: pipeline built once,
  resources stashed in `renderer.callback_resources`, `ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, …))`
  (github.com/emilk/egui/blob/main/crates/egui_demo_app/src/apps/custom3d_wgpu.rs;
  docs.rs/egui-wgpu/latest/egui_wgpu/trait.CallbackTrait.html).
- Repaint cadence: the game redraws every sim tick anyway, so continuous repaint is the natural
  mode — `Context::request_repaint()` per frame is idempotent and documented for animations
  (docs.rs/egui/latest/egui/struct.Context.html); egui's own demo backend states continuous
  repaint "is called RunMode::Continuous mode, and for games and interactive tools that need
  repainting every frame anyway, this should be the default"
  (github.com/emilk/egui/blob/master/crates/egui_demo_app/src/backend_panel.rs).
- Multi-viewport and transparent OS windows are **not** needed (single window, opaque 3D backdrop);
  egui's layering inside one pass (panels → windows → popups, painter's order) covers the
  screen/overlay/toast stack of §1.1.
- Version alignment is the quiet win: egui-wgpu 0.37.0 depends on `wgpu ^30.0` and optionally
  `winit ^0.30.13` (docs.rs/crate/egui-wgpu/latest), matching the U6 winit pin
  (`rust/research/input-motion-clip.md:172`) and forcing one wgpu major for the whole app. U4's
  renderer must target wgpu 30 (or consume egui-wgpu's re-export) — open question 1. The alternative
  stacks each drag a different version: iced 0.14 = wgpu 27 + winit fork (#3097, #2737), floem 0.2 =
  wgpu ^22 (crates.io/crates/floem dependencies).

### 2.5 Menu navigation: consume the U6 action layer, not DOM events

- Define `MenuNav { up, down, left, right, ok, back, start, costume, palette: i8 }` — a direct port
  of `Input.menu()` / `Input.menuFor(p)` (`js/input.js:153-170`), emitted per tick from the U6
  command reader alongside fighter intents.
- Screens own their selection state exactly as today (`st[1]`/`st[2]` cursors, `done` flags,
  palettes, `chosen` costumes — `js/ui.js:69-70`); `MenuNav` edges mutate it; egui renders the
  state. Two simultaneous cursors are two state slots with different highlight colors
  (`style.css:42-44`), not two egui focus contexts.
- Mouse stays on egui's native pointer input (winit events → `RawInput` via egui-winit); gamepad nav
  bypasses egui's keyboard-focus model entirely. The controls overlay's "don't cycle layouts while a
  `<select>` is focused" rule (`js/ui.js:293`) becomes "don't cycle while the egui widget id of the
  open dropdown is active".
- The routing order overlay → pause → match → screen (`js/main.js:102-121`) ports 1:1; the tour's
  synthetic `KeyboardEvent` driver (`js/tour.js`) becomes direct `MenuNav` injection (open question 6).

---

## 3. Recommendation

### 3.1 The stack

**egui 0.37 + egui-wgpu 0.37 + epaint, driven from the port's own winit 0.30.13 / wgpu 30 loop.**
No eframe host. No WebView (ADR-001). Fonts: system discovery (fontique via the 0.37 font-provider
API, #8512) first, bundled Shippori Mincho (OFL-1.1) as the CJK/mincho floor, epaint defaults
(Ubuntu-Light/Hack) as the last fallback. HUD and screens are custom-drawn epaint (meshes, paths,
images) over egui's layout/input machinery only where widgets are genuinely needed (options sliders
and checkboxes, controls dropdowns, move-list scroll area).

### 3.2 How each oracle element maps

| Oracle (CSS/JS) | Rust/egui mapping |
|---|---|
| Skewed life bars (`style.css:110-116,212-213`) | Sheared quad meshes (epaint `Mesh`), gold gradient = per-vertex colors or a 1-px-tall gradient texture |
| `clip-path` polygons (`:137,155,218`) | Convex/concave path tessellation with the same normalized polygon points |
| `color-mix(in srgb, a X%, b)` (`:38,87,145,156`) | `Color32::from_rgb` lerp helper |
| 23 `text-shadow`s | Galley re-stamp at offsets (`egui_styled` `text_effects.rs` pattern); blurred glows = multi-stamp or pre-rendered texture (§2.3) |
| 17 keyframes + 6 transitions | Tween table (name → duration, easing, property tracks) advanced by the **sim tick**; `cubic-bezier` evaluator for the two non-trivial easings; restart = reset `t=0` (replaces the `void offsetWidth` reflow trick) |
| `:has(.pv.live)` panel transparency (`:224-234`) | Plain `live: [bool; 2]` state on the UI → transparent panel fill + skip bust image |
| DOM-rect → NDC showcase targets (`js/ui.js:152-158`, `js/showcase.js:126`) | Layout pass publishes anchor rects (or analytic grid anchors) before the 3D pass (§1.6) |
| `menu()`/`menuFor()` merged nav (`js/input.js:153-170`) | `MenuNav` struct from U6 (§2.5) |
| localStorage `rs_*` keys (§1.8) | ADR-006 JSON under `%LOCALAPPDATA%\Rokugan Showdown`, same seven keys, same semantics |
| Bust/stage images with onerror fallbacks (`js/ui.js:388,402,468`) | Cached texture uploads keyed by (id, mood); fallback = neutral bust, loaded once |

### 3.3 Integration plan (frame loop, input, fonts, animation clock)

1. **Loop:** winit event → U6 action layer → sim tick (fixed step, untouched) → UI state update from
   `MenuNav` + sim state → egui frame (`Context::run`, continuous repaint) → wgpu: 3D scene pass →
   `Renderer::render` (egui) → present. The HUD reads the same `Match` state `hud.update()` reads
   today (`js/game.js:721`); no DOM-diff caching is needed (egui re-tessellates per frame; only
   texture uploads are cached).
2. **Determinism:** all UI animation phases derive from the sim tick counter, never wall clock, so
   record/replay screenshots are reproducible (ADR-002/007); cosmetic `Math.random` sites (§1.10)
   get seeded values.
3. **Fonts:** at startup, build `FontDefinitions`: bundled Shippori Mincho registered for the brush
   family; system provider (fontique) appended for sans; verify the §1.10 glyph set renders (CI
   check via egui_kittest).
4. **QA harness:** egui_kittest headless tests + the 0.37 video-recording feature give the
   per-wave screenshot-comparison tooling ADR-002 asks for, without a browser
   (github.com/emilk/egui/blob/main/CHANGELOG.md).

### 3.4 Why this satisfies the ADRs

- **ADR-001:** pure Rust, own winit loop, own wgpu surface; egui-wgpu is explicitly designed for
  "UI on top of your own content" (github.com/emilk/egui/issues/3369). No WebView, no JS, no V8.
- **ADR-002:** every visual rule in §1 has a cited mapping (§3.2); the four approved-look commits
  (§1.7) are the screenshot oracle; upgrades land only after the parity gate.
- **ADR-005:** egui/egui-wgpu/epaint are cross-platform; font strategy degrades gracefully
  (Windows: Segoe UI/Yu Mincho via discovery; macOS: Hiragino Mincho ProN; Linux: bundled OFL
  Shippori Mincho — the one platform where the look necessarily differs, flagged for review).
- **ADR-009:** the recommendation *is* the upgrade path — true DPI independence (§4), kittest-based
  visual QA, seeded cosmetic RNG, bezier-exact easings — none of which dodge the parity gate.

---

## 4. Deferred upgrades (ADR-009 — after the U7 parity gate, never before)

- **Resolution independence:** the JS game has fluid `vw/vh/min()/max()` sizing (`style.css:35,37,95,203`)
  but no DPI handling beyond the canvas pixel ratio; the port computes the same fluid rules from the
  viewport *and* scales cleanly via egui's `pixels_per_point` (HiDPI upgrade the browser never had).
- **Text-shadow fidelity:** if multi-stamp glows fall short of the CSS oracle, invest in a proper
  shadow pass (or upstream the feature — epaint issue #3075 / draft PR #2564 are the upstream hooks).
- **Motion polish:** interruptible animations, reduced-motion respect (accessibility), spring
  easings — the CSS oracle's `cubic-bezier(.2,1.6,.5,1)` overshoot is the floor, not the ceiling.
- **Accessibility:** egui's AccessKit integration improved through 0.37 (popup/menu/modal trees
  #8581, `accesskit::Role` #8555, accessible-name APIs #8604/#8608/#8612, invisible-widget hiding
  #8621 — github.com/emilk/egui/blob/main/CHANGELOG.md); the JS game has only a handful of
  `aria-label`s (`js/ui.js:84`, `js/anim/motion-browser.js:14`).
- **cosmic-text shaping** (§2.3 escape hatch) if ab_glyph-based rasterization ever misses parity.
- **Texture streaming** for busts/stages at high resolution (the JS game loads full-res PNGs/WebP
  eagerly, `js/ui.js:58,177`).

---

## 5. Open questions

1. **wgpu major alignment.** egui-wgpu 0.37.0 pins `wgpu ^30.0` (docs.rs/crate/egui-wgpu/latest);
   `renderer-wgpu.md` does not yet pin a wgpu version. U4 must target wgpu 30 (or the app consumes
   egui-wgpu's re-export) — coordinate before U4 claims.
2. **Font strategy across platforms.** System-first (parity with the Windows oracle where Segoe UI /
   Yu Mincho exist, but Linux/CI screenshots differ) vs always-bundle OFL (deterministic everywhere,
   but never pixel-identical to the Windows oracle). ADR-002's screenshot comparisons need a ruling:
   compare on Windows (system fonts) and treat Linux as best-effort, or bundle everywhere and accept
   the delta?
3. **Text-shadow fidelity bar.** Hard-offset shadows reproduce exactly via galley re-stamping;
   blurred glows (`0 0 24px rgba(0,0,0,.9)`, `style.css:26`) are approximations. Accept pending
   screenshot review, or pre-gate investment in a blur pass?
4. **`rs_pad_preset` missing from ADR-006.** The key exists in code (`js/input.js:39,82,86`) but
   ADR-006's enumeration (`rust/DECISIONS.md:80-81`) lists six keys without it. Confirm the appdata
   JSON includes all seven.
5. **Cosmetic RNG seeding.** Random arena pick (`js/ui.js:182`), title showcase pair
   (`js/main.js:138`), brush-stroke texture (`js/ui.js:324-332`) use unseeded `Math.random`. Seed
   from the session Rng for reproducible screenshots, or leave unseeded (they are outside the sim)?
   GLOSSARY's "no global `Math.random`" rule is sim-scoped; the UI convention needs a ruling.
6. **Attract tour + motion browser at cutover.** ADR-004's bar is "every shipped feature working …
   attract tour". The tour currently drives the DOM via synthetic `KeyboardEvent`s (`js/tour.js`);
   the Rust tour drives `MenuNav` directly. Is the training-only motion browser
   (`js/anim/motion-browser.js`) also in the cutover bar, or dev-only?
7. **Dead CSS.** Drop `.title-art` (`style.css:30-31`, missing asset, no JS creator) in the port?
8. **Window size.** Keep the JS launcher's 1280×760 / min 800×480 (`desktop/src/main.rs:117-118`)
   for the native app? No user decision recorded; the fluid CSS sizing (§4) makes either safe.
9. **BGRA + in-shader sRGB.** The port's swapchain is `B8G8R8A8Unorm` with in-shader encoding
   (`rust/research/renderer-wgpu.md:269`); egui-wgpu prefers gamma-space formats
   (docs.rs/egui-wgpu/latest/egui_wgpu/struct.Renderer.html). Confirm the UI pass writes
   pre-encoded colors matching the 3D pass (one shared conversion rule), verified by a swatch test
   at integration time.

---

## 6. Sources

### In-repo (measured 2026-12-05, branch `Qwen-4-test`)

- `index.html:8,12-14`; `css/style.css` (261 lines, all citations inline); `js/ui.js` (474 lines,
  all citations inline); `js/input.js:6,15-16,20,28,36-45,67-68,82-86,150-170`; `js/main.js:17,43,52,
  73,102-121,138-155,243-245,280-287,315-328,337-360`; `js/game.js:59-62,76,104,331,434-437,494,503,
  524,528,545,649,652,655,688,715-721`; `js/showcase.js:6,9-14,107,114-132`; `js/train-viz.js:6,17,20`;
  `js/tour.js:11-12`; `js/anim/motion-browser.js:6-16`; `js/settings.js:3-4,12`; `js/audio.js:63,164`;
  `js/arena.js:11-21`; `js/roster.js` (15 fighters, 5 bosses); `desktop/src/main.rs:117-118`;
  `assets/stages/*.webp` (30 files); `assets/busts/natsuko/` (5 moods); `art/` (no `title.png`).
- Commits: `b37131b`, `01f59c8`, `270b923`, `44ac181` (all 2026-12-04, `git show --stat`).
- `rust/DECISIONS.md:6-19` (ADR-001), `:21-35` (ADR-002), `:65-76` (ADR-005), `:78-88` (ADR-006),
  `:114-128` (ADR-009); `rust/MAP.md:43` (U7), `:79` (this topic); `rust/GLOSSARY.md` (naming rules);
  `rust/research/renderer-wgpu.md:13,269`; `rust/research/input-motion-clip.md:172-190`.

### External (primary sources; all retrieved 2026-12-05)

- egui 0.37.0 release (published 2026-10-15T15:49:34Z): https://github.com/emilk/egui/releases/tag/0.37.0
- egui CHANGELOG (0.37.0 highlights: system glyphs via `add_glyph_rasterizer`/`add_font_provider`,
  `egui_system_font_provider` + fontique #8512, kittest video, a11y #8581/#8555/#8604/#8608/#8612/#8621):
  https://github.com/emilk/egui/blob/main/CHANGELOG.md
- egui README (integration contract, "used anywhere you can draw textured triangles"):
  https://github.com/emilk/egui
- egui-wgpu 0.37.0 crate page (deps: wgpu ^30.0, winit ^0.30.13 optional, epaint ^0.37.0; version
  history 2024–2026): https://docs.rs/crate/egui-wgpu/latest
- `egui_wgpu::Renderer::render` ("onto an existing wgpu renderpass"; gamma-space format preference;
  `update_buffers`/panic rule): https://docs.rs/egui-wgpu/latest/egui_wgpu/struct.Renderer.html
- `CallbackTrait` (prepare/finish_prepare/paint stages): https://docs.rs/egui-wgpu/latest/egui_wgpu/trait.CallbackTrait.html
- custom3d_wgpu example (full 3D-inside-egui pattern): https://github.com/emilk/egui/blob/main/crates/egui_demo_app/src/apps/custom3d_wgpu.rs
- egui-wgpu upgraded to wgpu v30 (PR #8289, Jul 2026): https://github.com/emilk/egui/commits/0.37.0/crates/egui-wgpu
- Issue #3369 (maintainer: egui on top of your own content; Renderer does not own the Surface):
  https://github.com/emilk/egui/issues/3369
- `Context::request_repaint` (animation repaint semantics): https://docs.rs/egui/latest/egui/struct.Context.html
- `Ui::animate_value_with_time`: https://docs.rs/egui/latest/egui/struct.Ui.html
- RunMode::Continuous "default … for games" (demo backend): https://github.com/emilk/egui/blob/master/crates/egui_demo_app/src/backend_panel.rs
- epaint `FontDefinitions` source (default_fonts feature; builtin names; system-font fallback note):
  https://docs.rs/epaint/latest/src/epaint/text/font_definitions.rs.html
- epaint (standalone 2D shapes/text → triangles): https://docs.rs/epaint/latest/epaint/
- epaint CHANGELOG (Shadow i8/u8 #5568, text-sharpness work): https://raw.githubusercontent.com/emilk/egui/main/crates/epaint/CHANGELOG.md
- Text shadow gap: issue #3075 (open), tracking issue #56, draft PR #2564:
  https://github.com/emilk/egui/issues/3075 · https://github.com/emilk/egui/issues/56 · https://github.com/emilk/egui/pull/2564
- Shape shadows (merged): PR #4232 (CSS-like offset/spread/blur), PR #4267 (`RectShape::blur_width`):
  https://github.com/emilk/egui/pull/4232 · https://github.com/emilk/egui/pull/4267
- Text-shadow workaround (galley re-stamp at offsets): https://docs.rs/egui_styled/latest/src/egui_styled/widgets/text_effects.rs
- ab_glyph coverage interpretation in egui text: https://github.com/emilk/egui/pull/1412
- Ubuntu Font Licence 1.0: https://ubuntu.com/legal/font-licence · Hack license: https://github.com/source-foundry/Hack
- floem README (maturing/pre-v1 warning; wgpu via vger/vello, tiny-skia fallback): https://github.com/lapce/floem
- floem issue #1050 "Plans for floem 0.3?" (maintainer: 1.0 "probably not in the next 2-4 years", Apr 2026):
  https://github.com/lapce/floem/issues/1050
- floem crate page (0.2.0 latest, 2024-11-14; wgpu ^22): https://crates.io/crates/floem
- iced 0.14.0 release (2025-12-07; Animation #2757, headless #2698, e2e #3059, IME #2777, wgpu 27
  #3097, cosmic-text 0.15 #3098, winit fork #2737, Rust 2024 #2809):
  https://github.com/iced-rs/iced/releases/tag/0.14.0
- `makeui` non-existence evidence: https://makeui.app · https://makeui.xyz (React component libraries,
  not Rust); crates.io/GitHub searches 2026-12-05 returned only unrelated Rust projects
- wgpui (GPUI fork, WgpuSurface compositing, 612 downloads): https://crates.io/crates/wgpui
- oxui (immediate mode, wgpu ^29 + winit ^0.30.13, experimental): https://crates.io/crates/oxui
- softbuffer (CPU presentation, no rendering primitives): https://docs.rs/softbuffer
- cosmic-text (harfrust/fontdb/swash; Basic vs Advanced shaping): https://docs.rs/cosmic-text
- winit 0.30.13 (port pin, per input-motion-clip.md): https://crates.io/crates/winit
- Yu Mincho license (no redistribution): https://learn.microsoft.com/typography/font-list/yu-mincho
- Shippori Mincho OFL-1.1 (kanji based on SIL-licensed Genryu Mincho):
  https://fontsource.org/fonts/shippori-mincho/about · https://github.com/fontdasu/ShipporiMincho ·
  https://fonts.google.com/specimen/Shippori+Mincho · OFL text: https://openfontlicense.org/
