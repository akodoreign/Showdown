# Showdown asset workflow

For every fighter or item rebake, discard the previous working meshes for that asset and verify the cleanup before generation. Build fresh geometry from approved artwork and bake the complete asset onto its own UVs. Retain approved looks as image references. Apply this rule across sessions and to delegated work.

For the remaining bald base fighters, use the Codex authoring `outputs/Bald base fighters/Batch 1`, `Batch 2`, and `Batch 3` `reference-sheet.png` strips. Each batch also contains five named `<id>-reference.png` originals. Use the sheet for roster/style context and the named full-resolution figure plus neutral bust for actual conditioning. Do not condition on the legacy `roster-*.png` screenshots or use an adjacent GLB as source geometry.

The approved Anime Head Modeling source can be used as a base for Shizue and the other female fighters, with fighter-specific facial proportions and eye color. Preserve the supplied head and separate eyes when fitting Shizue; no independent depth adjustment was requested once the source preview was approved. Do not use the female eye geometry/proportions for male fighters. **Direct reference build:** use the supplied Blender head itself, preserve the original chin and eyes, and draw the body directly from its neck topology to match the fighter's actual full-body reference. Do not substitute a generated head or body, or graft separately generated parts. Generic body sheets are secondary guides for the views absent from the fighter art. See `art/True3d/shizue/REBAKE.md` for the verified source and reference sheets.

Work on one fighter at a time and keep at least 8 GiB of system RAM available. Show the actual textured result from the front, three-quarter, profile, and rear, including failed bakes. Check the replacement in game before moving on.

Include the user's negative prompt word `shortcut` wherever a generator accepts negative text conditioning.

Start reference discovery in the repo for every fighter: `art/True3d/<id>/reference-front.png` is the full-body front art, `reference-queue-square.png` is the prepared companion image where present, and `assets/busts/<id>/neutral.png` is the neutral likeness reference. Inspect them before generating replacement art or asking for another reference. A newer user-supplied reference takes precedence where it differs.

## Failed meshes

If a fighter or item mesh fails review or the user rejects it, discard its working meshes before the next attempt. Never reuse any failed version, copy, backup, cached geometry, or saved generation state as a base, sculpt, projection target, texture donor, rigging donor, or geometry guide. Renaming, remeshing, retexturing, or re-exporting it still counts as reuse.

Start the replacement from approved 2D references. Before queuing generation, inspect the actual graph and trace its asset inputs to the approved artwork. Stop submission if a failed mesh or its derived state appears in that chain.
