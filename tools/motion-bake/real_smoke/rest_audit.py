"""Compare non-root joint rest transforms with the relative inverse-bind poses."""
import json
import struct
from pathlib import Path

import numpy as np
from scipy.spatial.transform import Rotation

import smoke
from verify import bind, array


def local_matrix(node):
    if 'matrix' in node:
        smoke.require(not {'translation', 'rotation', 'scale'}.intersection(node), 'mixed matrix/TRS')
        return array(node['matrix'], (16,), 'matrix').reshape(4, 4).T
    m = np.eye(4)
    q = array(node.get('rotation', [0, 0, 0, 1]), (4,), 'rotation')
    smoke.require(abs(np.linalg.norm(q) - 1) <= 1e-5, 'non-unit rest quaternion')
    m[:3, :3] = Rotation.from_quat(q).as_matrix() @ np.diag(array(node.get('scale', [1]*3), (3,), 'scale'))
    m[:3, 3] = array(node.get('translation', [0]*3), (3,), 'translation')
    return m


def compare(nodes, parents, binds):
    worst = 0.0
    for i, parent in enumerate(parents):
        if parent < 0:
            continue  # relative comparison deliberately cancels the common bind frame
        expected = np.linalg.solve(binds[parent], binds[i])
        error = float(np.max(np.abs(local_matrix(nodes[i]) - expected)))
        smoke.require(error <= 3e-5, f"{nodes[i]['name']}: relative rest/bind mismatch {error:g}")
        worst = max(worst, error)
    return worst


def inspect(row):
    target = smoke.target(row)
    _, parents, binds = bind(target)
    raw = Path(target['path']).read_bytes()
    smoke.require(smoke.hashlib.sha256(raw).hexdigest() == target['sha256'], 'target bytes changed')
    size = struct.unpack_from('<I', raw, 12)[0]
    doc = json.loads(raw[20:20+size])
    nodes = [doc['nodes'][i] for i in doc['skins'][0]['joints']]
    return sum(p >= 0 for p in parents), compare(nodes, parents, binds)


if __name__ == '__main__':
    for row in smoke.read(smoke.ART/'roster-receipt.json')['fighters']:
        count, error = inspect(row)
        print(f"{row['id']}: {count} parent-relative rest matrices, max error {error:.9g}")
