"""Static GLB intake adapted from Natsuko/Review28/verify_glb.py.

Reads only the exact passed bytes, never follows external resource URIs.
Unsupported geometry/material paths fail closed rather than silently falling back.
"""
import base64
import io
import json
import struct

import numpy as np
from PIL import Image, ImageFile


def need(ok, why):
    if not ok:
        raise ValueError(why)


def integer(n, minimum=0):
    need(type(n) is int and n >= minimum, f'expected integer >= {minimum}, got {n!r}')
    return n


def item(sequence, index):
    need(integer(index) < len(sequence), f'reference {index} out of bounds')
    return sequence[index]


def vector(value, width):
    a = np.asarray(value, dtype=float)
    need(a.shape == (width,) and np.isfinite(a).all(), 'invalid transform or material vector')
    return a


def matrix(node):
    if 'matrix' in node:
        need(not any(k in node for k in ('translation', 'scale', 'rotation')), 'matrix plus TRS')
        m = vector(node['matrix'], 16).reshape(4, 4).T
        need(np.array_equal(m[3], [0, 0, 0, 1]), 'non-affine matrix')
        return m
    x, y, z, w = vector(node.get('rotation', [0, 0, 0, 1]), 4)
    need(abs(x*x + y*y + z*z + w*w - 1) < 1e-4, 'invalid quaternion')
    m = np.eye(4)
    m[:3, :3] = np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ]) * vector(node.get('scale', [1]*3), 3)
    m[:3, 3] = vector(node.get('translation', [0]*3), 3)
    return m


def strict_object(pairs):
    obj = dict(pairs)
    need(len(pairs) == len(obj), 'duplicate GLB JSON key')
    return obj


def reject_constant(value):
    raise ValueError(f'invalid GLB JSON number: {value}')


