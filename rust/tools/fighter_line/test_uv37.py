"""CPU-only regression and read-only Yasurugi integration check."""
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import unittest

import cv2
import numpy as np
from PIL import Image

from qa_assets.glb import Asset
from qa_worker import check
import test_uv_fix
from uv37 import _charts, repair

ROOT = Path(__file__).resolve().parent
PROD = Path.home() / 'Documents/Showdown-Fighter-Rebuild/Production/yasurugi/v001'
SCRATCH = Path.home() / 'AppData/Local/hermes/cache/scratch'
RAW_SHA = '183a74e6a6abe810ad014767164fd040d7dfc8894ac1d0773f13a99d0b629cb6'


def area(st):
    ab, ac = st[:, 1] - st[:, 0], st[:, 2] - st[:, 0]
    return ab[:, 0] * ac[:, 1] - ab[:, 1] * ac[:, 0]


def painted_mask(uv, faces, size):
    w, h = size
    xy = np.rint(uv * [w, h] - .5).astype(np.int32)
    mask = np.zeros((h, w), np.uint8)
    for face in faces:
        cv2.fillConvexPoly(mask, xy[face], 1)
    return mask


def panels(path):
    with Image.open(path) as img:
        return np.asarray(img)[46:].copy()  # Exclude status and view labels.


class UV37Test(unittest.TestCase):
    def test_yasurugi_qa_and_preservation(self):
        with tempfile.TemporaryDirectory(prefix='uv37-test-', dir=SCRATCH) as tmp:
            before, after = Path(tmp) / 'before', Path(tmp) / 'after'
            before.mkdir()
            after.mkdir()
            src, dst = before / 'paint.glb', after / 'paint.glb'
            shutil.copyfile(PROD / 'paint.glb', src)
            self.assertEqual(hashlib.sha256(src.read_bytes()).hexdigest(), RAW_SHA)
            job = json.loads((PROD / 'job.json').read_text(encoding='utf8'))
            old = check(job, before)
            self.assertEqual(old['issues'], [
                'node 0 mesh 0 primitive 0: 40 surface triangles with collapsed TEXCOORD_0'])
            receipt = repair(src, dst)
            new = check(job, after)
            self.assertEqual((new['status'], new['issues']), ('pass', []))
            self.assertEqual(new['sha256'], receipt['sha256'])
            self.assertEqual(receipt['source_sha256'], RAW_SHA)
            self.assertEqual(receipt['collapsed_triangles'], 40)
            self.assertEqual(receipt['islands'], 34)
            for key in ('connectivity', 'shape', 'surface_triangles', 'views'):
                self.assertEqual(old[key], new[key], key)
            np.testing.assert_array_equal(panels(before / 'preview.png'), panels(after / 'preview.png'))

            a, b = Asset(src.read_bytes()), Asset(dst.read_bytes())
            f, p, uv = test_uv_fix.arrays(a)
            nf, np_, nuv = test_uv_fix.arrays(b)
            self.assertEqual((f.tobytes(), p.tobytes()), (nf.tobytes(), np_.tobytes()))
            bad = np.abs(area(uv[f].astype(float))) <= 1e-14
            fixed = np.unique(f[bad])
            self.assertEqual(len(fixed), 109)
            keep = np.ones(len(uv), dtype=bool)
            keep[fixed] = False
            self.assertEqual(uv[keep].tobytes(), nuv[keep].tobytes())
            self.assertTrue((area(nuv[f[bad]].astype(float)) > 1e-14).all())
            old_tex, new_tex = a.image(0), b.image(0)
            size = old_tex.shape[1::-1]
            used = painted_mask(uv, f[~bad], size)
            gutter = cv2.dilate(used, np.ones((3, 3), dtype=np.uint8)).astype(bool)
            changed = np.any(old_tex != new_tex, axis=2)
            self.assertTrue(changed.any())
            self.assertFalse(changed[gutter].any(), 'valid faces or sampling gutter were repainted')
            near = painted_mask(nuv, f[bad], size)
            allowed = cv2.dilate(near, np.ones((31, 31), dtype=np.uint8)).astype(bool)
            self.assertFalse(changed[~allowed].any(), 'unrelated atlas area was repainted')
            self.assertEqual(hashlib.sha256(src.read_bytes()).hexdigest(), RAW_SHA)
            self.assertEqual(hashlib.sha256((PROD / 'paint.glb').read_bytes()).hexdigest(), RAW_SHA)

    def test_distinct_disks_can_share_a_vertex_without_splitting_or_folding(self):
        faces = np.array([[0, 1, 2], [0, 2, 3], [2, 4, 5], [2, 6, 7], [5, 8, 9]])
        (ids, q), = _charts(faces)
        self.assertEqual(sorted(ids), list(range(10)))
        index = dict(zip(ids, q))
        mapped = np.array([[index[v] for v in face] for face in faces])
        self.assertTrue((area(mapped) >= 1).all())
        for i, a in enumerate(mapped):
            for b in mapped[i + 1:]:
                overlap, _ = cv2.intersectConvexConvex(a.astype('float32'), b.astype('float32'))
                self.assertAlmostEqual(overlap, 0.0, places=5)

    def test_refuses_chart_cycles_and_inconsistent_winding(self):
        for faces, reason in [
            ([[0, 1, 2], [2, 3, 4], [4, 5, 0]], 'cyclic'),
            ([[0, 1, 2], [0, 1, 3]], 'folded'),
            ([[0, 1, 2], [1, 0, 3], [0, 1, 4]], 'nonmanifold'),
            ([[0, 1, 3], [1, 2, 3], [2, 0, 3]], 'boundary-only'),
        ]:
            with self.subTest(faces=faces):
                with self.assertRaisesRegex(ValueError, reason):
                    list(_charts(np.array(faces)))


if __name__ == '__main__':
    unittest.main()
