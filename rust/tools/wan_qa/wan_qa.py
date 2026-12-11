"""Streaming, CPU-only frame evidence for Showdown's Wan video plates."""

import argparse
from contextlib import closing
import csv
from dataclasses import dataclass
from fractions import Fraction
import hashlib
import heapq
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

import cv2
import numpy as np
from PIL import Image, ImageDraw


cv2.setNumThreads(1)
cv2.ocl.setUseOpenCL(False)
ACTIVE_LUMA = 8  # strict >, in 8-bit display-luma codes
NEAR_DUP_BGR = 0.5  # inclusive, mean per channel
DRIFT_RESPONSE = 0.15
TILE = (256, 144)


class QAError(ValueError):
    pass


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + '\n', encoding='utf-8')


def digest(path):
    with path.open('rb') as handle:
        return hashlib.file_digest(handle, 'sha256').hexdigest()


def fraction(value):
    try:
        return Fraction(value)
    except (TypeError, ValueError, ZeroDivisionError):
        return None


@dataclass
class Video:
    file: Path
    stream: dict
    container: dict
    ticks: list

    @property
    def width(self):
        return self.stream['width']

    @property
    def height(self):
        return self.stream['height']

    @property
    def rate(self):
        return fraction(self.stream.get('r_frame_rate')) or fraction(self.stream.get('avg_frame_rate'))

    @property
    def time_base(self):
        return Fraction(self.stream['time_base'])

    def relative_time(self, index):
        if self.ticks[index] is not None and self.ticks[0] is not None:
            return float((self.ticks[index] - self.ticks[0]) * self.time_base)
        return None

    def cadence(self):
        rate = self.rate
        if not rate or rate <= 0 or any(tick is None for tick in self.ticks):
            return 'unknown', None
        if any(b <= a for a, b in zip(self.ticks, self.ticks[1:])):
            return 'irregular', None
        tick_step = 1 / (rate * self.time_base)
        errors = [abs((tick - self.ticks[0]) - i * tick_step) for i, tick in enumerate(self.ticks)]
        max_error = max(errors)
        within_quantization = all(abs((b - a) - tick_step) < 1 for a, b in zip(self.ticks, self.ticks[1:]))
        return ('cfr' if max_error <= 1 and within_quantization else 'irregular'), float(max_error)

    def receipt(self, frame_count):
        cadence, error = self.cadence()
        return {
            'width': self.width, 'height': self.height, 'codec': self.stream.get('codec_name'),
            'pixel_format': self.stream.get('pix_fmt'), 'sample_aspect_ratio': self.stream.get('sample_aspect_ratio'),
            'decoded_frames': frame_count, 'reported_frame_count': self.stream.get('nb_frames'),
            'nominal_fps': str(self.rate) if self.rate else None,
            'reported_average_fps': self.stream.get('avg_frame_rate'), 'time_base': str(self.time_base),
            'first_pts_ticks': self.ticks[0], 'last_pts_ticks': self.ticks[-1],
            'cadence': cadence, 'max_cfr_phase_error_ticks': error,
            'nominal_duration_seconds': float(frame_count / self.rate) if self.rate and cadence == 'cfr' else None,
            'stream_duration_seconds': self.stream.get('duration'),
            'container_duration_seconds': self.container.get('duration'),
        }


def probe(file):
    raw = subprocess.check_output([
        'ffprobe', '-v', 'error', '-threads', '1', '-select_streams', 'v:0', '-show_frames',
        '-show_streams', '-show_format', '-show_entries',
        'frame=best_effort_timestamp:stream=index,width,height,codec_name,pix_fmt,sample_aspect_ratio,'
        'r_frame_rate,avg_frame_rate,time_base,nb_frames,duration,duration_ts:stream_tags=rotate:'
        'stream_side_data=rotation:format=duration', '-of', 'json', str(file),
    ])
    data = json.loads(raw)
    if not data.get('streams') or not data.get('frames'):
        raise QAError(f'No decodable first video stream: {file}')
    ticks = [int(frame['best_effort_timestamp']) if 'best_effort_timestamp' in frame else None
             for frame in data['frames']]
    return Video(file, data['streams'][0], data.get('format', {}), ticks)


