"""Test-only closed GLB with a seam, a 4K atlas and controlled UV faults."""
from functools import lru_cache
import io
import json
import struct

import numpy as np
from PIL import Image


@lru_cache(maxsize=3)
def surface(collapsed=0):
    if collapsed not in (0, 36, 40):
        raise ValueError('unknown UV fixture')
    # 200 interior rings, duplicated longitude seam and caps. Welded: 40002.
    v, u = np.mgrid[0:202, 0:201]
    theta, phi = u * (2 * np.pi / 200), v * (np.pi / 201)
    radius = np.sin(phi)
    xyz = np.stack((radius * np.sin(theta), np.cos(phi), radius * np.cos(theta)), axis=-1)
    xyz[:, -1] = xyz[:, 0]
    xyz[0] = [0, 1, 0]
    xyz[-1] = [0, -1, 0]
    xyz = xyz.reshape(-1, 3)
    uv = np.stack((.2 + .6 * u / 200, .2 + .6 * v / 201), axis=-1).reshape(-1, 2)
    a = np.arange(len(xyz)).reshape(u.shape)[:-1, :-1].ravel()
    b, c, d = a + 1, a + 201, a + 202
    faces = np.concatenate((np.column_stack((a, c, b))[200:],
                            np.column_stack((b, c, d))[:-200]))
    # 36 isolated faults, or 28 singles + five edge pairs + one point pair.
    # Separate each bad chart from healthy UV indices, retaining exact positions.
    extra = []
    for i in range(34 if collapsed == 40 else collapsed):
        cell = 200 * (60 + i) + 80
        if collapsed == 36 and i % 2:
            cell += 40  # Alternate isolated faces across the atlas midpoint.
        group = [cell - 200]
        if collapsed == 40 and i < 6:
            group.append(40000 + cell if i < 5 else cell - 199)
        ids, remap = np.unique(faces[group], return_inverse=True)
        faces[group] = len(xyz) + len(extra) + remap.reshape(-1, 3)
        extra.extend(ids)
    if extra:
        xyz = np.vstack((xyz, xyz[extra]))
        uv = np.vstack((uv, np.tile([0, 1], (len(extra), 1))))

    # Uniform donor color on each side; leave the empty gutters untouched.
    image = Image.new('RGB', (4096, 4096), (17, 28, 42))
    image.paste((180, 120, 70), (800, 800, 3300, 3300))
    if collapsed == 36:
        image.paste((45, 160, 205), (2048, 800, 3300, 3300))

    # Match the color sampled by collapsed UVs before repair.
    for x in (0, 4095):
        for y in (0, 4095):
            image.putpixel((x, y), (180, 120, 70))
    png = io.BytesIO()
    image.save(png, 'PNG')
    data = bytearray()
    views = []
    accessors: list[dict[str, object]] = []
    for values, dtype, kind, component in ((xyz, '<f4', 'VEC3', 5126),
                                            (uv, '<f4', 'VEC2', 5126),
                                            (faces.ravel(), '<u4', 'SCALAR', 5125)):
        blob = values.astype(dtype).tobytes()
        accessors.append(dict(bufferView=len(views), componentType=component,
                              count=len(values), type=kind))
        views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(blob)))
        data.extend(blob)
    positions = xyz.astype('<f4')
    accessors[0].update(min=positions.min(axis=0).tolist(), max=positions.max(axis=0).tolist())
    views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(png.getvalue())))
    data.extend(png.getvalue())
    prim = dict(attributes={'POSITION': 0, 'TEXCOORD_0': 1}, indices=2, material=0)
    doc = dict(asset={'version': '2.0'}, scene=0, scenes=[{'nodes': [0]}], nodes=[{'mesh': 0}],
               meshes=[{'primitives': [prim]}], accessors=accessors, bufferViews=views,
               buffers=[{'byteLength': len(data)}], images=[dict(bufferView=3, mimeType='image/png')],
               textures=[{'source': 0}], materials=[{'pbrMetallicRoughness': {'baseColorTexture': {'index': 0}}}])
    header = json.dumps(doc).encode()
    header += b' ' * (-len(header) % 4)
    data.extend(b'\0' * (-len(data) % 4))
    return (struct.pack('<4sIII4s', b'glTF', 2, 28 + len(header) + len(data), len(header), b'JSON')
            + header + struct.pack('<I4s', len(data), b'BIN\0') + data)
