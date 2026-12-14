# Back-port draft: Katsuo the White Brother

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/00-overview.md`. Traveler actor: `side_katsuo`; game row `E330`; appearance `EP130`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/npc_katsuo_the_white_brother/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: no confirmed player starter route. Traveler fitted mesh: `A153`; battle fit: `A124`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Retain the white-robe visual motif and long straight hair. Traveler encounter text calls him albino while the bust is shaded; do not guess a presentation change without approval. A122/A123 are encounter item routes, not confirmed worn gear.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
