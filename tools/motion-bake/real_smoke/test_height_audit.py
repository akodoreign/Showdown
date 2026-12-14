import struct
import unittest

from height_audit import check


class ExportHeight(unittest.TestCase):
    def setUp(self):
        self.data = struct.pack('<I3fI3f', 99, 0, -0.25, 0, 99, 1, 0.75, 0)
        self.doc: dict = {'nodes': [{'scale': [2, 2, 2], 'translation': [0, 8, 0], 'children': [1]},
                              {'name': 'Body_Base', 'mesh': 0, 'skin': 0}],
                    'scenes': [{'nodes': [0]}], 'meshes': [{'primitives': [{'attributes': {'POSITION': 0}}]}],
                    'accessors': [{'bufferView': 0, 'type': 'VEC3', 'componentType': 5126, 'count': 2,
                                   'byteOffset': 4, 'min': [0, 0, 0], 'max': [100, 100, 100]}],
                    'bufferViews': [{'buffer': 0, 'byteLength': 32, 'byteStride': 16}],
                    'buffers': [{'byteLength': 32}]}
        self.receipt = {'mesh': 'Body_Base', 'height_m': 2, 'runtime_height_m': 1.7, 'up': '+Y'}

    def test_measures_transformed_vertices_not_declared_bounds(self):
        self.assertEqual(check(self.doc, self.data, self.receipt), (2, 0))

    def test_common_centimetre_scale_is_not_cancelled(self):
        self.doc['nodes'][0]['scale'] = [200]*3
        with self.assertRaisesRegex(ValueError, 'export height 200'):
            check(self.doc, self.data, self.receipt)

    def test_rejects_position_in_padding(self):
        self.doc['buffers'][0]['byteLength'] -= 1
        with self.assertRaisesRegex(ValueError, 'POSITION range'):
            check(self.doc, self.data, self.receipt)
