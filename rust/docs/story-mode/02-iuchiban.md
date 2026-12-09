# Iuchiban the Heartless (final boss, non-playable)

**(user)**: non-playable; morphs into the other fighters; the Shosuro have a direct tie to him; only Togashi Yosai and
Shosuro Mitsue are worthy of his body-jump; defeating him as Yosai gives the bad ending; Mitsue captures him in the Box.

## Who he is (story bible)

- Canon summary and our deliberate changes: `03-lore-reference.md`. Read it first.
- Born Hantei Jama, the Emperor's overlooked younger son; became the Bloodspeaker. Through the khadi ritual his heart
  lives in an **iron box**, far from him: that keeps him immortal, but **whoever holds the heart can command him**.
  (Traveler: the Box is carried by Shosuro Mitsue under Shosuro Norie, who orders it destroyed in Tamori's Furnace.)
  He wants it back to hide it again.
- His spirit survives by **taking bodies from unwilling hosts**, and stolen bodies decay. The body he wears as "Lord
  Kamen" is failing: cracked lacquer skin under the mask, red mist at the seams.
- His masked attendant is **Jama Suru**, his servant reborn in body after body.
- The tournament feeds him: the masks imitate the canonical Four Masks of Iuchiban, and the **Ruby of Iuchiban** in
  the brow of his own mask stores each loser's face and technique. He can wear any of them for a moment.
  More masks than losers means earlier tournaments and earlier victims.
- **Why the Shosuro:** the Scorpion erased him from history, a Scorpion was his first stolen body, and the Shosuro now
  hold his heart. A family of masks is the hardest for a body-thief to read. He hates and covets them for it.
- **Who is worthy:** he wants a body that will not burn out. Only two at this tournament qualify: Togashi Yosai,
  secretly the Kami Togashi in a monk's skin (a god's body, and revenge for the Ise Zumi Togashi Yamatsu,
  whose tattoos defeated him in canon), and Shosuro Mitsue (he mistakes her thousand faces for
  an empty vessel). Everyone else he only fights and flees.

Voice: courteous, old, amused, never shouts. Calls everyone by their clan before their name ("Crab Natsuko").
Sample lines: "Every mask in this box was a guest. You will be a resident." · "I have no heart. It makes the work
light." · "Show me your face. No, your real one."

## Reveal scene (after the Final, ~30 s, in-engine)

1. Empty arena at dusk, the patron's box on a stand, overfull with masks.
2. Lord Kamen steps down, applauding slowly: "A fine tournament. Every one of them fought for a boon. You won it."
3. Winner: their own reveal line (in each fighter file).
4. He lifts his mask. Underneath, his face is a slideshow of the faces of everyone eliminated this run: 1 frame each,
   accelerating, then nothing, a blank lacquer face with a red crack.
5. "My boon is you."
6. Masks pour out of the box and circle him like birds. The arena's walls peel away like old lacquer and the fight
   moves into the **Tomb of Iuchiban** stage (`docs/stages/tomb_of_iuchiban.md`). `[WAN]` optional: a 5 s clip of the masks
   swirling, rendered from a still of the box.

## Fight design

One shared health bar (about 1.6× a normal fighter's) across all forms. Three phases.

**Phase 1, the masks (100% → 60%).** He fights as the **three opponents the player beat**, in reverse order (Final
opponent first, Quarterfinal opponent last), switching every ~12 s or after each knockdown. In each form he uses that
fighter's full moveset with red-tinted model and a cracked tournament mask on the face.

**Phase 2, the mirror (60% → 30%).** He becomes **the player's own fighter**: mirror match, player's palette inverted,
mask cracked. Taunt on entering: "Let us see who wears you better." (Mitsue variant in her file.)

**Phase 3, the true form (30% → 0).** A tall shape in the patron's robes, blank lacquer face, red mist. Moveset:
mixes signature specials stolen from the **whole run's eliminated fighters** (one special each, rotating), plus:
- **Heartless Grasp** (command grab): steals the player's super meter.
- **Blood Script** (projectile): a line of red kanji that travels along the floor.
- **Box of Faces** (super): masks orbit and strike in sequence; each mask hit uses a different fighter's hit sound.

**Morph telegraph (fairness rule):** every form change has a 30-frame tell: the mask cracks, a red flash, and a hard
camera nudge. He is invulnerable during it and cannot attack for 10 frames after. Morphs never happen mid-combo
against him (he waits for the combo to end).

**Determinism:** form order and morph timing are driven from sim state (timer, health, knockdown count), not from
outside randomness.

**Implementation note:** a morph swaps the active fighter definition (moveset, hitboxes, hurtboxes, model, palette)
while keeping the shared health, position and meter. The fighter state machine has to accept a definition swap in
neutral; it is worth building this as a general mechanism and testing it against every fighter.

## After the fight (what happens depends on who won)

- **8 fighters (personal endings):** he falls to one knee; the mask breaks; red mist leaves the body, which slumps,
  a hollow puppet of lacquer and cloth. The mist laughs: "Bodies are cheap." and is gone through a crack in the
  floor. Each fighter file continues from there with its own ending, which closes on a hint that only the Box can
  hold him.
- **Togashi Yosai (bad ending):** the mist does not flee. It stops, turns, and pours into Yosai. See `fighters/yosai.md`.
- **Shosuro Mitsue (true ending):** the mist pours into Mitsue, and she was waiting for it. See `fighters/mitsue.md`.
