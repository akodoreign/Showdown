from contextlib import nullcontext
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import source_only as runner


class SourceOnly(unittest.TestCase):
    def test_queue_denial_never_launches(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(runner, 'inputs'), \
                patch.object(runner.smoke, 'admission', side_effect=TimeoutError), \
                patch.object(runner.subprocess, 'run') as launch:
            with self.assertRaises(TimeoutError):
                runner.run(Path(tmp))
            launch.assert_not_called()
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_bad_extract_not_promoted(self):
        def bad_import(cmd, **kwargs):
            (Path(kwargs['cwd']) / 'extracted.json').write_text('{}')

        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            take = work / 'fixture.fbx'
            take.write_bytes(b'fixture')
            with patch.object(runner, 'inputs'), patch.object(runner.smoke, 'FBX', take), \
                    patch.object(runner.smoke, 'SHA', runner.smoke.digest(take)), \
                    patch.object(runner.smoke, 'admission', return_value=nullcontext()), \
                    patch.object(runner.smoke, 'launch_guard'), patch.object(runner.subprocess, 'run', bad_import):
                with self.assertRaises(KeyError):
                    runner.run(work)
            self.assertFalse((work / 'extracted.json').exists())
            self.assertEqual(take.read_bytes(), b'fixture')