class Asset:
    def __init__(self, raw):
        header = struct.unpack_from('<4sII', raw)
        need(header == (b'glTF', 2, len(raw)), 'invalid GLB header/version/length')
        chunks = []
        offset = 12
        while offset < len(raw):
            size, kind = struct.unpack_from('<I4s', raw, offset)
            offset += 8
            need(size % 4 == 0 and offset + size <= len(raw), 'invalid GLB chunk length')
            chunks.append((kind, memoryview(raw)[offset:offset+size]))
            offset += size
        need([kind for kind, _ in chunks] == [b'JSON', b'BIN\0'], 'expected JSON and BIN chunks')
        self.doc = d = json.loads(bytes(chunks[0][1]).decode('utf-8'),
                                  object_pairs_hook=strict_object, parse_constant=reject_constant)
        need(d['asset']['version'] == '2.0', 'not glTF 2.0')
        need(len(d['buffers']) == 1 and 'uri' not in d['buffers'][0], 'expected one internal buffer')
        length = integer(d['buffers'][0]['byteLength'], 1)
        need(0 <= len(chunks[1][1]) - length <= 3, 'invalid buffer length')
        self.bin = chunks[1][1][:length]
        self.images, self.materials = {}, {}
        need(not (set(d.get('extensionsRequired', [])) - {'KHR_materials_unlit'}),
             'unsupported required extension')
        need(not d.get('animations'), 'animated assets unsupported')

    def view(self, index):
        v = item(self.doc['bufferViews'], index)
        offset, size = integer(v.get('byteOffset', 0)), integer(v['byteLength'], 1)
        need(integer(v['buffer']) == 0 and offset + size <= len(self.bin) and not v.get('extensions'),
             'invalid or compressed bufferView')
        return self.bin[offset:offset+size], v

    def array(self, index, kind):
        a = item(self.doc['accessors'], index)
        need('sparse' not in a and not a.get('extensions'), 'unsupported accessor')
        typ, dim = {'position': ('VEC3', 3), 'uv': ('VEC2', 2), 'index': ('SCALAR', 1)}[kind]
        c, norm = integer(a['componentType']), a.get('normalized', False)
        allowed = {'position': {(5126, False)}, 'index': {(5121, False), (5123, False), (5125, False)},
                   'uv': {(5126, False), (5121, True), (5123, True)}}[kind]
        need(a['type'] == typ and type(norm) is bool and (c, norm) in allowed,
             f'invalid {kind} accessor encoding')
        buf, v = self.view(a['bufferView'])
        dt = np.dtype({5126: '<f4', 5121: 'u1', 5123: '<u2', 5125: '<u4'}[c])
        width = dt.itemsize * dim
        stride = integer(v.get('byteStride', width), width)
        offset, count = integer(a.get('byteOffset', 0)), integer(a['count'], 1)
        need('byteStride' not in v or (kind != 'index' and stride % 4 == 0 and stride <= 252),
             'invalid accessor stride')
        need((count-1)*stride + offset + width <= len(buf) and offset % dt.itemsize == 0
             and (v.get('byteOffset', 0) + offset) % dt.itemsize == 0,
             'accessor exceeds or misaligns bufferView')
        arr = np.ndarray((count, dim), dt, buf, offset, (stride, dt.itemsize))
        need(np.isfinite(arr).all(), f'nonfinite {kind} values')
        return arr.astype(float) / np.iinfo(dt).max if norm else arr

    def image(self, index):
        if index not in self.images:
            im = item(self.doc['images'], index)
            mime = im.get('mimeType')
            if 'uri' in im:
                prefix, _, body = im['uri'].partition(',')
                need('bufferView' not in im and prefix in ('data:image/png;base64', 'data:image/jpeg;base64'),
                     'external/unsupported image URI; not opened')
                declared = prefix[5:-7]
                need(mime in (None, declared), 'data URI MIME mismatch')
                mime, data = declared, base64.b64decode(body, validate=True)
            else:
                data, _ = self.view(im['bufferView'])
            need(not ImageFile.LOAD_TRUNCATED_IMAGES, 'Pillow truncated image loading must be disabled')
            with Image.open(io.BytesIO(data)) as pic:
                need({'PNG': 'image/png', 'JPEG': 'image/jpeg'}.get(pic.format) == mime and mime is not None,
                     'image format/MIME mismatch')
                need(not getattr(pic, 'is_animated', False), 'animated texture unsupported')
                pic.verify()
            with Image.open(io.BytesIO(data)) as pic:
                self.images[index] = np.asarray(pic.convert('RGBA'))
        return self.images[index]

    def material(self, index):
        if index not in self.materials:
            m = item(self.doc['materials'], index)
            pbr = m.get('pbrMetallicRoughness', {})
            maps, paint = {}, None
            alpha = m.get('alphaMode', 'OPAQUE')
            need(not (set(m.get('extensions', {})) - {'KHR_materials_unlit'}), 'material extension unsupported')
            need(alpha in ('MASK', 'OPAQUE'), 'unsupported alpha mode')
            for key in ('baseColorTexture', 'metallicRoughnessTexture', 'normalTexture',
                        'occlusionTexture', 'emissiveTexture'):
                ref = (pbr if key in ('baseColorTexture', 'metallicRoughnessTexture') else m).get(key)
                if ref is None:
                    continue
                need(not ref.get('extensions'), 'texture transform/extension unsupported')
                t = item(self.doc['textures'], ref['index'])
                need('source' in t and not t.get('extensions'), 'missing or unsupported texture source')
                image = self.image(t['source'])
                h, w = image.shape[:2]
                uv = 'TEXCOORD_' + str(integer(ref.get('texCoord', 0)))
                maps[key] = dict(texture=ref['index'], image=t['source'], size=[w, h], embedded=True, uv=uv)
                if key == 'baseColorTexture':
                    sampler = item(self.doc['samplers'], t['sampler']) if 'sampler' in t else {}
                    modes = tuple(sampler.get(k, 10497) for k in ('wrapS', 'wrapT'))
                    need(all(x in (10497, 33071, 33648) for x in modes), 'unsupported sampler wrap')
                    factor = vector(pbr.get('baseColorFactor', [1]*4), 4)
                    need(((factor >= 0) & (factor <= 1)).all(), 'invalid base color factor')
                    cutoff = float(m.get('alphaCutoff', .5)) if alpha == 'MASK' else 0.
                    need(0 <= cutoff <= 1, 'invalid alpha cutoff')
                    paint = image, factor, modes, cutoff
            need(paint is not None, f'material {index} has no bound baseColorTexture')
            self.materials[index] = dict(index=index, name=m.get('name', ''), maps=maps), paint
        return self.materials[index]

    def inspect(self, report):
        d = self.doc
        scene = item(d['scenes'], d.get('scene', 0))
        stack = [(n, np.eye(4)) for n in reversed(scene['nodes'])]
        seen, packets, mins, maxs = set(), [], [], []
        for required in ('nodes', 'meshes'):
            need(isinstance(d[required], list), f'{required} must be an array')
        while stack:
            n, parent = stack.pop()
            node = item(d['nodes'], n)
            need(n not in seen, 'repeated node in scene tree')
            seen.add(n)
            need('skin' not in node and not node.get('extensions'), 'skinning/node extension unsupported')
            world = parent @ matrix(node)
            stack.extend((c, world) for c in reversed(node.get('children', [])))
            if 'mesh' not in node:
                continue
            mesh = item(d['meshes'], node['mesh'])
            need(bool(mesh['primitives']) and not mesh.get('extensions'), 'empty or extended mesh')
            for j, p in enumerate(mesh['primitives']):
                label = f'node {n} mesh {node["mesh"]} primitive {j}'
                need(p.get('mode', 4) == 4 and not p.get('targets') and not p.get('extensions'),
                     f'{label}: only static uncompressed TRIANGLES supported')
                att = p['attributes']
                need('COLOR_0' not in att, 'vertex color unsupported')
                pos = self.array(att['POSITION'], 'position') @ world[:3, :3].T + world[:3, 3]
                need(np.isfinite(pos).all(), 'nonfinite world positions')
                idx = self.array(p['indices'], 'index').ravel() if 'indices' in p else np.arange(len(pos))
                need(len(idx) % 3 == 0 and idx.max() < len(pos), 'invalid triangle indices/count')
                tri = idx.reshape(-1, 3)
                xyz = pos[tri]
                mins.append(xyz.min(axis=(0, 1)))
                maxs.append(xyz.max(axis=(0, 1)))
                area = np.cross(xyz[:, 1] - xyz[:, 0], xyz[:, 2] - xyz[:, 0])
                need(np.isfinite(area).all(), 'nonfinite triangle areas')
                live = (area != 0).any(1)
                degenerate = int((~live).sum())
                report['triangles'] += len(tri)
                report['surface_triangles'] += int(live.sum())
                if degenerate:
                    report['issues'].append(f'{label}: {degenerate} degenerate geometry triangles')
                mat, paint = self.material(p['material'])
                uvinfo, sets = {}, {}
                for name in sorted({t['uv'] for t in mat['maps'].values()}):
                    need(name in att, f'{label}: missing bound {name}')
                    uv = sets[name] = self.array(att[name], 'uv')
                    need(len(uv) == len(pos), 'UV/position counts differ')
                    st = uv[tri].astype(float)
                    du, dv = st[:, 1]-st[:, 0], st[:, 2]-st[:, 0]
                    collapsed = int(np.count_nonzero(live & (abs(du[:, 0]*dv[:, 1] - du[:, 1]*dv[:, 0]) <= 1e-14)))
                    uvinfo[name] = dict(min=st.min(axis=(0, 1)).tolist(), max=st.max(axis=(0, 1)).tolist(),
                                        collapsed_triangles=collapsed,
                                        outside_unit_corners=int(((st < 0) | (st > 1)).any(2).sum()))
                    if collapsed:
                        report['issues'].append(f'{label}: {collapsed} surface triangles with collapsed {name}')
                report['primitives'].append(dict(node=n, mesh=node['mesh'], primitive=j, triangles=len(tri),
                                                 material=p['material'], degenerate_triangles=degenerate, uv=uvinfo))
                packets.append((pos, tri, sets[mat['maps']['baseColorTexture']['uv']], paint, live))
        need(packets, 'active scene has no primitives')
        lo, hi = np.min(mins, axis=0), np.max(maxs, axis=0)
        span = hi - lo
        report['materials'] = [v[0] for _, v in sorted(self.materials.items())]
        need(np.isfinite(span).all() and (span > 0).all(), 'empty or planar shape, expected a volumetric body')
        report['shape'] = dict(min_xyz=lo.tolist(), max_xyz=hi.tolist(), extents_xyz=span.tolist())
        return packets, (lo, hi)
