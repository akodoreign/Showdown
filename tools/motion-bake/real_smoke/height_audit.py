"""Measure the active rest mesh in scene metres, not runtime fighter height."""
import hashlib
import json
import struct

import numpy as np

from rest_audit import local_matrix
from smoke import ART, read, require


def positions(doc, data, index):
    acc = doc['accessors'][index]
    require(acc['type'] == 'VEC3' and acc['componentType'] == 5126 and 'sparse' not in acc,
            'expected dense float POSITION')
    view = doc['bufferViews'][acc['bufferView']]
    base, off = view.get('byteOffset', 0), acc.get('byteOffset', 0)
    stride, count = view.get('byteStride', 12), acc['count']
    require(view['buffer'] == 0 and count > 0 and min(base, off) >= 0 and stride >= 12
            and off + (count-1)*stride + 12 <= view['byteLength']
            and base + view['byteLength'] <= doc['buffers'][0]['byteLength'] <= len(data),
            'invalid POSITION range')
    pts = np.ndarray((count, 3), dtype='<f4', buffer=data, offset=base+off, strides=(stride, 4))
    require(np.isfinite(pts).all(), 'non-finite POSITION')
    return pts


def check(doc, data, receipt):
    ranges, seen = [], set()

    def visit(i, parent):
        require(type(i) is int and 0 <= i < len(doc['nodes']) and i not in seen, 'invalid scene node')
        seen.add(i)
        node = doc['nodes'][i]
        world = parent @ local_matrix(node)
        if 'skin' in node and node.get('name') == receipt['mesh']:
            for prim in doc['meshes'][node['mesh']]['primitives']:
                pts = positions(doc, data, prim['attributes']['POSITION'])
                y = pts @ world[1, :3] + world[1, 3]
                ranges.append((y.min(), y.max()))
        for child in node.get('children', []):
            visit(child, world)

    require(receipt['up'] == '+Y', 'expected +Y up')
    for root in doc['scenes'][doc.get('scene', 0)]['nodes']:
        visit(root, np.eye(4))
    require(ranges, 'no active receipt mesh')
    height = max(r[1] for r in ranges) - min(r[0] for r in ranges)
    expected = receipt['height_m']
    require(expected > 0 and abs(height-expected) <= 1e-4,
            f'export height {height:.8f} m, receipt {expected:.8f} m')
    return height, abs(height-expected)


def inspect(row):
    path = ART / row['file']
    receipt = read(path.parent / 'mesh-receipt.json')
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == row['glb_sha256'] == receipt['glb_sha256'], 'receipt mismatch')
    magic, version, total, size, kind = struct.unpack_from('<4sIII4s', raw)
    require((magic, version, total, kind) == (b'glTF', 2, len(raw), b'JSON'), 'bad GLB header')
    end = 20 + size
    doc = json.loads(raw[20:end]); size, kind = struct.unpack_from('<I4s', raw, end)
    require(kind == b'BIN\0' and end+8+size == len(raw), 'bad BIN chunk')
    return check(doc, memoryview(raw)[end+8:], receipt)


if __name__ == '__main__':
    for row in read(ART / 'roster-receipt.json')['fighters']:
        height, error = inspect(row)
        print(f"{row['id']}: {height:.8f} m, error {error:.9g} m")