def decode(video):
    """Yield exactly one packed BGR frame per display-order decode (no fps filter)."""
    command = [
        'ffmpeg', '-v', 'error', '-nostdin', '-xerror', '-filter_threads', '1',
        '-threads', '1', '-noautorotate', '-i', str(video.file), '-map', '0:v:0',
        '-an', '-sn', '-dn', '-fps_mode', 'passthrough', '-pix_fmt', 'bgr24',
        '-threads', '1', '-f', 'rawvideo', 'pipe:1',
    ]
    size = video.width * video.height * 3
    with subprocess.Popen(command, stdout=subprocess.PIPE) as proc:
        assert proc.stdout is not None
        try:
            while buffer := proc.stdout.read(size):
                if len(buffer) != size:
                    raise QAError(f'Incomplete decoded frame in {video.file}')
                yield np.frombuffer(buffer, np.uint8).reshape(video.height, video.width, 3)
            if proc.wait() != 0:
                raise QAError(f'FFmpeg decode failed: {video.file}')
        finally:
            if proc.poll() is None:  # caller may intentionally stop after a trim
                proc.kill()
                proc.wait()


class Drift:
    """Estimate global translation on a small high-pass view, not optical flow."""

    def __init__(self, width, height):
        scale = min(1.0, 256 / max(width, height))
        self.size = (max(2, round(width * scale)), max(2, round(height * scale)))
        self.x_scale, self.y_scale = width / self.size[0], height / self.size[1]
        self.window = cv2.createHanningWindow(self.size, cv2.CV_32F)
        # An odd DFT axis introduces a half-sample bias in phaseCorrelate's center.
        self.pad_x, self.pad_y = (2 * cv2.getOptimalDFTSize((n + 1) // 2) - n for n in self.size)

    def view(self, luma):
        small = cv2.resize(luma, self.size, interpolation=cv2.INTER_AREA).astype(np.float32)
        highpass = small - cv2.GaussianBlur(small, (0, 0), 2)
        if highpass.std() < 0.5:
            return None
        return cv2.copyMakeBorder(highpass * self.window, 0, self.pad_y, 0, self.pad_x, cv2.BORDER_CONSTANT)

    def compare(self, a, b):
        if a is None or b is None:
            return None, None, None
        (x, y), response = cv2.phaseCorrelate(a, b)
        if not all(map(math.isfinite, (x, y, response))):
            return None, None, None
        if response < DRIFT_RESPONSE:
            return None, None, response
        return x * self.x_scale, y * self.y_scale, response


@dataclass
class Frame:
    bgr: np.ndarray
    luma: np.ndarray
    drift: np.ndarray | None
    mean: float


def measure(frame):
    # Integer bins of full-resolution decoded display luma, not encoded Y-plane codes.
    hist = cv2.calcHist([frame.luma], [0], None, [256], [0, 256]).ravel().astype(np.int64)
    cdf = hist.cumsum()
    size = frame.luma.size
    return {
        'luma_min': int(cdf.searchsorted(1)),
        'luma_p05': int(cdf.searchsorted(math.ceil(size * 0.05))),
        'luma_mean': frame.mean,
        'luma_p50': int(cdf.searchsorted(math.ceil(size * 0.50))),
        'luma_p95': int(cdf.searchsorted(math.ceil(size * 0.95))),
        'luma_max': int(cdf.searchsorted(size)),
        'black_pct': 100 * int(hist[0]) / size, 'white_pct': 100 * int(hist[255]) / size,
        'near_black_pct': 100 * int(hist[:3].sum()) / size, 'near_white_pct': 100 * int(hist[253:].sum()) / size,
    }


def compare(a, b, drift):
    diff = cv2.absdiff(a.luma, b.luma)
    bgr_mae = cv2.norm(a.bgr, b.bgr, cv2.NORM_L1) / a.bgr.size
    x, y, confidence = drift.compare(a.drift, b.drift)
    return {
        'luma_mae': cv2.mean(diff)[0], 'luma_delta': b.mean - a.mean,
        'active_pct': cv2.countNonZero(cv2.compare(diff, ACTIVE_LUMA, cv2.CMP_GT)) * 100 / diff.size,
        'bgr_mae': bgr_mae, 'exact_duplicate': bgr_mae == 0,
        'near_duplicate': bgr_mae <= NEAR_DUP_BGR,
        'drift_x_px': x, 'drift_y_px': y, 'drift_response': confidence,
    }


PAIR_FIELDS = {
    'luma_mae': 'motion_luma_mae', 'luma_delta': 'luma_delta_prev', 'active_pct': 'motion_active_pct',
    'bgr_mae': 'motion_bgr_mae', 'exact_duplicate': 'exact_duplicate_prev',
    'near_duplicate': 'near_duplicate_prev', 'drift_x_px': 'drift_prev_x_px',
    'drift_y_px': 'drift_prev_y_px', 'drift_response': 'drift_prev_response',
}


def thumbnail(bgr):
    h, w = bgr.shape[:2]
    ratio = min(TILE[0] / w, TILE[1] / h, 1)
    small = cv2.resize(bgr, (max(1, round(w * ratio)), max(1, round(h * ratio))), interpolation=cv2.INTER_AREA)
    return Image.fromarray(cv2.cvtColor(small, cv2.COLOR_BGR2RGB))


def sheet(path, title, cells, cols):
    if not cells:
        return
    gap, top, label_height = 10, 32, 32
    stride_x, stride_y = TILE[0] + gap, TILE[1] + gap + label_height
    image = Image.new('RGB', (gap + stride_x * cols, top + stride_y * math.ceil(len(cells) / cols)), '#11141c')
    draw = ImageDraw.Draw(image)
    draw.text((gap, 9), title, fill='#ffdc96')
    for i, (thumb, label) in enumerate(cells):
        x, y = gap + (i % cols) * stride_x, top + (i // cols) * stride_y
        if thumb is not None:
            image.paste(thumb, (x + (TILE[0] - thumb.width) // 2, y + (TILE[1] - thumb.height) // 2))
        draw.multiline_text((x + 3, y + TILE[1] + 1), label, fill='#e9eafa', spacing=2)
    image.save(path, compress_level=1)


def seam_report(frames, start, end, drift, out):
    if end - start < 2:
        return None
    pairs = [('tail_neighbor', end - 2, end - 1), ('wrap', end - 1, start),
             ('head_neighbor', start, start + 1)]
    result = {'range_start_inclusive': start, 'range_end_exclusive': end}
    cells = []
    for name, i, j in pairs:
        a, b = frames[i], frames[j]
        stats = compare(a, b, drift)
        result[name] = {'from_frame': i, 'to_frame': j, **stats}
        diff = cv2.convertScaleAbs(cv2.absdiff(a.luma, b.luma), alpha=4)
        cells.extend([(thumbnail(a.bgr), f'{name}: #{i}'), (thumbnail(b.bgr), f'to #{j}'),
                      (thumbnail(cv2.cvtColor(diff, cv2.COLOR_GRAY2BGR)), f'|luma diff| x4\nMAE {stats["luma_mae"]:.3f}')])
    wrap = result['wrap']['luma_mae']
    larger = max(result[name]['luma_mae'] for name in ('tail_neighbor', 'head_neighbor'))
    result['wrap_minus_larger_neighbor'] = wrap - larger
    result['wrap_vs_larger_neighbor'] = wrap / larger if larger else None
    sheet(out / 'seam.png', 'Loop seam: tail neighbor  /  last -> first  /  head neighbor', cells, 3)
    return result


def audit(video, out, kind, seam_range=None, display_name=None, capture=None):
    count = len(video.ticks)
    start, end = seam_range or (0, count)
    if not 0 <= start < end <= count:
        raise QAError(f'Invalid frame interval [{start}, {end}) for {count} decoded frames')
    out.mkdir(parents=True, exist_ok=True)
    sample_count = min(20, count)
    sample_indices = {round(i * (count - 1) / max(1, sample_count - 1)) for i in range(sample_count)}
    if capture is not None:
        sample_indices.update(capture)
    seam_indices = {start, start + 1, end - 2, end - 1} if kind == 'loop' and end - start >= 2 else set()
    edge, contact, peaks = {}, [], []
    drift = Drift(video.width, video.height)
    first, previous, previous_thumb = None, None, None
    exact = near = longest = run = decoded = 0
    with (out / 'frames.csv').open('w', newline='', encoding='utf-8') as handle, closing(decode(video)) as frames:
        writer = None
        for i, bgr in enumerate(frames):
            if i >= count:
                raise QAError('FFmpeg decoded more frames than ffprobe')
            luma = cv2.cvtColor(bgr, cv2.COLOR_BGR2GRAY)
            frame = Frame(bgr, luma, drift.view(luma), cv2.mean(luma)[0])
            if first is None:
                first = frame
            row = {'frame': i, 'pts_ticks': video.ticks[i], 'time_seconds': video.relative_time(i), **measure(frame)}
            stats = compare(previous, frame, drift) if previous is not None else {}
            row.update({column: stats.get(key) for key, column in PAIR_FIELDS.items()})
            x, y, response = drift.compare(first.drift, frame.drift)
            row.update(luma_delta_from_first=frame.mean - first.mean, drift_first_x_px=x, drift_first_y_px=y,
                       drift_first_response=response)
            if writer is None:
                writer = csv.DictWriter(handle, list(row))
                writer.writeheader()
            writer.writerow(row)
            exact += bool(stats.get('exact_duplicate'))
            near += bool(stats.get('near_duplicate'))
            run = run + 1 if stats.get('near_duplicate') else 0
            longest = max(longest, run)
            if i in seam_indices:
                edge[i] = frame
            thumb = thumbnail(frame.bgr)
            if capture is not None and i in capture:
                capture[i] = thumb
            if i in sample_indices:
                t = row['time_seconds']
                timestamp = f'{t:.3f}s' if t is not None else 'PTS unavailable'
                contact.append((thumb, f'#{i}  {timestamp}\nluma mean {frame.mean:.2f}'))
            if stats:
                score = stats['luma_mae']
                item = (score, i, previous_thumb, thumb)
                if len(peaks) < 6:
                    heapq.heappush(peaks, item)
                elif (score, i) > peaks[0][:2]:
                    heapq.heapreplace(peaks, item)
            previous, previous_thumb = frame, thumb
            decoded += 1
    if decoded != count:
        raise QAError(f'FFprobe listed {count} frames but FFmpeg decoded {decoded}')
    motion = []
    for score, i, a, b in sorted(peaks, reverse=True):
        motion.extend([(a, f'#{i - 1} before'), (b, f'#{i} after\nluma MAE {score:.3f}')])
    sheet(out / 'contact.png', 'Contact sheet: temporal samples (not a visual approval)', contact, 5)
    sheet(out / 'motion.png', 'Largest adjacent display-luma changes, ranked', motion, 4)
    summary = {
        'schema_version': 1, 'kind': kind, 'file': display_name or str(video.file), 'sha256': digest(video.file),
        'video': video.receipt(decoded),
        'counts': {'exact_duplicate_prev': exact, 'near_duplicate_prev_including_exact': near,
                   'longest_near_duplicate_run_transitions': longest},
        'thresholds': {'active_luma_absdiff_gt': ACTIVE_LUMA, 'near_duplicate_bgr_mae_lte': NEAR_DUP_BGR,
                       'near_black_luma_lte': 2, 'near_white_luma_gte': 253, 'drift_response_gte': DRIFT_RESPONSE},
        'top_motion': [{'from_frame': i - 1, 'to_frame': i, 'luma_mae': score} for score, i, _, _ in sorted(peaks, reverse=True)],
        'seam': seam_report(edge, start, end, drift, out) if kind == 'loop' else None,
        'visual_approval': 'not_assessed',
    }
    write_json(out / 'summary.json', summary)
    return summary


@dataclass(frozen=True)
class LoopPlan:
    start: int
    end: int
    overlap: int

    @property
    def body_start(self):
        return self.start + self.overlap

    @property
    def body_end(self):
        return self.end - self.overlap

    @property
    def frames(self):
        return self.end - self.start - self.overlap

    def validate(self, video):
        if not 0 <= self.start < self.end <= len(video.ticks):
            raise QAError(f'Invalid frame interval [{self.start}, {self.end}) for {len(video.ticks)} decoded frames')
        if self.overlap < 0 or self.overlap == 1 or self.body_end - self.body_start < 2:
            raise QAError('Overlap must be zero or at least two frames and leave at least two untouched body frames')
        if video.cadence()[0] != 'cfr':
            raise QAError('Loop encoding requires known constant frame cadence; use audit for this source')
        if video.width % 2 or video.height % 2:
            raise QAError('Loop MP4 requires even video dimensions')
        if video.stream.get('sample_aspect_ratio') not in (None, 'N/A', '0:1', '1:1') or any(
            entry.get('rotation', 0) for entry in video.stream.get('side_data_list', [])
        ) or video.stream.get('tags', {}).get('rotate', '0') != '0':
            raise QAError('Loop MP4 requires square pixels and no rotation metadata')

    def receipt(self):
        return {
            'trim_range': [self.start, self.end], 'overlap_frames': self.overlap,
            'body_range': [self.body_start, self.body_end], 'output_frames': self.frames,
            'next_source_frame': self.body_start,
            'last_source_frame_at_full_weight': self.body_start - 1 if self.overlap else self.end - 1,
            'head_overlap_range': [self.start, self.body_start] if self.overlap else None,
            'tail_overlap_range': [self.body_end, self.end] if self.overlap else None,
            'weights': 'linear, head alpha = i/(overlap-1), both endpoint weights exact' if self.overlap else None,
        }


def encode_loop(video, plan, dest, timescale):
    command = [
        'ffmpeg', '-v', 'error', '-nostdin', '-n', '-filter_threads', '1', '-threads', '1',
        '-f', 'rawvideo', '-pixel_format', 'bgr24', '-video_size', f'{video.width}x{video.height}',
        '-framerate', str(video.rate), '-i', 'pipe:0', '-map', '0:v:0', '-an',
        '-fps_mode', 'passthrough', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '12',
        '-threads', '1', '-pix_fmt', 'yuv420p', '-movflags', '+faststart',
        '-video_track_timescale', str(timescale), '-movie_timescale', str(timescale), str(dest),
    ]
    # Spool only the head overlap to disk; the number of full-size RAM frames stays bounded.
    with tempfile.TemporaryFile(dir=dest.parent) as head, subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        assert encoder.stdin is not None
        written = 0
        try:
            with closing(decode(video)) as source:
                for i, frame in enumerate(source):
                    if i < plan.start:
                        continue
                    if i < plan.body_start:
                        head.write(memoryview(frame))
                        continue
                    if i >= plan.body_end and plan.overlap:
                        if i == plan.body_end:
                            head.seek(0)
                        raw = head.read(frame.nbytes)
                        if len(raw) != frame.nbytes:
                            raise QAError('Incomplete head-overlap frame')
                        other = np.frombuffer(raw, np.uint8).reshape(frame.shape)
                        alpha = (i - plan.body_end) / (plan.overlap - 1)
                        frame = cv2.addWeighted(frame, 1 - alpha, other, alpha, 0)
                    encoder.stdin.write(memoryview(frame))
                    written += 1
                    if i == plan.end - 1:
                        break
            if written != plan.frames:
                raise QAError(f'Expected {plan.frames} output frames, wrote {written}')
            encoder.stdin.close()
            if encoder.wait() != 0:
                raise QAError('FFmpeg loop encoding failed')
        finally:
            if encoder.poll() is None:
                encoder.kill()
                encoder.wait()


def movie_clock(path):
    """Read the muxed MP4 movie-header timescale and duration without loading media data."""
    def boxes(handle, end):
        while handle.tell() + 8 <= end:
            start = handle.tell()
            raw = handle.read(8)
            size, kind = int.from_bytes(raw[:4], 'big'), raw[4:8]
            if size == 1:
                size = int.from_bytes(handle.read(8), 'big')
            stop = start + size if size else end
            if not handle.tell() <= stop <= end:
                raise QAError('Invalid box size in encoded MP4')
            yield kind, stop
            handle.seek(stop)

    with path.open('rb') as handle:
        for kind, end in boxes(handle, path.stat().st_size):
            if kind != b'moov':
                continue
            for child, stop in boxes(handle, end):
                if child == b'mvhd':
                    version = handle.read(4)
                    if not version or version[0] not in (0, 1):
                        raise QAError('Unknown MP4 movie header version')
                    width = 8 if version[0] else 4
                    handle.seek(2 * width, 1)  # creation and modification times
                    if handle.tell() + 4 + width > stop:
                        raise QAError('Short MP4 movie header')
                    return int.from_bytes(handle.read(4), 'big'), int.from_bytes(handle.read(width), 'big')
    raise QAError('No movie clock in encoded MP4')


def verify_loop(source, result, plan, timescale):
    rate = source.rate
    assert rate is not None
    step = timescale * rate.denominator // rate.numerator
    expected_ticks = [i * step for i in range(plan.frames)]
    duration_ticks = plan.frames * step
    if (result.width, result.height, result.rate, result.time_base) != (
        source.width, source.height, rate, Fraction(1, timescale)
    ) or result.ticks != expected_ticks or str(result.stream.get('duration_ts')) != str(duration_ticks):
        raise QAError('Encoded frame count, dimensions, cadence, or track duration failed verification')
    movie_timescale, movie_duration = movie_clock(result.file)
    if (movie_timescale, movie_duration) != (timescale, duration_ticks):
        raise QAError('Encoded movie header timescale or duration failed verification')
    return {
        'frame_step_ticks': step, 'track_timescale': timescale, 'movie_timescale': movie_timescale,
        'duration_ticks': duration_ticks, 'duration_seconds_exact': str(Fraction(duration_ticks, timescale)),
        'verified': True,
    }


def make_loop(video, plan, out):
    plan.validate(video)
    out.mkdir()
    mp4 = out / 'loop.mp4'
    rate = video.rate
    assert rate is not None
    timescale = rate.numerator * max(1, 24000 // rate.numerator)
    if timescale > 2_147_483_647:
        raise QAError('Source frame rate cannot be represented in an MP4 timescale')
    indices = sorted({round(i * (plan.overlap - 1) / max(1, min(plan.overlap, 5) - 1))
                      for i in range(min(plan.overlap, 5))})
    body_frames = plan.body_end - plan.body_start
    source_thumbs = {base + i: None for base in (plan.start, plan.body_end) for i in indices}
    output_thumbs = {body_frames + i: None for i in indices}
    before = digest(video.file)
    source = audit(video, out / 'source', 'loop', (plan.start, plan.end), capture=source_thumbs)
    encode_loop(video, plan, mp4, timescale)
    if before != source['sha256'] or before != digest(video.file):
        raise QAError('Source video changed while measuring and encoding')
    encoded = probe(mp4)
    timing = verify_loop(video, encoded, plan, timescale)
    candidate = audit(encoded, out / 'candidate', 'loop', display_name=mp4.name, capture=output_thumbs)
    cells = []
    for i in indices:
        alpha = i / (plan.overlap - 1)
        tail, head, blend = plan.body_end + i, plan.start + i, body_frames + i
        cells.extend([(source_thumbs[tail], f'Source tail #{tail}  {1 - alpha:.0%}'),
                      (source_thumbs[head], f'Source head #{head}  {alpha:.0%}'),
                      (output_thumbs[blend], f'Decoded blend #{blend}')])
    sheet(out / 'blend.png', 'Blend samples: source tail  /  source head  /  encoded output', cells, 3)
    blend_entry = None
    blend_peak = None
    if plan.overlap:
        with (out / 'candidate' / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            for row in csv.DictReader(handle):
                index = int(row['frame'])
                if index >= body_frames:
                    change = {'from_frame': index - 1, 'to_frame': index, 'luma_mae': float(row['motion_luma_mae'])}
                    if index == body_frames:
                        blend_entry = change
                    if blend_peak is None or change['luma_mae'] > blend_peak['luma_mae']:
                        blend_peak = change
    write_json(out / 'loop.json', {
        'schema_version': 1, 'plan': plan.receipt(), 'timing': timing,
        'source': source, 'candidate': candidate, 'blend_entry': blend_entry,
        'blend_peak_including_entry': blend_peak, 'visual_approval': 'not_assessed',
    })


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    report = commands.add_parser('audit', help='Measure and make sheets without changing the video')
    report.add_argument('--kind', choices=('oneshot', 'loop'), default='oneshot')
    loop = commands.add_parser('loop', help='Encode and audit an explicitly opted-in ambient loop candidate')
    loop.add_argument('--kind', choices=('loop',), required=True, help='Explicitly declare an ambient loop, not a narrative shot')
    loop.add_argument('--start', type=int, default=0, help='First source frame, inclusive (default: 0)')
    loop.add_argument('--end', type=int, help='Last source frame, exclusive (default: decoded frame count)')
    loop.add_argument('--overlap', type=int, default=0, help='Crossfade length in frames (0 for trim only)')
    for sub in (report, loop):
        sub.add_argument('input', type=Path)
        sub.add_argument('--out-dir', type=Path, required=True, help='New output folder, preferably in scratch')
    args = parser.parse_args(argv)
    try:
        source = args.input.resolve(strict=True)
        out = args.out_dir.resolve()
        if not source.is_file() or out.exists():
            raise QAError('Select a video file and a new output directory')
        video = probe(source)
        out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='.wan-qa-', dir=out.parent) as temp:
            staged = Path(temp) / 'report'
            if args.command == 'loop':
                make_loop(video, LoopPlan(args.start, len(video.ticks) if args.end is None else args.end,
                                          args.overlap), staged)
            else:
                audit(video, staged, args.kind)
            staged.rename(out)
        print(out)
    except (OSError, subprocess.CalledProcessError, QAError, cv2.error) as error:
        parser.exit(1, f'wan_qa: {error}\n')


if __name__ == '__main__':
    main()
