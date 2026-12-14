"""Two-frame writer smoke; temporary output, real target, no FBX or motion-bank claim."""
import importlib.util
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest

from test_mixamo_names import ENDS, real_target


@unittest.skipUnless(all(importlib.util.find_spec(m) for m in ('scipy', 'numpy')),
                     'writer smoke needs numpy and scipy; resolver tests do not')
class WriterSmoke(unittest.TestCase):
    def test_writers_emit_real_skin_labels_and_receipt_hash(self):
        import numpy as np
        path, fighter, raw, labels = real_target()
        size = struct.unpack_from('<I', raw, 12)[0]
        doc = json.loads(raw[20:20 + size])
        accessor = doc['accessors'][doc['skins'][0]['inverseBindMatrices']]
        offset = doc['bufferViews'][accessor['bufferView']].get('byteOffset', 0) + accessor.get('byteOffset', 0)
        inverse = np.frombuffer(raw, '<f4', count=16*len(labels), offset=28+size+offset)
        rest = np.linalg.inv(inverse.reshape(-1, 4, 4).transpose(0, 2, 1))[:, :3, 3]
        # Supply 62 bare joints in a different order than the 65-joint target.
        rows = [(n.removeprefix('mixamorig:'), p.tolist()) for n, p in zip(labels, rest)
                if n.removeprefix('mixamorig:') not in ENDS][::-1]
        frames = [[v for n, p in rows for v in (*p, *(q if n == 'Head' else [0, 0, 0, 1]))]
                  for q in ([0, 0, 0, 1], [0.6, 0, 0, 0.8])]
        source = dict(action='name probe', sourceName='two-frame fixture (not FBX)', sourceSha256=None,
                      nativeFPS=60, sourceFrames=[0, 1], times=[0., 1/60], frames=frames,
                      names=[n for n, _ in rows], rest=[p for _, p in rows])
        expected = [n+'.quaternion' for n in labels if n.removeprefix('mixamorig:') not in ENDS]
        with tempfile.TemporaryDirectory() as temp:
            src = Path(temp)/'probe.json'
            src.write_text(json.dumps(source))
            # Shorten just the declared matrix view, leaving every BIN byte intact.
            view = doc['bufferViews'][accessor['bufferView']]
            view['byteLength'] = accessor.get('byteOffset', 0) + 64 * len(labels) - 4
            chunk = json.dumps(doc).encode()
            chunk += b' ' * (-len(chunk) % 4)
            binary = raw[20 + size:]
            damaged = Path(temp)/'short-view.glb'
            damaged.write_bytes(struct.pack('<4sIIII', b'glTF', 2, 20+len(chunk)+len(binary),
                                            len(chunk), 0x4e4f534a) + chunk + binary)
            for script in ('retarget.py', 'retarget-vector.py'):
                with self.subTest(script=script):
                    rejected = Path(temp)/(script+'.invalid.json')
                    cmd = [sys.executable, '-B', str(Path(__file__).with_name(script))]
                    invalid = subprocess.run(cmd+[str(src), str(damaged), str(rejected)],
                                             capture_output=True, text=True)
                    self.assertNotEqual(invalid.returncode, 0)
                    self.assertIn('invalid target inverse bind range', invalid.stderr)
                    self.assertFalse(rejected.exists())
                    out = Path(temp)/(script+'.json')
                    result = subprocess.run([sys.executable, '-B', str(Path(__file__).with_name(script)),
                                             str(src), str(path), str(out)], capture_output=True, text=True)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    record = json.loads(out.read_bytes())
                    self.assertEqual(record['targetSha256'], fighter['glb_sha256'])
                    tracks = record['clip']['tracks']
                    self.assertEqual([t['name'] for t in tracks], expected+['mixamorig:Hips.position'])
                    self.assertTrue(all(np.isfinite(t['values']).all() for t in tracks))
                    head = next(t for t in tracks if t['name'] == 'mixamorig:Head.quaternion')['values']
                    self.assertAlmostEqual(abs(np.dot(head[:4], head[4:])), 0.8, places=5)
                    if script == 'retarget-vector.py':
                        # Execute the pack worker from an authoring directory with no
                        # workspace writer. Its result must equal a direct checkout bake.
                        import runpy
                        private = Path(temp)/'private'
                        private.mkdir()
                        (private/src.name).write_bytes(src.read_bytes())
                        fit = runpy.run_path(str(Path(__file__).with_name('fit-packs.py')))['fit']
                        from unittest.mock import patch
                        with patch.dict(fit.__globals__, p=private), patch.object(sys, 'argv', []):
                            fit(('probe', source['action'], src.name, [('natsuko', fighter['file'])]))
                        self.assertEqual(json.loads((private/'probe/natsuko.json').read_bytes()), record)
