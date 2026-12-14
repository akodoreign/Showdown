import struct
import unittest

from weight_audit import audit


def fixture():
    data = bytearray(struct.pack('<4x4B4f4B4f', 0, 1, 0, 0, .25, .75, 0, 0,
                                 1, 0, 0, 0, 1, 0, 0, 0))
    attrs = dict(POSITION=0, JOINTS_0=1, WEIGHTS_0=2)
    doc = dict(nodes=[dict(mesh=0, skin=0)], skins=[dict(joints=[2, 5])],
               meshes=[dict(primitives=[dict(attributes=attrs)])],
               bufferViews=[dict(buffer=0, byteOffset=4, byteStride=20, byteLength=40)],
               accessors=[dict(count=2), dict(bufferView=0, byteOffset=0, componentType=5121, count=2, type='VEC4'),
                          dict(bufferView=0, byteOffset=4, componentType=5126, count=2, type='VEC4')])
    return doc, data


class WeightAuditTests(unittest.TestCase):
    def test_interleaved_second_vertex(self):
        doc, data = fixture()
        self.assertEqual(audit(doc, data), (2, 0))
        data[24] = 2
        with self.assertRaisesRegex(ValueError, 'vertex 1: joint outside'):
            audit(doc, data)

    def test_invalid_weight_values_and_sum(self):
        for value, error in [(float('nan'), 'invalid weight'), (-.1, 'invalid weight'), (.5, 'not normalized')]:
            with self.subTest(value=value):
                doc, data = fixture()
                struct.pack_into('<f', data, 28, value)
                with self.assertRaisesRegex(ValueError, 'vertex 1: .*' + error):
                    audit(doc, data)

    def test_integer_weight_normalization(self):
        doc, data = fixture()
        doc['accessors'][2].update(componentType=5121, normalized=True)
        for offset in (8, 28):
            data[offset:offset+4] = bytes([128, 127, 0, 0])
        self.assertEqual(audit(doc, data), (2, 0))
        data[29] = 126
        with self.assertRaisesRegex(ValueError, 'vertex 1: weights not normalized'):
            audit(doc, data)

    def test_view_boundary(self):
        doc, data = fixture()
        doc['bufferViews'][0]['byteLength'] -= 1
        with self.assertRaisesRegex(ValueError, 'weights buffer range'):
            audit(doc, data)
