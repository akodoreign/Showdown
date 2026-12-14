"""Read a target skin's dense float MAT4 palette without crossing GLB ranges."""
import struct

import numpy as np


def inverse_binds(raw, json_size, doc, skin):
    def indexed(table, index):
        if type(index) is not int or not 0 <= index < len(table):
            raise ValueError('invalid inverse bind index')
        return table[index]

    count = len(skin['joints'])
    acc = indexed(doc['accessors'], skin['inverseBindMatrices'])
    view = indexed(doc['bufferViews'], acc['bufferView'])
    if (not count or acc['type'] != 'MAT4' or acc['componentType'] != 5126
            or acc['count'] != count or 'sparse' in acc or acc.get('normalized')
            or view.get('byteStride', 64) != 64):
        raise ValueError('expected one dense float MAT4 per target joint')
    header = 20 + json_size
    if header + 8 > len(raw):
        raise ValueError('missing target BIN chunk')
    length, kind = struct.unpack_from('<I4s', raw, header)
    buf = indexed(doc['buffers'], view['buffer'])
    if kind != b'BIN\0' or view['buffer'] != 0 or 'uri' in buf:
        raise ValueError('expected inverse binds in embedded buffer')
    base, span, offset, limit = (view.get('byteOffset', 0), view['byteLength'],
                                 acc.get('byteOffset', 0), buf['byteLength'])
    if (not all(type(x) is int and x >= 0 for x in (base, span, offset, limit))
            or base % 4 or offset % 4 or offset + count * 64 > span
            or base + span > limit or limit > length or header + 8 + length > len(raw)):
        raise ValueError('invalid target inverse bind range')
    matrices = np.frombuffer(raw, '<f4', count=count * 16, offset=header + 8 + base + offset)
    if not np.isfinite(matrices).all():
        raise ValueError('non-finite target inverse binds')
    return matrices.reshape(count, 4, 4).transpose(0, 2, 1)
