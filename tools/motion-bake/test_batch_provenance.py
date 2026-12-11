"""Run checkout entry points from a separate, disposable authoring workspace."""
import json
from pathlib import Path
import os
import runpy
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parent


class BatchProvenance(unittest.TestCase):
    def test_pack_extract_uses_checkout_blender_script(self):
        from types import SimpleNamespace
        from unittest.mock import Mock
        script = SCRIPTS / 'packs.py'
        reader = SimpleNamespace(parse=Mock(side_effect=FileNotFoundError))
        with tempfile.TemporaryDirectory() as tmp:
            private = Path(tmp) / 'work/mixamo-native/private'
            private.mkdir(parents=True)
            cwd = Path.cwd()
            try:
                os.chdir(tmp)
                # No real downloads, parser, Blender or production index writes.
                with patch.dict(sys.modules, {'private_fbx.parse_fbx': reader}), \
                        patch.object(sys, 'path', sys.path.copy()), \
                        patch.object(Path, 'glob', return_value=[]), patch('subprocess.run') as run:
                    extract = runpy.run_path(str(script))['extract']
                    extract((Path('probe.fbx'), 'probe', 'Probe'))
                    argv = run.call_args.args[0]
                    self.assertEqual(Path(argv[argv.index('-P') + 1]), SCRIPTS / 'extract.py')
                    self.assertEqual(Path(argv[-1]).resolve(), private / 'probe-source.json')
            finally:
                os.chdir(cwd)

    def test_batch_and_refresh_select_checkout_tools_and_roster(self):
        with tempfile.TemporaryDirectory() as tmp:
            checkout = Path(tmp) / 'checkout'
            scripts = checkout / 'tools/motion-bake'
            scripts.mkdir(parents=True)
            art = checkout / 'art/True3d'
            art.mkdir(parents=True)
            rig = art / 'probe.glb'
            rig.write_bytes(b'fixture for dispatch only')
            (art / 'roster-receipt.json').write_text(json.dumps({'fighters': [
                {'file': rig.name, 'id': 'probe'}]}))
            workspace = Path(tmp) / 'workspace'
            private = workspace / 'work/mixamo-native/private'
            private.mkdir(parents=True)
            for entry in ('batch-native.py', 'refresh.py', 'extract.py', 'retarget.py'):
                shutil.copyfile(SCRIPTS / entry, scripts / entry)
            calls = []

            def capture(argv, **kwargs):
                if '-P' in argv:
                    calls.append(Path(argv[argv.index('-P') + 1]))
                    Path(argv[-1]).write_text('{}')
                else:
                    calls.append(Path(argv[1]))
                    self.assertEqual(Path(argv[3]), rig)
                    self.assertEqual(Path(argv[2]).resolve().parent, private)
                    self.assertTrue(Path(argv[4]).resolve().is_relative_to(private))
                    Path(argv[4]).touch()

            cwd = Path.cwd()
            try:
                os.chdir(workspace)
                for entry, args in [('refresh.py', ['Probe']),
                                    ('batch-native.py', ['probe-source.json', 'probe', 'Probe'])]:
                    with patch.object(sys, 'argv', [entry, *args]), patch('subprocess.run', capture):
                        runpy.run_path(str(scripts / entry))
            finally:
                os.chdir(cwd)
            self.assertEqual(calls, [scripts / n for n in ('extract.py', 'retarget.py', 'retarget.py')])
