# Fighter Identities — retained roster record (P4)

Date: 2026-12-15 · Status: **authoritative identity record for the remake** · Sources: `js/roster.js` (frozen v0.91.2) + `js/body-scale.js` (standing heights)

> **Retention policy (user decision, 2026-12-15):** name, sex, role/title, class (weapon), height, clan and build are retained information for every fighter — these carry over to the remake as data. The no-copy ground rule applies to **assets only** (code, meshes, animations, textures, frame data): everything visual/mechanical is rebuilt from scratch in UE5. Working identities from `fighter-design-briefs.md` §1 ("The Sentinel", "The Heir", "The Inksworn"…) are superseded by the original names below.
>
> **Sex column is inferred, not sourced** — the old game recorded no sex field (it lived in dialogue bust art). Values marked ⚠ need user confirmation; everything else is verbatim from source files.

| # | id | Name | Role/Title | Clan | Weapon | Height (m) | Scale | Build | Sex⚠ | Old stats (hp/walk/pow/def) |
|---|----|------|-----------|------|--------|-----------|-------|-------|-----|--------------------------|
| 1 | `natsuko` | **Hiruma Natsuko** | Scout of the Kaiu Wall | Crab 蟹 | yari | 1.9050 | 0.95 | 0.95 | F | 1000 / 2.6 / 1.0 / 1.0 |
| 2 | `rensei` | **Kakita Rensei** | Duelist of the Kakita Academy | Crane 鶴 | katana | 1.7272 | 0.97 | 0.88 | M | 950 / 2.7 / 1.05 / 0.95 |
| 3 | `gendo` | **Kitsuki Gendo** | Magistrate of the Dragon | Dragon 龍 | bo+jitte | 1.8034 | 1.0 | 0.95 | M | 1000 / 2.4 / 1.0 / 1.0 |
| 4 | `shizue` | **Akodo Shizue** | Tactician of the Lion | Lion 獅 | katana | 1.6510 | 1.02 | 1.0 | F | 1050 / 2.5 / 1.05 / 1.0 |
| 5 | `haruki` | **Isawa Haruki** | Shugenja of the Phoenix | Phoenix 鳳 | bo | 1.6764 | 0.98 | 0.9 | ? | 920 / 2.4 / 0.95 / 0.95 |
| 6 | `mitsue` | **Shosuro Mitsue** | Shinobi of Many Faces | Scorpion 蠍 | tanto | 1.6510 | 0.96 | 0.86 | F | 900 / 2.9 / 0.95 / 0.92 |
| 7 | `tamotsu` | **Ide Tamotsu** | Emissary of the Unicorn | Unicorn 麒 | yumi | 1.8288 | 1.0 | 1.18 | M | 1080 / 2.2 / 0.95 / 1.05 |
| 8 | `sayo` | **Sayo** | Wave-Woman Herbalist | Ronin 浪 | katana | 1.6256 | 0.9 | 0.85 | F | 930 / 2.85 / 0.98 / 0.95 |
| 9 | `yosai` | **Togashi Yosai** | Tattooed Monk of the Dragon | Dragon 刺 | fists | 1.9558 | 1.04 | 1.05 | M | 1020 / 2.6 / 1.05 / 1.0 |
| 10 | `sachiko` | **Hida Sachiko** | Veteran of the Wall | Crab 蟹 | tetsubo | 1.8542 | 1.0 | 1.22 | F | 1150 / 2.1 / 1.12 / 1.08 |
| 11 | `yasurugi` | **Kakita Yasurugi** | The Silent Blade | Crane 鶴 | katana | 1.8034 | 1.0 | 0.92 | M | 1000 / 2.6 / 1.08 / 0.98 |
| 12 | `shogen` | **Akodo Shogen** | Old Lion of Kaze-no-Tani | Lion 獅 | katana | 1.8034 | 1.0 | 1.05 | M | 1080 / 2.3 / 1.12 / 1.02 |
| 13 | `akuro` | **Togashi Akuro** | The Tattooed Traitor | Dragon 刺 | fists | 1.8034 | 1.05 | 1.05 | M | 1120 / 2.7 / 1.12 / 1.05 |
| 14 | `chihaya` | **Chihaya the Quick** | Pirate of the White Squid | Pirate 速 | kodachi | 1.7018 | 0.92 | 0.84 | ? | 900 / 3.1 / 0.95 / 0.92 |
| 15 | `katsuo` | **Katsuo the White Brother** | Maho-tsukai of the Squid Shrine | Pirate 血 | nodachi | 1.8034 | 1.06 | 0.98 | M | 1060 / 2.3 / 1.1 / 1.0 |

## Move lists (names + types retained; frame data NOT carried over)

