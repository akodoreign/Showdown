# Sealed Tomb — historical insert

[Play the silent cut](lore_sealed_tomb.mp4) · [Source / decoded review board](review.jpg) · [All 97 decoded frames](all-frames.jpg) · [Per-frame measurements](frames.csv) · [Source hashes and media receipt](receipt.json)

**Edit point:** the Kaiu seal Iuchiban after his first defeat; cut back to the speaker. This is the optional history insert in `rust/docs/story-mode/00-overview.md:87–89` and `03-lore-reference.md:22–25`, not the boss-stage reveal or Mitsue’s mirror hall. `../REVIEW.md`, `../README.md` and `../../locations/CANON-AUDIT.md` distinguish those uses.

The background is the original `art/backdrops/tomb_of_iuchiban_333.png`, not the installed stage, flattened start card, or rejected video. Two separately sampled Traveler Crab portraits frame the closed door; they are anonymous historical stand-ins. Their grade is constant and the Hida portrait is mirrored. The artwork stays rigid: the camera advances, the near figures grow faster and pass the lens, and only the existing jade floor reflection below the step fades. The seal itself, the white band across the floor and the red lanterns retain the painted lighting. The enlarged busts are deliberately cropped at the top and outside of frame. No body extension, invented architecture or actor animation.

## What was checked

- The H.264 MP4 contains 97 decoded 1280×704 frames at exactly 24 fps, no audio. Every presentation timestamp and sample duration was checked; the last frame starts at 4.000 s and the clip ends at 4.041667 s. This is a one-shot, not a loop.
- All three originals match the SHA-256 pins from the flashback provenance record. For every frame, the decoded pixels were compared with both the fresh composite and the camera-matched clean painting. Outside the foreground alpha and threshold region, the **unencoded** composite differs from the painting by exactly zero. Worst frame mean absolute RGB error after compression: 2.62/255 vs composite, 2.93/255 vs unobstructed painting.
- The gap between the two tracked door jambs widens from 154 to 204 decoded pixels with no reversal. Foreground face landmark separation grows from 114 to 129 px on the left and 126 to 137 px on the right while both landmarks remain observable. Blank CSV entries mean the probe has exited, not that it stopped growing.
- Strong silhouette boundaries on the decoded sides move monotonically outward. The comparison uses 4×4 area-averaged pixels and erosion; it agrees with the identically measured reference within 4 output pixels. This is not a hairline detector: strong contours are gone by frame 59; the exact composited alpha leaves on frame 54 (left) and 65 (right). Both remain gone. The camera settles at frame 88; frames 88–96 hold the final composition.
- The portraits’ inward hard-cut shoulder pixels (source alpha >16) never rise above output y=750.42 left / 735.92 right; the bottom boundary is y=704. The left lower silhouette and the right flat portrait bottom remain below y=945 and y=1294 respectively. Outer cut edges remain beyond the sides; all background crops lie inside the original painting.
- The green-minus-red reading at the same painted floor landmark changes from +99.31 to −41.40; the unaltered art at the final crop still measures +94.63. The change is localized to the reflection, not a fade of the room. The source and decoded boards were visually inspected; technical QA is not human edit approval, in-game playback, or dialogue timing verification.

## Reproduce

From the Showdown root, with Python, Pillow, `ffmpeg` (libx264) and `ffprobe` available:

```powershell
python -B art/wan/flashbacks/tomb_rework/build.py --traveler 'C:/Users/akodo/.copilot/repos/copilot-worktrees/Traveler/akodoreign-laughing-chainsaw'
# Re-run all decoded checks and regenerate QA without re-encoding the movie:
python -B art/wan/flashbacks/tomb_rework/build.py --verify-only
```

If the Traveler originals live elsewhere, pass `--traveler` to both commands. Versions and the resulting clip digest are in `receipt.json`. A second full render reproduced the same MP4 bytes on this host. The script only writes this directory. CPU-only, one time sample at a time, with single-threaded codec, no lookahead or B-frames, no generated frame directory. During the final encode + audit run the combined Python/child working set peaked at **142.3 MiB sampled** (200 ms interval, not a hard bound). No GPU, Cargo, model changes, game installation or commits.
