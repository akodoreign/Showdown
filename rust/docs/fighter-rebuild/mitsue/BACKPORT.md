# Back-port draft: Shosuro Mitsue

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/mitsue.md`. Traveler actor: `trav_mitsue`; game row `P105`; appearance `EP205`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/mitsue/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W102` Kozuka, `A188` Shinobi Mask, `A180` Shosuro Shinobi Costume. Traveler fitted mesh: `mitsue_shinobi`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Six core disguise cuts plus six reinforced bodies are Mitsue-only; A188 is a separate mask. Keep Fox tail, hats and head/face covers independent; preserve the true-ending base identity. W145 is Norie's gift, not the starter W102.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
