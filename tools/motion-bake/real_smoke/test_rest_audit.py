import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np
from rest_audit import compare, local_matrix


class RelativeRestTests(unittest.TestCase):
    def test_trs_and_column_major_matrix_under_nonidentity_parent(self):
        root = np.diag([2., 3., 4., 1.]); root[:3, 3] = [-1, 2, -3]
        child = np.array([[0., -3, 0, 4], [2, 0, 0, 5], [0, 0, 4, 6], [0, 0, 0, 1]])
        for props in ({'matrix': child.T.flatten().tolist()},
                      {'translation': [4, 5, 6], 'rotation': [0, 0, 2**-.5, 2**-.5], 'scale': [2, 3, 4]}):
            nodes = [{}, dict(name='Spine', **props)]
            self.assertLess(compare(nodes, [-1, 0], [root, root @ child]), 1e-12)

    def test_displaced_or_twisted_finger_rejected(self):
        for props in ({'translation': [0, .001, 0]}, {'rotation': [0, 1, 0, 0]}):
            with self.assertRaisesRegex(ValueError, 'Index4.*mismatch'):
                compare([{}, dict(name='LeftHandIndex4', **props)], [-1, 0], [np.eye(4)]*2)

    def test_nonunit_quaternion_not_silently_normalized(self):
        with self.assertRaisesRegex(ValueError, 'non-unit'):
            local_matrix({'rotation': [0, 0, 0, 2]})
