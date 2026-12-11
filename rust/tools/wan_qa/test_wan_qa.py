"""CPU-only integration tests. Run with Python 3.11 and FFmpeg on PATH."""

import csv
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import numpy as np
from PIL import Image

from wan_qa import Drift


TOOL = Path(__file__).with_name('wan_qa.py')
REAL = TOOL.parents[3] / 'art/wan/menu/menu_thunder_veil.mp4'
W, H = 64, 48


def fixture(path, frames, fps='24'):
    subprocess.run(
        ['ffmpeg', '-v', 'error', '-f', 'rawvideo', '-pixel_format', 'bgr24',
         '-video_size', f'{W}x{H}', '-framerate', fps, '-i', 'pipe:0',
         '-threads', '1', '-c:v', 'ffv1', '-pix_fmt', 'bgr0', str(path)],
        input=b''.join(bytes([f]) * W * H * 3 if isinstance(f, int) else f for f in frames),
        check=True,
    )


class WanQA(unittest.TestCase):
    def setUp(self):
        scratch = Path(os.environ['LOCALAPPDATA']) / 'hermes/cache/scratch' if os.name == 'nt' else None
        if scratch is not None:
            scratch.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def cli(self, *args, ok=True):
        proc = subprocess.run([sys.executable, '-B', str(TOOL), *map(str, args)],
                              capture_output=True, text=True)
        if ok:
            self.assertEqual(proc.returncode, 0, proc.stderr)
        else:
            self.assertNotEqual(proc.returncode, 0, proc.stdout)
        return proc

    def test_audit_keeps_every_decoded_frame_and_compares_wrap_to_neighbors(self):
        source, out = self.root / 'cut.mkv', self.root / 'audit'
        fixture(source, [0, 8, 8, 30, 240, 255])
        self.cli('audit', source, '--kind', 'loop', '--out-dir', out)
        summary = json.loads((out / 'summary.json').read_text(encoding='utf-8'))
        with (out / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual([int(row['frame']) for row in rows], list(range(6)))
        self.assertEqual([float(row['luma_mean']) for row in rows], [0, 8, 8, 30, 240, 255])
        self.assertEqual(rows[0]['motion_luma_mae'], '')
        self.assertEqual(float(rows[3]['motion_luma_mae']), 22)
        self.assertEqual(float(rows[0]['near_black_pct']), 100)
        self.assertEqual(float(rows[-1]['near_white_pct']), 100)
        self.assertEqual(rows[2]['exact_duplicate_prev'], 'True')
        self.assertEqual([int(row['pts_ticks']) for row in rows], [0, 42, 83, 125, 167, 208])
        self.assertEqual(summary['video']['decoded_frames'], 6)
        self.assertEqual(summary['counts']['exact_duplicate_prev'], 1)
        wrap = summary['seam']
        self.assertEqual([wrap[p]['luma_mae'] for p in ('tail_neighbor', 'wrap', 'head_neighbor')], [15, 255, 8])
        self.assertEqual(wrap['wrap_vs_larger_neighbor'], 17)
        for name in ('contact.png', 'motion.png', 'seam.png'):
            with Image.open(out / name) as image:
                self.assertGreater(image.width, 240)
                image.verify()

    def test_trim_crossfade_preserves_phase_and_fractional_frame_period(self):
        source, out = self.root / 'blend.mkv', self.root / 'loop'
        fixture(source, [0, 10, 20, 30, 40, 50, 60, 160, 170, 180, 255], fps='24000/1001')
        self.cli('loop', source, '--kind', 'loop', '--start', 1, '--end', 10,
                 '--overlap', 3, '--out-dir', out)
        result = json.loads((out / 'loop.json').read_text(encoding='utf-8'))
        self.assertEqual(result['plan']['body_range'], [4, 7])
        self.assertEqual(result['plan']['next_source_frame'], 4)
        self.assertEqual(result['plan']['last_source_frame_at_full_weight'], 3)
        self.assertEqual(result['timing']['frame_step_ticks'], 1001)
        self.assertEqual(result['timing']['movie_timescale'], 24000)
        self.assertEqual(result['timing']['duration_seconds_exact'], '1001/4000')
        self.assertEqual(len(result['source']['sha256']), 64)
        self.assertNotEqual(result['source']['sha256'], result['candidate']['sha256'])
        with (out / 'candidate' / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual([int(row['pts_ticks']) for row in rows], [0, 1001, 2002, 3003, 4004, 5005])
        for row, value in zip(rows, [40, 50, 60, 160, 95, 30]):
            # The previews are lossy 4:2:0 transcodes; test phase, not losslessness.
            self.assertAlmostEqual(float(row['luma_mean']), value, delta=4)
        self.assertGreater(result['source']['seam']['wrap']['luma_mae'], 160)
        self.assertAlmostEqual(result['candidate']['seam']['wrap']['luma_mae'], 10, delta=3)
        self.assertEqual(result['visual_approval'], 'not_assessed')
        self.assertTrue((out / 'loop.mp4').is_file())
        self.assertTrue((out / 'blend.png').is_file())

    def test_trim_only_keeps_interval_and_will_not_overwrite_reports(self):
        source, out = self.root / 'cut.mkv', self.root / 'trim'
        fixture(source, [0, 30, 70, 180, 255])
        args = ('loop', source, '--kind', 'loop', '--start', 1, '--end', 4, '--out-dir', out)
        self.cli(*args)
        receipt = (out / 'loop.json').read_bytes()
        data = json.loads(receipt)
        self.assertEqual(data['plan']['body_range'], [1, 4])
        self.assertEqual(data['candidate']['video']['decoded_frames'], 3)
        self.assertIsNone(data['blend_entry'])
        self.assertFalse((out / 'blend.png').exists())
        with (out / 'candidate' / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            means = [float(row['luma_mean']) for row in csv.DictReader(handle)]
        for actual, expected in zip(means, [30, 70, 180]):
            self.assertAlmostEqual(actual, expected, delta=4)
        self.cli(*args, ok=False)
        self.assertEqual((out / 'loop.json').read_bytes(), receipt)

    def test_drift_has_no_half_pixel_bias_on_odd_fft_sizes(self):
        drift = Drift(225, 135)
        pattern = np.random.default_rng(25).integers(0, 256, (135, 225), dtype=np.uint8)
        first = drift.view(pattern)
        x, y, response = drift.compare(first, first)
        self.assertAlmostEqual(x, 0, delta=0.05)
        self.assertAlmostEqual(y, 0, delta=0.05)
        self.assertGreater(response, 0.8)
        moved = drift.view(np.roll(pattern, (-2, 3), axis=(0, 1)))
        x, y, response = drift.compare(first, moved)
        self.assertAlmostEqual(x, 3, delta=0.2)
        self.assertAlmostEqual(y, -2, delta=0.2)
        self.assertGreater(response, 0.8)
        self.assertEqual(drift.compare(first, drift.view(np.full_like(pattern, 50))), (None, None, None))

    def test_narrative_default_never_encodes_or_reports_a_wrap(self):
        source, out = self.root / 'oneshot.mkv', self.root / 'report'
        fixture(source, [20, 30, 90, 100])
        unapproved = self.root / 'not-written'
        self.cli('loop', source, '--out-dir', unapproved, ok=False)
        self.cli('loop', source, '--kind', 'oneshot', '--out-dir', unapproved, ok=False)
        self.assertFalse(unapproved.exists())
        self.cli('audit', source, '--out-dir', out)
        summary = json.loads((out / 'summary.json').read_text(encoding='utf-8'))
        self.assertEqual(summary['kind'], 'oneshot')
        self.assertIsNone(summary['seam'])
        self.assertFalse((out / 'seam.png').exists())
        self.assertFalse(list(out.glob('*.mp4')))

    def test_irregular_source_is_audited_without_retiming_but_not_encoded(self):
        cfr, source, out = self.root / 'cfr.mkv', self.root / 'irregular.mkv', self.root / 'report'
        fixture(cfr, range(8))
        subprocess.run(['ffmpeg', '-v', 'error', '-threads', '1', '-i', str(cfr),
                        '-filter_threads', '1', '-vf', 'setpts=PTS+100*gte(N\\,3)',
                        '-fps_mode', 'passthrough', '-enc_time_base', '1/1000',
                        '-threads', '1', '-c:v', 'ffv1', str(source)], check=True)
        self.cli('audit', source, '--out-dir', out)
        summary = json.loads((out / 'summary.json').read_text(encoding='utf-8'))
        self.assertEqual(summary['video']['cadence'], 'irregular')
        with (out / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            ticks = [int(row['pts_ticks']) for row in csv.DictReader(handle)]
        self.assertEqual(len(ticks), 8)
        self.assertGreater(ticks[3] - ticks[2], 100)
        rejected = self.root / 'rejected'
        result = self.cli('loop', source, '--kind', 'loop', '--out-dir', rejected, ok=False)
        self.assertIn('constant frame cadence', result.stderr)
        self.assertFalse(rejected.exists())

    @unittest.skipUnless(REAL.is_file(), 'Showdown menu preview is not present')
    def test_showdown_menu_preview(self):
        out = self.root / 'menu'
        self.cli('audit', REAL, '--kind', 'loop', '--out-dir', out)
        summary = json.loads((out / 'summary.json').read_text(encoding='utf-8'))
        video = summary['video']
        self.assertEqual((video['width'], video['height']), (1280, 704))
        self.assertEqual((video['decoded_frames'], video['nominal_fps'], video['cadence']), (120, '24', 'cfr'))
        with (out / 'frames.csv').open(newline='', encoding='utf-8') as handle:
            self.assertEqual([int(row['frame']) for row in csv.DictReader(handle)], list(range(120)))
        self.assertEqual(summary['seam']['wrap']['from_frame'], 119)
        self.assertEqual(summary['seam']['wrap']['to_frame'], 0)
        self.assertEqual(summary['visual_approval'], 'not_assessed')


if __name__ == '__main__':
    unittest.main()
