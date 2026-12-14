# Back-port draft: Ide Tamotsu

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/tamotsu.md`. Traveler actor: `trav_tamotsu`; game row `P106`; appearance `EP206`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/tamotsu/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W104` Bamboo Yumi, `A155` Unicorn Riding Armour. Traveler fitted mesh: `trav_tamotsu_signature`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Use the mature bearded, broad face and fur-trimmed Unicorn riding silhouette. Preserve each applicable wearer fit; HANDOFF records six length-corrected yumi. Validate bow-hand and draw-hand anchors separately; Persimmon is a separate story asset.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
