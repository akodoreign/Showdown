import struct
import unittest
from typing import Any

from verify import inverse_binds


class InverseBindAccess(unittest.TestCase):
    def setUp(self):
        self.doc: dict[str, list[dict[str, Any]]] = {'buffers': [{'byteLength': 80}],
                    'bufferViews': [{'buffer': 0, 'byteOffset': 4, 'byteLength': 72}],
                    'accessors': [{'bufferView': 0, 'type': 'MAT4', 'count': 1,
                                   'componentType': 5126, 'byteOffset': 8}]}
        self.raw = bytes(20) + struct.pack('<I4s', 80, b'BIN\0') + bytes(12) + struct.pack('<16f', *range(16)) + bytes(4)

    def decode(self):
        return inverse_binds(self.raw, 0, self.doc, 0, 1)

    def test_both_offsets_and_column_major(self):
        self.assertEqual(self.decode()[0, 0].tolist(), [0, 4, 8, 12])

    def test_matrix_cannot_borrow_bytes_from_next_view(self):
        self.doc['bufferViews'][0]['byteLength'] -= 4
        with self.assertRaisesRegex(ValueError, 'range'):
            self.decode()

    def test_view_cannot_borrow_bin_padding(self):
        self.doc['buffers'][0]['byteLength'] = 75
        with self.assertRaisesRegex(ValueError, 'range'):
            self.decode()

    def test_external_view_is_not_local_data(self):
        self.doc['buffers'][0]['uri'] = 'other.bin'
        with self.assertRaisesRegex(ValueError, 'embedded'):
            self.decode()

    def test_nan_rejected_before_inversion(self):
        self.raw = self.raw[:40] + struct.pack('<f', float('nan')) + self.raw[44:]
        with self.assertRaisesRegex(ValueError, 'non-finite'):
            self.decode()
