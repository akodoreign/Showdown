"""Check identity rest skinning in each active mesh's own coordinate frame."""
import json
import struct
from pathlib import Path

import numpy as np

import smoke
from rest_audit import local_matrix
from verify import inverse_binds


def compare(doc, inverse):
    nodes = doc['nodes']
    scene = doc.get('scene', 0)
    world = {}

    def visit(i, parent):
        smoke.require(type(i) is int and 0 <= i < len(nodes), 'invalid scene node')
        smoke.require(i not in world, 'repeated scene node')
        node = nodes[i]
        world[i] = parent @ local_matrix(node)
        for child in node.get('children', []):
            visit(child, world[i])

    for root in doc['scenes'][scene]['nodes']:
        visit(root, np.eye(4))
    meshes = [i for i in world if nodes[i].get('skin') == 0 and 'mesh' in nodes[i]]
    smoke.require(meshes, 'no active skinned mesh')
    joints = doc['skins'][0]['joints']
    smoke.require(all(i in world for i in joints), 'joint outside active scene')
    skin = np.stack([world[i] for i in joints]) @ inverse
    worst = 0.
    for mesh in meshes:
        residual = np.linalg.inv(world[mesh]) @ skin - np.eye(4)
        j, _, _ = np.unravel_index(np.argmax(abs(residual)), residual.shape)
        error = float(abs(residual).max())
        smoke.require(error <= 3e-5, f"mesh {mesh}, {nodes[joints[j]]['name']}: rest skin matrix error {error:g}")
        worst = max(error, worst)
    return len(meshes) * len(joints), worst


def inspect(row):
    t = smoke.target(row)
    raw = Path(t['path']).read_bytes()
    smoke.require(smoke.hashlib.sha256(raw).hexdigest() == t['sha256'], 'target changed')
    size = struct.unpack_from('<I', raw, 12)[0]
    doc = json.loads(raw[20:20+size])
    skin = doc['skins'][0]
    return compare(doc, inverse_binds(raw, size, doc, skin['inverseBindMatrices'], len(skin['joints'])))


if __name__ == '__main__':
    for row in smoke.read(smoke.ART/'roster-receipt.json')['fighters']:
        count, error = inspect(row)
        print(f"{row['id']}: {count} rest skin matrices, max error {error:.9g}")
