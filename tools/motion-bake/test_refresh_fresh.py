import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name('refresh.py').resolve()


class FreshSource(unittest.TestCase):
    def setUp(self):
        tmp = self.enterContext(tempfile.TemporaryDirectory())
        root = Path(tmp)
        self.script = root / 'tools/motion-bake/refresh.py'
        self.script.parent.mkdir(parents=True)
        shutil.copyfile(SCRIPT, self.script)
        art = root / 'art/True3d'
        art.mkdir(parents=True)
        (art / 'rig.glb').write_bytes(b'rig')
        (art / 'roster-receipt.json').write_text(json.dumps({'fighters': [{'file': 'rig.glb', 'id': 'rig'}]}))
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp)
        private = Path('work/mixamo-native/private')
        self.source = private / 'take0.json'
        self.clip = private / 'defeated/rig.json'
        self.clip.parent.mkdir(parents=True)
        self.source.write_text('old sample')
        self.original = json.dumps({'targetSha256': hashlib.sha256(b'rig').hexdigest()}, separators=(',', ':'))
        self.clip.write_text(self.original)
        self.enterContext(patch.object(sys, 'argv', ['refresh.py', '--fresh-source', 'Defeated']))

    def test_refresh_bypasses_both_caches(self):
        def dispatch(argv, **kwargs):
            if '-P' in argv:
                self.assertEqual(Path(argv[-2]).name, 'Defeated.fbx')
                Path(argv[-1]).write_text('new sample')
            else:
                self.assertEqual(Path(argv[2]).read_text(), 'new sample')
                Path(argv[4]).write_text('new fit')
        with patch('subprocess.run', side_effect=dispatch) as run:
            runpy.run_path(str(self.script))
        self.assertEqual(run.call_count, 2)
        self.assertEqual(self.clip.read_text(), 'new fit')

    def test_failed_import_preserves_both_caches(self):
        def fail(argv, **kwargs):
            Path(argv[-1]).write_text('partial')
            raise subprocess.CalledProcessError(7, argv)
        with patch('subprocess.run', side_effect=fail) as run, self.assertRaises(subprocess.CalledProcessError):
            runpy.run_path(str(self.script))
        self.assertEqual(run.call_count, 1)
        self.assertEqual(self.source.read_text(), 'old sample')
        self.assertEqual(self.clip.read_text(), self.original)