- **Hiruma Natsuko**: Hiruma Spear Throw *[projectile]*, Razor's Edge *[counter]*, Striking as Wind (Yari Leap) *[rising]*, Troll-Breaker *[grab]*, Veil of Spirits — Twin Whirl *[rush]* — Super: **Veil of Spirits — Twin Whirl**
- **Kakita Rensei**: Iaijutsu: Focus *[buff]*, Iaijutsu: Strike *[rush]*, Thrown Tanto *[projectile]*, Watchful Falcon *[rising]*, Strike with No Thought *[rush]* — Super: **Strike with No Thought**
- **Kitsuki Gendo**: Deduce *[buff]*, Niten Flurry *[rush]*, Interrogate *[shout]*, Thunder and Steel *[rising]*, Victory of the River *[rush]* — Super: **Victory of the River**
- **Akodo Shizue**: Command *[buff]*, Lion's Charge *[rush]*, The Soul's Roar *[shout]*, Striking as Fire *[rising]*, Akodo's Final Lesson *[rush]* — Super: **Akodo's Final Lesson**
- **Isawa Haruki**: The Fury of Osano-wo *[projectile]*, Bo of Water *[projectile]*, Tempest of Air *[rising]*, Path to Inner Peace *[heal]*, Void Bolt *[projectile]* — Super: **Void Bolt**
- **Shosuro Mitsue**: Shuriken Fan *[projectile]*, Metsubishi *[projectile]*, Poisoned Edge *[rush]*, Vanish *[teleport]*, The Shadow Has No Soul *[rush]* — Super: **The Shadow Has No Soul**
- **Ide Tamotsu**: Horse-Archer's Shot *[projectile]*, Barter Coin *[projectile]*, Words of Peace *[shout]*, When the Veil Moves *[counter]*, Song of the Ki-Rin *[song]* — Super: **Song of the Ki-Rin**
- **Sayo**: The Wind Technique *[rush]*, Bitter Root *[projectile]*, Field Dressing *[heal]*, Wolf's Bite *[counter]*, Dashed upon the Stones *[rush]* — Super: **Dashed upon the Stones**
- **Togashi Yosai**: Dragon's Breath *[breath]*, Arrowroot *[heal]*, Fire Fist *[rising]*, Raven Tattoo *[projectile]*, Breath of the Fire Dragon *[breath]* — Super: **Breath of the Fire Dragon**
- **Hida Sachiko**: The Mountain Does Not Move *[buff]*, Shards of Earth *[projectile]*, Two Pincers, One Mind *[rush]*, Tetsubo Crush *[rising]*, The Mountain Does Not Fall *[leap]* — Super: **The Mountain Does Not Fall**
- **Kakita Yasurugi**: Way of the Crane *[rush]*, Kakita's First Stance *[counter]*, Victory of the Wind *[rising]*, Standing on the Heavens *[projectile]*, One Strike Blade *[rush]* — Super: **One Strike Blade**
- **Akodo Shogen**: Fury Without End *[rush]*, The Soul's Roar *[shout]*, Matsu's Vengeance *[rush]*, Striking as Fire *[rising]*, Read the Field *[rush]* — Super: **Read the Field**
- **Togashi Akuro**: Crab Tattoo *[buff]*, Wasp Tattoo *[buff]*, Tiger Tattoo *[leap]*, Void Fist *[rising]*, Kharmic Strike *[rush]* — Super: **Kharmic Strike**
- **Chihaya the Quick**: Gale Rush *[rush]*, Pirate Charm *[buff]*, Throw Net *[projectile]*, Spray Flip *[rising]*, Quicker than Rumor *[rush]* — Super: **Quicker than Rumor**
- **Katsuo the White Brother**: Blood-ink Brush *[projectile]*, Drain Blood *[grab]*, Fake Charm *[buff]*, Command the Taint *[pillar]*, Tide of the White Squid *[projectile]* — Super: **Tide of the White Squid**

## Remake build status

- `Manny` / `Quinn` — **scaffold placeholders only** (P2/P3): not roster characters; UE mannequin test fighters. Their engine identities are marked placeholder in C++.
- **Togashi Yosai** (`yosai`) — FIRST roster build. v1 placeholder landed under the working name "Inksworn" (class + `/Game/DataMoves` asset keys still carry that internal name; player-facing identity surfaces use Togashi Yosai). Kit mapping verified against his record: Dragon's Breath = breath w/ selfDmg → `ApplyMoveCost` path ✓, Fire Fist = rising ✓, Raven Tattoo = projectile ✓, Arrowroot = heal (open).
- **Hiruma Natsuko** (`natsuko`) — SECOND. Signature Hiruma Spear Throw needs the returning-projectile framework (`bRecalls`, landed 2026-12-15) ✓; counter/rising/grab/super rush still open.
- **Kakita Rensei** (`rensei`) — THIRD. Focus-stack iai loop; needs buff/stack framework (open).
- Remaining 12: story/boss cast order per brief §1 notes; identities retained here regardless of build order.
