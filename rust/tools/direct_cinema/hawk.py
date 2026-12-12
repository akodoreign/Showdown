"""Local, twelve-pose glide for the native steppe card; no cinematic heading."""
import math

import cv2 as cv
import numpy as np

# Trace from atmosphere.py's steppe_hawk. The two halves meet at bill and tail.
_HALF = np.array([
    (0, -9), (3, -6), (7, -4), (19, -9), (30, -8), (42, -13),
    (36, -7), (44, -9), (37, -4), (43, -5), (33, 0), (22, 2),
    (11, 2), (4, 5), (6, 13), (0, 11),
], dtype=np.float64)
_OUTLINE = np.vstack((_HALF * (-1, 1), _HALF[-2:0:-1]))


def alpha(i: int, w: int, h: int) -> np.ndarray:
    """Return centered float32 pixel coverage. `i` is a tile index, not a video frame."""
    phase = math.tau * (i % 12) / 12
    roll = math.radians(4.8) * math.sin(phase)
    x, y = _OUTLINE.T
    # A slight lift through the primaries leads the roll by a quarter cycle.
    # The breast and tail stay planted; no translation or orbit perspective.
    lift = np.maximum(np.abs(x) - 7, 0) / 37
    y = y - 1.8 * math.cos(phase) * lift
    c, s = math.cos(roll), math.sin(roll)
    points = np.column_stack((c*x - s*y, s*x + c*y))
    # Keep the source aspect and a half-tile wingspan at native resolution.
    scale = 0.64 * min(w / 112, h / 82)
    ss = 8
    points = (points * scale + (w/2, h/2)) * ss - 0.5
    coverage = np.zeros((h*ss, w*ss), np.uint8)
    cv.fillPoly(coverage, [np.rint(points*16).astype(np.int32)], 255, shift=4)
    return cv.resize(coverage.astype(np.float32), (w, h), interpolation=cv.INTER_AREA) / np.float32(255)
