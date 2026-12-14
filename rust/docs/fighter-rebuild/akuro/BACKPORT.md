# Back-port draft: Togashi Akuro

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/00-overview.md`. Traveler actor: `side_akuro`; game row `E441`; appearance `EP144`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/npc_togashi_akuro/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: no confirmed player starter route. Traveler fitted mesh: `A153`; battle fit: `A111`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Traveler EP144 carries outfit/hat/mask routes and A111 battle default; field A153 differs. Separate face coverings and tattoo cues; do not infer palette from generic role tags alone.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
