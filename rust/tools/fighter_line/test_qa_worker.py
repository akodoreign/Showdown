"""CPU-only Line34 acceptance tests. All generated assets live in Hermes scratch."""
import base64
import hashlib
import io
import json
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from PIL import Image


ROOT = Path(__file__).resolve().parent
FIXTURES = Path.home() / 'Documents' / 'Showdown-Fighter-Rebuild' / 'Natsuko' / 'Review28' / 'Bald30'
SCRATCH = Path.home() / 'AppData' / 'Local' / 'hermes' / 'cache' / 'scratch'
JOB = dict(fighter='natsuko', seed=32, item=1, version=32)


class WorkerTest(unittest.TestCase):
    def setUp(self):
        SCRATCH.mkdir(parents=True, exist_ok=True)
        self.tmp = tempfile.TemporaryDirectory(prefix='line34-qa-', dir=SCRATCH)
        self.addCleanup(self.tmp.cleanup)
        self.folder = Path(self.tmp.name)
        self.paint = self.folder / 'paint.glb'

    def fixture(self, name):
        shutil.copyfile(FIXTURES / name, self.paint)

    def test_combined32_passes_across_uv_seams_and_writes_cpu_evidence(self):
        from qa_worker import check

        self.fixture('combined32.glb')
        result = check(JOB, self.folder)
        self.assertEqual(result['status'], 'pass', result['issues'])
        self.assertEqual(result['issues'], [])
        self.assertEqual(result['job'], JOB)
        self.assertEqual(result['triangles'], 80000)
        self.assertEqual(result['connectivity']['component_count'], 1)
        self.assertEqual(result['connectivity']['welded_vertices'], 40002)
        self.assertEqual(result['materials'][0]['maps']['baseColorTexture']['size'], [4096, 4096])
        expected = '0d4a350d3022eca938e4348f7ae1e64b26dd6c09a5f91f86d7342a00fae62740'
        self.assertEqual(result['sha256'], expected)
        self.assertEqual(hashlib.sha256(self.paint.read_bytes()).hexdigest(), expected)
        self.assertEqual(json.loads((self.folder / 'qa.json').read_text(encoding='utf-8')), result)
        self.assertEqual(result['preview'], 'preview.png')
        self.assertEqual([v['yaw_degrees'] for v in result['views']], [0, 45, 90, 180, 270])
        self.assertTrue(all(v['covered_pixels'] > 0 for v in result['views']))
        with Image.open(self.folder / 'preview.png') as preview:
            self.assertEqual(preview.format, 'PNG')
            preview.load()
            self.assertGreater(len(preview.getcolors(maxcolors=5000) or range(5001)), 20)

    def mutate(self, alter):
        raw = self.paint.read_bytes()
        size = struct.unpack_from('<I', raw, 12)[0]
        doc = json.loads(raw[20:20+size])
        alter(doc)
        encoded = json.dumps(doc).encode('utf-8')
        encoded += b' ' * (-len(encoded) % 4)
        after = struct.pack('<I4s', len(encoded), b'JSON') + encoded + raw[20+size:]
        self.paint.write_bytes(struct.pack('<4sII', b'glTF', 2, len(after)+12) + after)

    def test_failed_bald30_paint_reports_40_collapsed_uvs_and_renders_diagnostic(self):
        from qa_worker import check

        self.fixture('paint.glb')
        result = check(JOB, self.folder)
        self.assertEqual(result['status'], 'fail')
        self.assertEqual(result['triangles'], 80000)
        self.assertEqual(result['connectivity']['component_count'], 1)
        self.assertEqual(result['primitives'][0]['uv']['TEXCOORD_0']['collapsed_triangles'], 40)
        self.assertTrue(any('40 surface triangles with collapsed TEXCOORD_0' in x for x in result['issues']))
        self.assertEqual(result['sha256'], hashlib.sha256(self.paint.read_bytes()).hexdigest())
        self.assertFalse(result['visual_approval'])
        self.assertTrue(all(v['covered_pixels'] > 0 for v in result['views']))
        with Image.open(self.folder / 'preview.png') as preview:
            self.assertEqual(preview.format, 'PNG')
            preview.load()

    def test_bad_bytes_replace_prior_pass_evidence(self):
        from qa_worker import check

        self.fixture('combined32.glb')
        self.assertEqual(check(JOB, self.folder)['status'], 'pass')
        self.paint.write_bytes(b'not a GLB')
        result = check(JOB, self.folder)
        self.assertEqual(result['status'], 'fail')
        self.assertEqual(result['sha256'], hashlib.sha256(b'not a GLB').hexdigest())
        self.assertEqual(result['views'], [])
        self.assertEqual(json.loads((self.folder / 'qa.json').read_text(encoding='utf-8')), result)
        with Image.open(self.folder / 'preview.png') as preview:
            self.assertEqual(preview.size, (1000, 100))

    def test_disconnected_mesh_fails_despite_textures_and_triangle_budget(self):
        from qa_worker import check

        self.fixture('combined32.glb')

        def duplicate_node(doc):
            doc['nodes'].append({'mesh': 0, 'translation': [3, 0, 0]})
            doc['scenes'][0]['nodes'].append(len(doc['nodes']) - 1)

        self.mutate(duplicate_node)
        result = check(JOB, self.folder)
        self.assertEqual(result['status'], 'fail')
        self.assertEqual(result['connectivity']['component_triangles'], [80000, 80000])
        self.assertTrue(any('edge-connected' in x for x in result['issues']))

    def test_non_square_4k_albedo_and_low_surface_budget_both_fail(self):
        from qa_worker import check

        self.fixture('combined32.glb')
        image = io.BytesIO()
        Image.new('RGB', (4096, 16), (230, 190, 150)).save(image, 'PNG')
        uri = 'data:image/png;base64,' + base64.b64encode(image.getvalue()).decode('ascii')

        def downgrade(doc):
            index = doc['meshes'][0]['primitives'][0]['indices']
            doc['accessors'][index]['count'] = 3000
            doc['images'][0] = {'uri': uri}

        self.mutate(downgrade)
        result = check(JOB, self.folder)
        self.assertEqual(result['status'], 'fail')
        self.assertEqual(result['surface_triangles'], 1000)
        self.assertTrue(any('at least 50000' in x for x in result['issues']))
        self.assertTrue(any('expected 4096x4096' in x for x in result['issues']))

    def test_noon_handoff_uses_exact_qa_bytes_and_composes_five_views(self):
        from qa_worker import check, render

        self.fixture('combined32.glb')
        result = check(JOB, self.folder)
        names = ('front', 'three-quarter', 'profile', 'rear', 'other-profile')
        colors = ('red', 'green', 'blue', 'orange', 'purple')

        def complete_subprocess(command, **kwargs):
            self.assertIn('--background', command)
            self.assertIn('--python-exit-code', command)
            self.assertTrue(Path(command[command.index('--python') + 1]).is_file())
            self.assertTrue(kwargs['check'])
            self.assertGreater(kwargs['timeout'], 0)
            src, outputs, expected_triangles = command[command.index('--')+1:]
            self.assertEqual(int(expected_triangles), 80000)
            self.assertEqual(hashlib.sha256(Path(src).read_bytes()).hexdigest(), result['sha256'])
            self.assertNotEqual(Path(src), self.paint)
            for name, color in zip(names, colors):
                frame = Image.new('RGBA', (576, 576))
                frame.paste(color, (100, 100, 476, 476))
                frame.save(Path(outputs) / f'{name}.png')
            return subprocess.CompletedProcess(command, 0, stdout='test subprocess boundary')

        with patch('qa_worker._blender_executable', return_value='blender-for-test'), \
                patch('qa_worker.subprocess.run', side_effect=complete_subprocess) as call:
            board = render(JOB, self.folder)
        call.assert_called_once()
        self.assertEqual(board, self.folder / 'noon.png')
        with Image.open(board) as out:
            self.assertEqual(out.width, 5*576)
            self.assertEqual(out.info['paint_sha256'], result['sha256'])
            self.assertEqual(out.info['yaw_degrees'], '0,45,90,180,270')
            for i, color in enumerate(colors):
                self.assertEqual(out.getpixel((i*576+288, out.height-288)), Image.new('RGB', (1, 1), color).getpixel((0, 0)))

    def test_noon_rejects_changed_paint_before_blender(self):
        from qa_worker import check, render

        self.fixture('combined32.glb')
        check(JOB, self.folder)
        self.fixture('paint.glb')
        with patch('qa_worker.subprocess.run') as call:
            with self.assertRaisesRegex(ValueError, 'changed since CPU QA'):
                render(JOB, self.folder)
        call.assert_not_called()
        self.assertFalse((self.folder / 'noon.png').exists())

    def test_noon_missing_view_never_leaves_a_board(self):
        from qa_worker import check, render

        self.fixture('combined32.glb')
        check(JOB, self.folder)
        (self.folder / 'noon.png').write_bytes(b'stale')
        with patch('qa_worker._blender_executable', return_value='blender-for-test'), \
                patch('qa_worker.subprocess.run', return_value=subprocess.CompletedProcess([], 0, stdout='')):
            with self.assertRaisesRegex(RuntimeError, 'missing Noon view'):
                render(JOB, self.folder)
        self.assertFalse((self.folder / 'noon.png').exists())


if __name__ == '__main__':
    unittest.main()
