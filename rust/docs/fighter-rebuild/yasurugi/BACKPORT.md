# Back-port draft: Kakita Yasurugi

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/00-overview.md`. Traveler actor: `side_yasurugi`; game row `E313`; appearance `EP126`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/npc_kakita_yasurugi/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: no confirmed player starter route. Traveler fitted mesh: `A124_sono_kagemaro`; battle fit: `A124`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Preserve the older Crane duelist silhouette and one ponytail; keep katana and sheath distinct. A117 is steal loot, not proof of dynamic equipment. Keep EP126 battlefield costume distinct from field fit A124_sono_kagemaro.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
