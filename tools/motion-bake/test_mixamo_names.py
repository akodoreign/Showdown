"""Run with python -B -m unittest discover -s tools/motion-bake -v."""
import hashlib
import json
from pathlib import Path
import struct
import unittest

from mixamo_names import resolve_joints


REPO = Path(__file__).resolve().parents[2]
REQUIRED = ('Hips', 'Head', 'LeftUpLeg', 'LeftLeg', 'LeftFoot', 'LeftToeBase',
            'RightUpLeg', 'RightLeg', 'RightFoot', 'RightToeBase')
ENDS = {'HeadTop_End', 'LeftToe_End', 'RightToe_End'}


def real_target():
    art = REPO / 'art/True3d'
    roster = json.loads((art / 'roster-receipt.json').read_bytes())['fighters']
    fighter = next(f for f in roster if f['id'] == 'natsuko')
    path = art / fighter['file']
    raw = path.read_bytes()
    magic, version, total, size, kind = struct.unpack_from('<4sIII4s', raw)
    assert (magic, version, total, kind) == (b'glTF', 2, len(raw), b'JSON')
    doc = json.loads(raw[20:20 + size])
    joints = doc['skins'][0]['joints']
    return path, fighter, raw, [doc['nodes'][i]['name'] for i in joints]


class NameResolution(unittest.TestCase):
    def test_target_order_maps_back_to_exported_labels(self):
        source = [*REQUIRED, 'LeftHandMiddle2']
        for prefix in ('', 'mixamorig:', 'mixamorig12:', 'mixamorig', 'mixamorig1'):
            with self.subTest(prefix=prefix):
                labels = [prefix + name for name in reversed(source)]
                sl, idx = resolve_joints(source, labels)
                self.assertEqual(list(idx), list(reversed(source)))
                for i, name in enumerate(source):
                    self.assertEqual(sl[name], i)
                    self.assertEqual(labels[idx[name]], prefix + name)

    def test_duplicate_names_cannot_silently_overwrite(self):
        for side in ('source', 'target'):
            for duplicate in ('Head', 'mixamorig:Head'):
                with self.subTest(side=side, duplicate=duplicate):
                    bad = [*REQUIRED, duplicate]
                    with self.assertRaisesRegex(ValueError, f'{side}.*Head'):
                        resolve_joints(bad, REQUIRED) if side == 'source' else resolve_joints(REQUIRED, bad)

    def test_unmapped_required_joint_identifies_side(self):
        for side in ('target', 'source'):
            bad = [*REQUIRED[:-1], 'unknown:RightToeBase']
            with self.subTest(side=side), self.assertRaisesRegex(ValueError, f'{side}.*RightToeBase'):
                resolve_joints(bad, REQUIRED) if side == 'source' else resolve_joints(REQUIRED, bad)

    def test_real_skin_matches_receipt_without_dropping_end_joints(self):
        _, fighter, raw, labels = real_target()
        self.assertEqual(hashlib.sha256(raw).hexdigest(), fighter['glb_sha256'])
        self.assertTrue(all(label.startswith('mixamorig:') for label in labels))
        source = [n.removeprefix('mixamorig:') for n in labels]
        sl, idx = resolve_joints([n for n in source if n not in ENDS], labels)
        self.assertEqual((len(sl), len(idx)), (62, 65))
        self.assertEqual(idx.keys() - sl.keys(), ENDS)
        self.assertEqual([labels[idx[n]] for n in source], labels)
