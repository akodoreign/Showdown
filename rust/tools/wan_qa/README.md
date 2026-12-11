# Wan plate QA

Run from the Showdown repository root. Requires Python 3.11 with `opencv-python`, `numpy`, and `Pillow`, plus `ffmpeg` and `ffprobe` on `PATH` (`libx264` for previews). No GPU or Cargo. FFmpeg and OpenCV use one worker thread each. Full-size frames stream through bounded buffers; only the overlap head is spooled to disk. Output directories must be new; use scratch, not `art/`.

```bash
SCRATCH='C:/Users/akodo/AppData/Local/hermes/cache/scratch'
TOOL=rust/tools/wan_qa/wan_qa.py
PLATE=art/wan/menu/menu_thunder_veil.mp4

# Source-only evidence for an ambient loop (default kind is oneshot).
py -3.11 -B "$TOOL" audit "$PLATE" --kind loop --out-dir "$SCRATCH/wan-menu-source"

# Produce and audit a candidate, never overwrite the plate.
py -3.11 -B "$TOOL" loop "$PLATE" --kind loop --start 0 --end 120 --overlap 8 --out-dir "$SCRATCH/wan-menu-candidate"

# For story, flashbacks, or other one-shots: audit only, no wrap comparison.
py -3.11 -B "$TOOL" audit path/to/flashback.mp4 --out-dir "$SCRATCH/wan-flashback"

py -3.11 -B -m unittest discover -s rust/tools/wan_qa -v
```

On platforms without the Windows `py` launcher, use `python3.11` and an appropriate scratch path.

## Read the report

- `frames.csv`: one row per decoded frame of the first video stream, in presentation order. `pts_ticks` uses the `time_base` in `summary.json`; `time_seconds` is relative to the first decoded timestamp. Blank means unavailable, not zero. The first row has no previous-frame metrics.
- **Luma and clipping:** min, p05, mean, p50, p95, max, signed mean changes from previous/first, exact 0/255 and near-black/white (≤2/≥253) pixel percentages. Luma is the 8-bit grayscale proxy computed from decoded BGR, not coded Y-plane values or scene-linear light. Clipping counts are signals, not proof that highlights/shadows lost recoverable detail.
- **Motion and drift:** full-frame luma MAE (mean absolute error, in 8-bit code values), percent of pixels changing by more than 8 luma codes, and BGR MAE averaged over all channels. Registration estimates a global x/y translation from previous/first using downscaled high-pass phase correlation; units are original pixels, right/down positive. Low or unavailable responses leave coordinates blank. This is not optical flow or a camera-motion verdict.
- **Duplicates:** exact BGR equality; near-duplicate is BGR MAE ≤0.5, including exact duplicates. A mostly still, dark plate can have tiny moving regions even when flagged near-duplicate. The longest run counts transitions, not frames.
- `contact.png` samples the timeline; `motion.png` shows up to six strongest adjacent luma changes; `seam.png` (loops only) shows tail-neighbor, wrap, and head-neighbor pairs with luma difference images amplified ×4. The wrap ratio uses the larger neighbor as denominator; `null` means both neighbors are zero. `summary.json` also records the source SHA-256, dimensions, decoded count, timing, and thresholds.

## Prepare a loop candidate

Choose an ambient plate and trim to a readable cycle after checking the source evidence. Trim indices are zero-based `[start,end)`; omit `--end` for decoded count. Use `--overlap 0` for a hard trim, or `k >= 2` with at least two untouched body frames. The output is `[start+k,end-k)` followed by `k` blends, pairing `end-k+i` with `start+i` at head weight `i/(k-1)`. The last blend has the full weight of `start+k-1`; wrapping resumes at `start+k`. Output length is `end-start-k` frames, with no duplicate endpoint inserted or frame-rate conversion.

The candidate is a silent 8-bit H.264/yuv420p MP4 preview, not a color/alpha/audio-preserving master. Loop mode requires even dimensions, square pixels, no rotation metadata, and known constant frame cadence; audit still measures irregular timestamps without retiming them. Verify `loop.json`, `source/`, `candidate/`, and (for a crossfade) `blend.png`. The source CSV covers the whole source; the source seam is the selected trim's raw wrap. The candidate CSV and sheets are from the **decoded encode**. The receipt verifies exact output frame timestamps, dimensions, frame count and track/movie durations, and reports the largest luma jump through the blend, including its entry.

A crossfade can move a jump into the overlap, add ghosts, or worsen the decoded wrap. Compare the unchanged source and candidate in motion at native display scale with the intended mask, scrims and UI before choosing one. No metric or sheet grants visual approval; the example is a technical exercise, not a promotion recommendation.
