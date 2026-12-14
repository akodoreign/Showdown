# Back-port draft: Kakita Rensei

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/rensei.md`. Traveler actor: `trav_rensei`; game row `P101`; appearance `EP201`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/rensei/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W100` Ronin's Katana, `A100` Travelling Clothes. Traveler fitted mesh: `trav_rensei_A100_4k`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Keep the pale hair and intended small facial mark; fit the topknot and full uncovered hair separately from A170. A210 is a distinct exclusive Kabuki costume, not a substitute for the fitted starter robe. Confirm dojo hat/feather against Showdown story.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
