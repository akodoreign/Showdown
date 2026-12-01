"""Hiruma's reference-aligned face correction, in original glTF bind-space meters."""
import numpy as np


def _smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def correct_surface(points):
    """Reduce the forward curl crossing the eyes; leave the rear hair, neck and headband alone."""
    x, y, z = points.T
    heights = [1.49, 1.52, 1.55, 1.58, 1.605, 1.63, 1.655]
    rx = np.interp(y, heights, [.079, .088, .097, .101, .105, .116, .127])
    rz = np.interp(y, heights, [.107, .110, .112, .115, .120, .128, .139])
    radius = np.hypot((x - .005) / rx, (z + .003) / rz)
    influence = _smooth(.008, .060, z) * _smooth(1.495, 1.527, y) * (1 - _smooth(1.605, 1.645, y))
    # Keep a little depth between skin and fringe instead of collapsing vertices onto each other.
    factor = .96 * np.maximum(radius - 1, 0) / np.maximum(radius, 1) * influence
    result = points.copy()
    result[:, 0] -= (x - .005) * factor
    result[:, 2] -= (z + .003) * factor
    return result


def reference_projection(points):
    """Front-reference pixels registered to the eyes and headband on the original 1.83 m figure."""
    x, y, z = points.T
    pixels = np.column_stack((511.75 + 428.7 * x, 948.55 - 478.3 * y))
    weight = _smooth(1.480, 1.513, y) * (1 - _smooth(1.635, 1.667, y)) * _smooth(.006, .061, z)
    return pixels, weight
