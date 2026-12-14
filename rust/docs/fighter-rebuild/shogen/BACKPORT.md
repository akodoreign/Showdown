# Back-port draft: Akodo Shogen

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/00-overview.md`. Traveler actor: `side_shogen`; game row `E374`; appearance `EP859`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/npc_akodo_shogen/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: no confirmed player starter route. Traveler fitted mesh: `A140`; battle fit: `A135`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Preserve the large older Lion silhouette, swept grey hair and beard. EP859 A135 battle default differs from side actor A140; keep clan context without treating a shared garment name as personal canon.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
