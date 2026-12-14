# Back-port draft: Akodo Shizue

**Evidence and fit plan only. No replacement assets, rigs, retargets or installation approved.**

- Story: `S:rust/docs/story-mode/fighters/shizue.md`. Traveler actor: `trav_shizue`; game row `P103`; appearance `EP203`.
- Likeness: `T:_tools/rpgcobo-tool/project/resource/bust/shizue/neutral.png` (exact identity); distinction from Showdown and role references is preserved in the [manifest](../sources/source-manifest.json).
- Starter equipment: `W100` Ronin's Katana, `A101` Ashigaru Lamellar. Traveler fitted mesh: `trav_shizue_signature_hd`; battle fit: `unconfirmed/not applicable`.
- Showdown current GLB skin joint count(s): 65. Traveler's guide has 50; do not copy vertex weights or bind transforms by matching numeric index.

Preserve the short bob and red band, with optional covers rather than permanent fringe deletion. A101 signature Lion lamellar, not generic A101 texture alone. Traveler reports a 2K face in the earlier install: do not treat it as satisfying the 4K deliverable. See AGENTS.md for the user-supplied head and eye requirements.

Fit the fresh head in neutral against the target neck socket using two measured rings and the forward axis. Match hand/neck skin color from the finished face. Keep body, head, hair, each outfit and any prop separate. Map source-to-target hierarchy and rest transforms by name; require explicit coverage for absent bones and unchanged target attachments. Validate clothed rest, walk, guard, head turn and relevant limb/prop poses before accepting any back-port. Keep the original outfit, portrait and gameplay IDs until the fitted replacement is reviewed.
