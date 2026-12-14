"""Read-only .991 gate for the installed fighters' four-influence GLB exports."""
import hashlib
import json
import struct

from smoke import ART, require


def rows(doc, data, index, kind, count):
    acc = doc['accessors'][index]
    formats = {'joints': {5121: '4B', 5123: '4H'}, 'weights': {5126: '4f', 5121: '4B', 5123: '4H'}}
    fmt = formats[kind].get(acc['componentType'])
    if fmt is None:
        raise ValueError(f'unsupported {kind} component type')
    require(acc['type'] == 'VEC4' and acc['count'] == count and 'sparse' not in acc,
            f'unsupported {kind} accessor {index}')
    normalized = kind == 'weights' and fmt != '4f'
    require(acc.get('normalized', False) == normalized, f'invalid {kind} normalization flag')
    unpack = struct.Struct('<' + fmt)
    view = doc['bufferViews'][acc['bufferView']]
    base, offset = view.get('byteOffset', 0), acc.get('byteOffset', 0)
    stride = view.get('byteStride', unpack.size)
    require(view['buffer'] == 0 and base >= 0 and offset >= 0 and stride >= unpack.size
            and offset + (count-1)*stride + unpack.size <= view['byteLength']
            and base + view['byteLength'] <= len(data), f'invalid {kind} buffer range')
    scale = (255 if fmt == '4B' else 65535) if normalized else 1
    return ((unpack.unpack_from(data, base + offset + i*stride), scale) for i in range(count))


def audit(doc, data):
    vertices = 0
    worst = 0.0
    for node in doc['nodes']:
        if 'skin' not in node:
            continue
        palette = len(doc['skins'][node['skin']]['joints'])
        for prim in doc['meshes'][node['mesh']]['primitives']:
            a = prim['attributes']
            require({k for k in a if k.startswith(('JOINTS_', 'WEIGHTS_'))} == {'JOINTS_0', 'WEIGHTS_0'},
                    'expected exactly one influence set')
            count = doc['accessors'][a['POSITION']]['count']
            require(count > 0, 'empty skinned primitive')
            joints = rows(doc, data, a['JOINTS_0'], 'joints', count)
            weights = rows(doc, data, a['WEIGHTS_0'], 'weights', count)
            for i, ((j, _), (w, scale)) in enumerate(zip(joints, weights)):
                require(max(j) < palette, f'vertex {i}: joint outside skin palette')
                require(all(0 <= v <= scale for v in w), f'vertex {i}: invalid weight')
                error = abs(sum(w)/scale - 1)
                require(error <= (1e-5 if scale == 1 else 0), f'vertex {i}: weights not normalized')
                worst = max(worst, error)
            vertices += count
    require(vertices > 0, 'no skinned vertices')
    return vertices, worst


def inspect(row):
    raw = (ART / row['file']).read_bytes()
    require(hashlib.sha256(raw).hexdigest() == row['glb_sha256'], 'receipt hash mismatch')
    magic, version, length, size, kind = struct.unpack_from('<4sIII4s', raw)
    require((magic, version, length, kind) == (b'glTF', 2, len(raw), b'JSON'), 'bad GLB header')
    end = 20 + size
    doc = json.loads(raw[20:end]); size, kind = struct.unpack_from('<I4s', raw, end)
    require(kind == b'BIN\0' and end+8+size == len(raw), 'bad GLB BIN chunk')
    return audit(doc, memoryview(raw)[end+8:])


if __name__ == '__main__':
    for row in json.loads((ART / 'roster-receipt.json').read_bytes())['fighters']:
        try:
            count, error = inspect(row)
        except (ValueError, KeyError, IndexError, struct.error) as exc:
            raise SystemExit(f"{row['id']}: {exc}") from exc
        print(f"{row['id']} {count} vertices max_sum_error={error:.9g}")
