# Back-port draft: Togashi Yosai

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/yosai.md`. Traveler actor: `side_yosai`; game row `P132`; appearance `EP309`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/yosai/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W106` Bare Hands, `A111` Shugenja's Haori. Traveler fitted mesh: `side_yosai_A111_4k`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Preserve bald silhouette, open robe, boots and blue tattoo identity; bad-ending Blood Script is a story effect, not his standard skin. W106 is bare hands. Traveler boot and neckline repairs and separate tattoo dragon are fit evidence, not Showdown topology.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
