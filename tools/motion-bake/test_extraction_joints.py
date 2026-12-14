import unittest
from types import SimpleNamespace

from mixamo_names import extraction_joints


class ExtractionJoints(unittest.TestCase):
    def test_names_bind_original_bones_in_order(self):
        names = ['root|mixamorig12Hips', 'actor:mixamorig12:Head', 'aux|end']
        bones = [SimpleNamespace(name=name) for name in names]
        mapping = extraction_joints(bones, {'aux|end': 'HeadTop_End'})
        self.assertEqual(list(mapping), ['Hips', 'Head', 'HeadTop_End'])
        for actual, original in zip(mapping.values(), bones):
            self.assertIs(actual, original)

    def test_namespace_or_explicit_alias_cannot_overwrite(self):
        for second, aliases in [('actor|Head', {}), ('extra', {'extra': 'mixamorig1Head'})]:
            with self.subTest(second=second):
                bones = [SimpleNamespace(name=n) for n in ('mixamorig:Head', second)]
                with self.assertRaises(ValueError) as caught:
                    extraction_joints(bones, aliases)
                self.assertIn(repr(bones[0].name), str(caught.exception))
                self.assertIn(repr(second), str(caught.exception))
