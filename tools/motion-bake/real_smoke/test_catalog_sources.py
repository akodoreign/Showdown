import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from catalog_sources import REV, audit


class CatalogSources(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.meta = self.root / '.cache/huggingface/download/animation/candidate.fbx.metadata'
        self.meta.parent.mkdir(parents=True)
        self.fbx = self.root / 'animation/candidate.fbx'
        self.fbx.parent.mkdir()
        self.fbx.write_bytes(b'actual source')
        self.pin = hashlib.sha256(self.fbx.read_bytes()).hexdigest()
        self.meta.write_text(REV + '\n' + self.pin)
        (self.root / 'clip').mkdir()
        self.entry = dict(folder='clip', previewActors=['fighter'])
        self.manifest = self.root / 'manifest.json'
        self.manifest.write_text(json.dumps([self.entry]))
        self.record = self.root / 'clip/fighter.json'
        self.record.write_text(json.dumps({'source': {'sha256': self.pin}}))

    def test_match_requires_bytes_not_filename_or_metadata(self):
        self.assertEqual(audit(self.root, self.root)['clips'][0]['verified'], [self.fbx.name])
        self.fbx.write_bytes(b'replacement')
        with self.assertRaisesRegex(ValueError, 'bytes differ'):
            audit(self.root, self.root)

    def test_unmatched_not_a_substitute(self):
        self.record.write_text(json.dumps({'source': {'sha256': 'a' * 64, 'filename': self.fbx.name}}))
        self.assertEqual(audit(self.root, self.root)['clips'][0]['verified'], [])

    def test_manifest_conflict(self):
        self.manifest.write_text(json.dumps([self.entry | {'sourceSha256': 'a' * 64}]))
        with self.assertRaisesRegex(ValueError, 'conflicting'):
            audit(self.root, self.root)
