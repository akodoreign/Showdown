import unittest

import numpy as np

from scene_bind_audit import compare


class SceneBindTests(unittest.TestCase):
    def setUp(self):
        self.doc: dict = {'scene': 1, 'scenes': [{'nodes': []}, {'nodes': [0]}],
                    'nodes': [{'children': [1, 2], 'scale': [2, 2, 2]},
                              {'mesh': 0, 'skin': 0, 'translation': [1, 0, 0]},
                              {'name': 'Hips', 'translation': [3, 0, 0]}],
                    'skins': [{'joints': [2]}]}
        self.inverse = np.eye(4)[None, :, :]
        self.inverse[0, 0, 3] = -2

    def test_shared_wrapper_and_mesh_transform(self):
        self.assertEqual(compare(self.doc, self.inverse), (1, 0.))

    def test_shift_entire_armature(self):
        self.doc['nodes'][2]['translation'][0] += .1
        with self.assertRaisesRegex(ValueError, 'mesh 1, Hips'):
            compare(self.doc, self.inverse)

    def test_second_mesh_not_coincident(self):
        self.doc['nodes'].append({'mesh': 1, 'skin': 0})
        self.doc['nodes'][0]['children'].append(3)
        with self.assertRaisesRegex(ValueError, 'mesh 3, Hips'):
            compare(self.doc, self.inverse)

    def test_joint_in_other_scene(self):
        self.doc['nodes'][0]['children'].remove(2)
        self.doc['scenes'][0]['nodes'].append(2)
        with self.assertRaisesRegex(ValueError, 'outside active scene'):
            compare(self.doc, self.inverse)
