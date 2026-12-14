# Back-port draft: Chihaya the Quick

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/00-overview.md`. Traveler actor: `side_chihaya`; game row `E327`; appearance `EP128`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/npc_chihaya_the_quick/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: no confirmed player starter route. Traveler fitted mesh: `A101`; battle fit: `A101`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Paired field and EP128 identity. Retain her lightweight barefoot Ronin silhouette and high tie. A121 is enemy loot/steal evidence, not automatic costume equipment.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
