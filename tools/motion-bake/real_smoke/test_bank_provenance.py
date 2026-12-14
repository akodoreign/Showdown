import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from bank_provenance import audit


class BankProvenance(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        (self.root / 'take').mkdir()
        self.record = self.root / 'take/a.json'
        self.hash = hashlib.sha256(b'original').hexdigest()
        (self.root / 'rig').write_bytes(b'original')
        (self.root / 'roster-receipt.json').write_text(json.dumps({'fighters': [
            {'id': x, 'file': 'rig', 'glb_sha256': self.hash} for x in ('a', 'b')]}))
        (self.root / 'manifest.json').write_text(json.dumps([{'folder': 'take',
            'previewActors': ['a'], 'sourceSha256': 'a' * 64}]))
        self.record.write_text(json.dumps({'format': 'showdown.native-motion.v1',
            'targetSha256': self.hash, 'source': {'sha256': 'a' * 64}}))

    def test_reads_actual_rig_not_receipt(self):
        self.assertEqual(audit(self.root, self.root), (1, []))
        (self.root / 'rig').write_bytes(b'rebuilt')
        self.assertIn('targetSha256', audit(self.root, self.root)[1][0])

    def test_wrong_take(self):
        data = json.loads(self.record.read_bytes())
        data['source']['sha256'] = 'b' * 64
        self.record.write_text(json.dumps(data))
        self.assertIn('source hash differs', audit(self.root, self.root)[1][0])

    def test_missing_and_outside_cast(self):
        self.record.rename(self.root / 'take/b.json')
        count, errors = audit(self.root, self.root)
        self.assertEqual(count, 2)
        self.assertEqual(len(errors), 1)
        self.assertIn('take/a:', errors[0])
        (self.root / 'take/b.json').write_text('{}')
        self.assertIn('take/b: invalid native record', audit(self.root, self.root)[1])
        self.assertEqual(len(audit(self.root, self.root, 'a')[1]), 1)
