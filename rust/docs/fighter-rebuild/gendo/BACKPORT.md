# Back-port draft: Kitsuki Gendo

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/gendo.md`. Traveler actor: `trav_gendo`; game row `P102`; appearance `EP202`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/gendo/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W105` Oak Bo, `A100` Travelling Clothes. Traveler fitted mesh: `trav_gendo_A100_4k`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Keep a straight neutral head; thinking tilt is animated. Separate the blackened bronze round frames and protect them in hat routes. Traveler W105 is the bo; Showdown's offhand jitte needs a separate handle/socket pass, not an assumed Traveler starter slot.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
