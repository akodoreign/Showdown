"""CPU-only UV repair regression. Uses a generated mesh with isolated UV islands."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
from qa_fixture import surface
import struct
import tempfile
import unittest

import cv2
import numpy as np
from PIL import Image

from qa_assets.glb import Asset
from qa_worker import check

ROOT = Path(__file__).resolve().parent
SCRATCH = Path.home() / 'AppData/Local/hermes/cache/scratch'



def arrays(a):
    prim = a.doc['meshes'][0]['primitives'][0]
    att = prim['attributes']
    return (a.array(prim['indices'], 'index').reshape(-1, 3),
            a.array(att['POSITION'], 'position'), a.array(att['TEXCOORD_0'], 'uv'))


class RepairTest(unittest.TestCase):
    def setUp(self):
        SCRATCH.mkdir(parents=True, exist_ok=True)
        tmp = tempfile.TemporaryDirectory(prefix='uv-fix-test-', dir=SCRATCH)
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)

    def fixture(self, case='normal'):
        # Deliberately unlike the real bake: image first, strided UV at an
        # accessor offset, uint16 indices, non-square PNG, non-sentinel point.
        xyz = np.array([[0,0,0],[1,0,0],[0,1,0],[0,0,0],[1,0,0],[0,0,1]], '<f4')
        st = np.array([[.3,.3]]*3 + [[.7,.7],[.85,.7],[.7,.9]], '<f4')
        idx = np.array([0,1,2,3,4,5], '<u2')
        if case == 'clean': st[:3] = st[3:]
        if case == 'shared': idx[3] = 0
        if case == 'no-donor': xyz[:3] += 5
        if case == 'collinear': st[:3] = [[0,0],[.25,.25],[.5,.5]]
        depth = np.uint16 if case == '16-bit' else np.uint8
        pixels = np.arange(96*128*3).reshape(96,128,3).astype(depth)
        if case == 'no-space': pixels = pixels[:16,:16]
        ok, png = cv2.imencode('.png', pixels); self.assertTrue(ok)
        rows = np.full((len(st),3), 17, '<f4'); rows[:,1:] = st
        data = bytearray(); views = []
        for blob in (png.tobytes(), rows.tobytes(), idx.tobytes(), xyz.tobytes()):
            data.extend(b'\0'*(-len(data)%4)); views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(blob))); data.extend(blob)
        views[1]['byteStride'] = 12
        d = dict(asset={'version':'2.0'}, scene=0, scenes=[{'nodes':[0]}], nodes=[{'mesh':0}],
                 meshes=[{'primitives':[dict(attributes={'POSITION':1,'TEXCOORD_0':0},indices=2,material=0)]}],
                 accessors=[dict(bufferView=1,byteOffset=4,componentType=5126,count=6,type='VEC2'),
                            dict(bufferView=3,componentType=5126,count=6,type='VEC3'),
                            dict(bufferView=2,componentType=5123,count=6,type='SCALAR')],
                 buffers=[{'byteLength':len(data)}], bufferViews=views, images=[dict(bufferView=0,mimeType='image/png')],
                 textures=[{'source':0}], materials=[{'pbrMetallicRoughness':{'baseColorTexture':{'index':0}}}])
        j = json.dumps(d).encode(); j += b' '*(-len(j)%4)
        src = self.tmp/'raw.glb'; src.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(data)+len(j),len(j),b'JSON') + j + struct.pack('<I4s',len(data),b'BIN\0') + data)
        return src

    def test_preserves_full_depth_by_refusing_16bit_atlas(self):
        from uv_fix import repair
        src = self.fixture('16-bit'); dst = self.tmp/'candidate.glb'
        dst.write_bytes(b'prior candidate')
        with self.assertRaisesRegex(ValueError, '8-bit'):
            repair(src, dst)
        self.assertEqual(dst.read_bytes(), b'prior candidate')

    def test_refuses_clean_and_unsafe_mappings_without_publication(self):
        from uv_fix import repair
        for case, match in [('clean','no collapsed'), ('shared','shares vertices'), ('no-donor','donor'),
                            ('collinear','point-collapsed'), ('no-space','unused atlas')]:
            with self.subTest(case=case):
                src = self.fixture(case); original = src.read_bytes(); dst = self.tmp/'candidate.glb'
                with self.assertRaisesRegex(ValueError, match):
                    repair(src,dst)
                self.assertFalse(dst.exists()); self.assertEqual(src.read_bytes(),original)

    def test_rejects_source_aliases(self):
        from uv_fix import repair
        src = self.fixture(); original = src.read_bytes(); alias = self.tmp/'alias.glb'; os.link(src,alias)
        for dst in (src, alias):
            with self.assertRaisesRegex(ValueError, 'alias'):
                repair(src,dst)
        self.assertEqual(src.read_bytes(),original)

    def test_strided_uvs_and_reordered_views(self):
        from uv_fix import repair
        src = self.fixture(); dst = self.tmp/'candidate.glb'; report = repair(src,dst)
        self.assertEqual(report['collapsed_triangles'],1)
        a,b = Asset(src.read_bytes()),Asset(dst.read_bytes()); f,p,u = arrays(a); nf,np_,nu = arrays(b)
        self.assertEqual((nf.tobytes(),np_.tobytes(),nu[3:].tobytes()),(f.tobytes(),p.tobytes(),u[3:].tobytes()))
        self.assertFalse(np.array_equal(nu[:3],u[:3]))
        for asset in (a,b):
            self.assertTrue((np.frombuffer(asset.view(1)[0],'<f4')[::3] == 17).all())

    def test_isolated_exact_geometry_old_uvs_and_texels(self):
        raw = surface(36)
        raw_sha = hashlib.sha256(raw).hexdigest()
        job = dict(fighter='fixture', seed=1, item=1, version=1)
        before, after = self.tmp/'before', self.tmp/'after'
        before.mkdir(); after.mkdir()
        src, dst = before/'paint.glb', after/'paint.glb'
        src.write_bytes(raw)
        old = check(job, before)
        self.assertEqual(old['issues'], ['node 0 mesh 0 primitive 0: 36 surface triangles with collapsed TEXCOORD_0'])
        self.assertIsNotNone(importlib.util.find_spec('uv_fix'), 'missing reusable UV repair')
        from uv_fix import repair
        repair(src, dst)
        new = check(job, after)
        self.assertEqual(new['status'], 'pass', new['issues'])
        self.assertEqual(new['views'], old['views'])
        self.assertEqual(new['connectivity'], old['connectivity'])
        for folder in (before, after):
            with Image.open(folder/'preview.png') as im:
                im.verify()
        self.assertEqual(hashlib.sha256(src.read_bytes()).hexdigest(), raw_sha)
        a, b = Asset(src.read_bytes()), Asset(dst.read_bytes())
        f, p, uv = arrays(a)
        nf, np_, nuv = arrays(b)
        self.assertEqual(f.tobytes(), nf.tobytes())
        self.assertEqual(p.tobytes(), np_.tobytes())
        bad = (uv[f] == [0, 1]).all(axis=(1, 2))
        fixed = np.unique(f[bad]); keep = np.ones(len(uv), bool); keep[fixed] = False
        self.assertEqual(uv[keep].tobytes(), nuv[keep].tobytes())
        old_tex, new_tex = a.image(0), b.image(0)
        h, w = old_tex.shape[:2]; used = np.zeros((h, w), np.uint8)
        xy = np.rint(uv * [w, h] - .5).astype('int32')
        for tri in f[~bad]:
            cv2.fillConvexPoly(used, xy[tri], 1)
        used = cv2.dilate(used, np.ones((3, 3), np.uint8)).astype(bool)
        changed = np.any(old_tex != new_tex, axis=2)
        self.assertTrue(changed.any())
        self.assertFalse(changed[used].any(), 'original faces or their sampling gutter were repainted')
        # The fixture's faulty faces are away from the seam: each corner has
        # one healthy UV at the same position. Read its RGB from the raw atlas.
        donor_xy = {tuple(p[i]): xy[i] for i in np.unique(f[~bad])}
        donor_colors = set()
        near_fix = np.zeros((h,w), np.uint8)
        xy = np.rint(nuv * [w,h] - .5).astype('int32')
        self.assertEqual(np.count_nonzero(bad), 36)
        for face in np.flatnonzero(bad):
            tri = f[face]
            donors = [donor_xy[tuple(p[i])] for i in tri]
            colors = {tuple(old_tex[y, x, :3]) for x, y in donors}
            self.assertEqual(len(colors), 1, f'face {face} needs uniform source donors')
            expected = colors.pop()
            donor_colors.add(expected)

            # Check every covered texel, regardless of where repair placed it.
            points = xy[tri]
            x, y, width, height = cv2.boundingRect(points)
            island = np.zeros((height, width), np.uint8)
            cv2.fillConvexPoly(island, points - (x, y), 1)
            actual = new_tex[y:y+height, x:x+width, :3][island != 0]
            self.assertTrue((actual == expected).all(),
                            f'face {face}: repaired island does not match source RGB {expected}')
            near_fix[y:y+height, x:x+width] |= island
        self.assertGreaterEqual(len(donor_colors), 2, 'isolated fixture needs distinct donor colors')
        allowed = cv2.dilate(near_fix, np.ones((31,31), np.uint8)).astype(bool)
        self.assertFalse(changed[~allowed].any(), 'unrelated atlas texels were repainted')


if __name__ == '__main__':
    unittest.main()
