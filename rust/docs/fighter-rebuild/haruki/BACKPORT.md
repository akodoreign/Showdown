# Back-port draft: Isawa Haruki

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/haruki.md`. Traveler actor: `trav_haruki`; game row `P104`; appearance `EP204`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/haruki/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W105` Oak Bo, `A111` Shugenja's Haori. Traveler fitted mesh: `trav_haruki_signature`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Preserve youthful facial structure and uneven brown fringe without baking a tilt; HANDOFF calls out a deliberate iris/pupil placement and corrected bright cheek patch. Keep A111 signature haori and independently fit the two-handed bo.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
