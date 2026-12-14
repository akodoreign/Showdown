# Back-port draft: Hida Sachiko

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/sachiko.md`. Traveler actor: `side_sachiko`; game row `P120`; appearance `EP303`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/sachiko/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W103` Oak Tetsubo, `A108` Crab Plate. Traveler fitted mesh: `A112`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Distinguish P120 A108 Crab Plate, side actor A112 heavy plate, and Showdown removable armor. Keep her red band and wearer's hachimaki separate; verify tetsubo power and support hand with plates installed.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
