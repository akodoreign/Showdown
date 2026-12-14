"""Smoke receipts must change when a writer's bind decoder changes."""
import hashlib
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import smoke


class PlanInputs(unittest.TestCase):
    def test_bind_reader_change_invalidates_preflight(self):
        ids = [f'fighter{i}' for i in range(15)]
        rows = [{'id': actor} for actor in ids]
        with tempfile.TemporaryDirectory() as tmp:
            bake = Path(tmp)
            for name in ('extract.py', *smoke.WRITERS, 'mixamo_names.py', 'target_binds.py'):
                shutil.copyfile(smoke.BAKE / name, bake / name)
            with (patch.object(smoke, 'BAKE', bake),
                  patch.object(smoke, 'source_check', return_value={}),
                  patch.object(smoke, 'read', return_value={'fighters': rows}),
                  patch.object(smoke, 'target', side_effect=lambda row: row),
                  patch.object(smoke.subprocess, 'check_output', return_value=smoke.json.dumps(ids))):
                before = smoke.preflight()
                reader = bake / 'target_binds.py'
                reader.write_bytes(reader.read_bytes() + b'\n# changed\n')
                after = smoke.preflight()
            self.assertNotEqual(before, after)
            self.assertEqual(after['scripts']['target_binds.py'], hashlib.sha256(reader.read_bytes()).hexdigest())
