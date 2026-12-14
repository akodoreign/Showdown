# Back-port draft: Hiruma Natsuko

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/natsuko.md`. Traveler actor: `trav_natsuko`; game row `P100`; appearance `EP200`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/natsuko/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W101` Ashigaru Yari, `A110` Kabuto, `A173` Crab Scout Light Armor. Traveler fitted mesh: `trav_natsuko_A173_hd`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Keep the red headband and scout silhouette. A173 and Kabuto are the starter routes; Slot 03 replaces Breakwater Watch with Hiruma’s Miko Attire (A209), restoring the white wrap top, flowing sleeves and red lower robe from `cf9b57a:art/True3d/natsuko/special-outfits/miko/outfit-reference.png`. For this outfit only, show a naginata instead of the standard spear or ceremonial staff. The decorative tassels hang from the blade–pole junction, distinct from the obi ties. Animate their free ends with trailing motion and a natural settle; check both facings and outfit swaps. Other outfits retain their usual equipment. This is the rebuild target, not an installed fit. A141 is the documented antique armor route. Keep hat, band and shoulder guard modular; compare yari grip and armor edge clearance.

**Traveler callback (A209):** Natsuko is forced to dance during Winter Court. Her Miko outfit recalls that moment. Preserve the recognizable costume and let the sleeves and hem carry the movement of a turn; the dance was not voluntary.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
