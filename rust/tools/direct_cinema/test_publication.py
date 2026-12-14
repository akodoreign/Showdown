import unittest,tempfile
from pathlib import Path
from unittest.mock import patch
from publication import checked,shot_name,batch

class Safety(unittest.TestCase):
    def setUp(self):
        d=tempfile.TemporaryDirectory();self.addCleanup(d.cleanup)
        self.root=Path(d.name).resolve();self.dest=self.root/'shots';self.dest.mkdir()
        self.file=self.dest/'first.mp4';self.file.write_bytes(b'old')
        self.index=self.dest/'index.json';self.index.write_text('original')
    def test_names(self):
        for n in ['foo/evil','../bad','D:/asset','menu_veil:ads','c:\\evil','CON','a_b/../c']:
            with self.assertRaises(ValueError):shot_name(n)
        for f in [self.root.parent/'outside',self.dest/'..'/'other']:
            with self.assertRaises(ValueError):checked(self.root,f)
    def test_manifest_paths(self):
        from publication import source_path
        self.assertEqual(source_path(self.root,'shots/first.mp4'),self.file)
        for bad in ['../escape','/abs','C:/abs','folder/../other','foo:stream','NUL.png','//server/mount','..\\escape']:
            with self.assertRaises(ValueError):source_path(self.root,bad)
    def test_secondary_manifests(self):
        import json, cards_motion, lore_motion
        from render import ROOT
        art=lore_motion.Artwork(ROOT)
        for owner in ('traveler','showdown'):
            art.pins['bad']={'root':owner,'path':'../unauthorized.png','sha256':''}
            with patch.object(lore_motion,'read_image') as read:
                with self.assertRaises(ValueError):art.image('bad')
                read.assert_not_called()
        folder=self.root/'art/wan/cards';folder.mkdir(parents=True)
        for field in ('plate','source','subject_matte'):
            row=dict(name='card_test',plate='plate.png',source='src.png',subject_matte='matte.png')
            row[field]='../unauthorized.png'
            (folder/'placement.json').write_text(json.dumps([row]))
            with self.assertRaises(ValueError):cards_motion.card_inputs(self.root,'card_test')
    def test_direct_lore_sources_fail_before_read(self):
        import lore_motion as lore
        from types import SimpleNamespace
        for rel,call in [('assets/stages/scorpion_rooftops.webp',lambda: lore.dusk_arena(SimpleNamespace(root=self.root))),
                         ('art/wan/flashbacks/shots.json',lambda: lore.make(self.root,{'name':'lore_sealed_tomb'}))]:
            with patch.object(lore,'source_path',side_effect=ValueError('blocked')) as guard, patch.object(Path,'read_bytes') as read:
                with self.assertRaisesRegex(ValueError,'blocked'):call()
                guard.assert_called_once_with(self.root,rel)
                read.assert_not_called()
    def test_render_failure(self):
        with self.assertRaises(ValueError):
            with batch(self.root,self.dest,self.index.name) as folder:
                (folder/self.file.name).write_bytes(b'new')
                raise ValueError('later shot failed')
        self.assertEqual(self.file.read_bytes(),b'old')
    def test_publish_failure(self):
        replace=Path.replace
        def fail(src,dst):
            if dst==self.index:raise OSError('receipt locked')
            return replace(src,dst)
        with self.assertRaises(OSError),patch.object(Path,'replace',fail):
            with batch(self.root,self.dest,self.index.name) as folder:
                (folder/self.file.name).write_bytes(b'new')
                (folder/'second.mp4').touch();(folder/self.index.name).touch()
        self.assertEqual(self.file.read_bytes(),b'old');self.assertEqual(self.index.read_text(),'original')
        self.assertFalse((self.dest/'second.mp4').exists())
