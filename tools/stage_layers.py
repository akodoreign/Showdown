"""Author masks for rigid scenery layers in Showdown's selected paintings.

Points are in a 480 x 194 view of each source. A skyline includes the floor below
it. Independent geometry and openings use extra opaque or transparent polygons.
"""

from PIL import Image, ImageDraw, ImageFilter
import numpy as np


PROFILES = {
    "kaiu_wall": {
        "source": "kaiu_wall_battlement.png", "floor": 126, "center": 0.50, "projectFloor": False,
        "skyline": [(0, 98), (11, 98), (12, 102), (47, 102), (48, 98), (62, 98),
                    (63, 102), (100, 102), (101, 98), (115, 98), (116, 102), (153, 102),
                    (154, 98), (168, 98), (169, 102), (207, 102), (208, 98), (221, 98),
                    (222, 102), (260, 102), (261, 98), (276, 98), (277, 102), (315, 102),
                    (316, 98), (330, 98), (331, 102), (368, 102), (369, 98), (384, 98),
                    (385, 102), (421, 102), (422, 98), (436, 98), (437, 102), (473, 102),
                    (474, 98), (480, 98)],
        "shapes": [
            [(13, 42), (15, 36), (16, 42), (17, 102), (13, 102)],
            [(15, 44), (27, 44), (35, 48), (23, 47), (16, 47), (34, 53), (49, 55),
             (61, 61), (53, 62), (61, 67), (47, 64), (39, 62), (23, 59), (15, 58)],
            [(16, 60), (35, 68), (28, 69), (16, 63)],
            [(20, 101), (20, 94), (17, 91), (22, 90), (22, 85), (27, 79), (30, 82),
             (36, 86), (35, 90), (40, 90), (38, 94), (37, 102)],
            [(444, 42), (447, 37), (448, 44), (448, 102), (445, 102)],
            [(446, 45), (459, 47), (473, 51), (462, 51), (448, 47), (458, 53), (472, 57),
             (480, 58), (480, 67), (467, 64), (452, 61), (447, 60), (464, 71), (457, 69), (446, 62)],
            [(452, 102), (452, 95), (449, 91), (455, 90), (455, 86), (460, 80), (465, 82),
             (470, 84), (471, 90), (474, 91), (471, 95), (470, 102)],
        ],
    },
    "dragon_monastery": {
        "floor": 112, "center": 0.55, "erase": [(205, 12, 288, 107)],
        "skyline": [(0, 105), (169, 103), (215, 101), (218, 96), (227, 94), (219, 89),
                    (226, 85), (222, 81), (232, 77), (223, 72), (234, 67), (227, 63),
                    (239, 59), (229, 52), (240, 49), (245, 45), (246, 20), (249, 44),
                    (252, 49), (267, 51), (259, 56), (258, 59), (271, 62), (262, 67),
                    (273, 72), (264, 77), (276, 81), (269, 86), (277, 91), (274, 99),
                    (300, 104), (480, 104)],
    },
    "lion_ford": {
        "floor": 133, "center": 0.49, "follow": (0.36, 0.12),
        "skyline": [(0, 101), (75, 101), (82, 88), (95, 82), (98, 74), (135, 73),
                    (138, 82), (150, 85), (152, 91), (156, 103), (480, 103)],
        "shapes": [[(68, 71), (74, 72), (73, 102), (69, 102)],
                   [(171, 75), (176, 75), (177, 104), (172, 104)],
                   [(221, 73), (229, 74), (230, 104), (224, 104)],
                   [(426, 75), (433, 76), (434, 105), (429, 105)]],
    },
    "phoenix_temple": {
        "floor": 144, "center": 0.46, "follow": (0.29, 0.15), "warmOpenings": True,
        "skyline": [(0, 0), (480, 0)],
        "openings": [
            [(10, 45), (56, 44), (55, 127), (3, 127)],
            [(85, 46), (104, 45), (100, 128), (77, 128)],
            [(131, 44), (170, 41), (171, 70), (158, 101), (160, 128), (121, 128)],
            [(202, 42), (229, 39), (216, 55), (207, 77), (196, 100), (193, 124), (186, 126), (191, 53)],
            [(258, 40), (275, 40), (282, 67), (280, 122), (271, 113), (267, 101), (262, 73)],
            [(304, 43), (341, 43), (346, 128), (320, 128), (322, 111), (309, 92), (303, 83)],
            [(373, 44), (415, 44), (426, 126), (378, 126)],
            [(450, 44), (480, 47), (480, 124), (457, 127)],
        ],
    },
    "plains_of_thunder": {
        "floor": 110, "center": 0.55,
        "skyline": [(0, 44), (171, 42), (194, 43), (203, 41), (217, 44), (267, 43),
                    (281, 41), (293, 43), (480, 43)],
    },
    "river_bridge": {
        "floor": 112, "center": 0.54, "follow": (0.31, 0.15),
        "skyline": [(0, 0), (37, 0), (54, 21), (65, 39), (84, 53), (109, 65),
                    (140, 64), (193, 73), (208, 83), (223, 72), (252, 57), (274, 69),
                    (303, 81), (333, 77), (390, 69), (411, 59), (449, 56), (480, 50)],
    },
    "scorpion_rooftops": {
        "source": "ryoko_owari_rooftop.png", "floor": 129, "center": 0.55, "projectFloor": False,
        "follow": (0.31, 0.12),
        "skyline": [(0, 37), (15, 47), (30, 53), (43, 57), (48, 56), (50, 59),
                    (47, 63), (61, 70), (71, 71), (70, 76), (61, 80), (48, 83),
                    (44, 104), (65, 105), (69, 101), (87, 99), (94, 87), (98, 75),
                    (101, 73), (105, 76), (112, 81), (133, 82), (160, 85),
                    (163, 87), (161, 89), (171, 96), (186, 103), (189, 111),
                    (203, 107), (212, 101), (215, 100), (218, 94), (223, 92),
                    (230, 95), (241, 96), (256, 96), (274, 101), (292, 109),
                    (310, 111), (326, 103), (331, 96), (335, 95), (337, 98),
                    (346, 100), (372, 100), (382, 97), (380, 91), (386, 91),
                    (400, 87), (415, 79), (425, 66), (434, 56), (436, 47),
                    (439, 42), (443, 42), (445, 46), (459, 48), (480, 51)],
    },
    "squid_shrine": {
        "floor": 116, "center": 0.52, "follow": (0.30, 0.12),
        "skyline": [(0, 105), (480, 105)],
        "shapes": [[(202, 61), (223, 65), (276, 65), (298, 60), (288, 69), (208, 70)],
                   [(211, 70), (290, 70), (286, 81), (212, 82)],
                   [(218, 75), (225, 75), (224, 106), (217, 106)],
                   [(273, 75), (280, 75), (283, 106), (276, 106)],
                   [(245, 66), (253, 66), (252, 81), (245, 81)]],
        "openings": [[(225, 78), (244, 78), (244, 80), (225, 80)],
                     [(253, 78), (273, 78), (273, 80), (253, 80)]],
    },
    "tomb_of_iuchiban": {
        # Pillar gaps of the colonnade open onto the far plate, where the trap gauntlet plays
        # (docs/stages/tomb_of_iuchiban.md). The ends of the hall and the central arch stay solid.
        "floor": 101, "center": 0.50, "follow": (0.45, 0.10),
        "skyline": [(0, 0), (480, 0)],
        "openings": [
            [(36, 57), (45, 57), (45, 97), (36, 97)],
            [(52, 57), (62, 57), (62, 97), (52, 97)],
            [(68, 57), (74, 57), (74, 97), (68, 97)],
            [(85, 57), (99, 57), (99, 97), (85, 97)],
            [(110, 57), (120, 57), (120, 97), (110, 97)],
            [(131, 57), (137, 57), (137, 97), (131, 97)],
            [(149, 57), (156, 57), (156, 97), (149, 97)],
            [(164, 57), (169, 57), (169, 97), (164, 97)],
            [(181, 57), (187, 57), (187, 97), (181, 97)],
            [(199, 57), (201, 57), (201, 97), (199, 97)],
            [(271, 57), (281, 57), (281, 97), (271, 97)],
            [(291, 57), (299, 57), (299, 97), (291, 97)],
            [(312, 57), (317, 57), (317, 97), (312, 97)],
            [(325, 57), (330, 57), (330, 97), (325, 97)],
            [(343, 57), (348, 57), (348, 97), (343, 97)],
            [(356, 57), (362, 57), (362, 97), (356, 97)],
            [(372, 57), (387, 57), (387, 97), (372, 97)],
            [(396, 57), (410, 57), (410, 97), (396, 97)],
        ],
    },
    "unicorn_steppe": {
        "floor": 128, "center": 0.48, "follow": (0.43, 0.12),
        "skyline": [(0, 111), (59, 111), (81, 109), (92, 101), (109, 100), (120, 112),
                    (138, 104), (149, 111), (162, 109), (171, 103), (179, 110), (189, 104),
                    (199, 111), (209, 104), (219, 112), (230, 104), (240, 110), (257, 108),
                    (319, 108), (411, 105), (480, 102)],
        "shapes": [[(7, 73), (13, 76), (14, 116), (11, 116)],
                   [(44, 68), (48, 72), (48, 116), (45, 116)],
                   [(81, 81), (84, 85), (83, 112), (81, 112)],
                   [(159, 85), (163, 85), (163, 111), (159, 111)]],
    },
}


def mask_for(painting, profile):
    w, h = painting.size
    mask = Image.new("L", (w, h))
    draw = ImageDraw.Draw(mask)

    def polygon(points, shade):
        draw.polygon([(round(x * w / 480), round(y * h / 194)) for x, y in points], fill=shade)

    polygon(profile["skyline"] + [(480, 194), (0, 194)], 255)
    for points in profile.get("shapes", ()):
        polygon(points, 255)
    for points in profile.get("openings", ()):
        polygon(points, 0)
    return mask


def fill_background(painting, mask, profile):
    """Extend the distant plate under near props so panning never uncovers their old image."""
    import cv2

    rgb = np.asarray(painting)
    coverage = np.asarray(mask)
    # Rows physically behind the full-width opaque floor never appear in the far plate.
    partial_rows = np.flatnonzero(np.any(coverage == 0, axis=1))
    end = min(rgb.shape[0], int(partial_rows[-1]) + 26)
    w = rgb.shape[1]
    if profile.get("warmOpenings"):
        # Continue the actual sunset colors behind the temple columns. Dark pixels on the
        # edges of a cut would otherwise pull bits of the original columns into the far layer.
        exposed = rgb[:end].astype(np.int16)
        warm = (coverage[:end] == 0) & (exposed[:, :, 0] > exposed[:, :, 1] + 24) & (exposed[:, :, 0] > 110)
        row_index = [y for y in range(end) if np.any(warm[y])]
        row_colors = np.stack([np.median(exposed[y, warm[y]], axis=0) for y in row_index])
        palette = np.stack([np.interp(np.arange(end), row_index, row_colors[:, c]) for c in range(3)], axis=1)
        extend = np.broadcast_to(palette[:, None, :], (end, w, 3)).astype(np.uint8)
        soft_mask = Image.fromarray(coverage[:end]).filter(ImageFilter.GaussianBlur(1.2))
        top = Image.composite(Image.fromarray(extend), painting.crop((0, 0, w, end)), soft_mask)
        plate = Image.new("RGB", painting.size, tuple(int(c) for c in palette[-1]))
        plate.paste(top, (0, 0))
        return plate

    if profile.get("erase"):
        hidden = Image.fromarray(coverage.copy())
        draw = ImageDraw.Draw(hidden)
        for x0, y0, x1, y1 in profile["erase"]:
            draw.rectangle((round(x0 * w / 480), round(y0 * rgb.shape[0] / 194),
                            round(x1 * w / 480), round(y1 * rgb.shape[0] / 194)), fill=255)
        coverage = np.asarray(hidden)
    reduced = (round(w / 3), max(1, round(end / 3)))
    scene = cv2.resize(rgb[:end], reduced, interpolation=cv2.INTER_AREA)
    cutout = cv2.resize(coverage[:end], reduced, interpolation=cv2.INTER_AREA)
    cutout = np.asarray(cutout > 80, dtype=np.uint8) * 255
    cutout = cv2.dilate(cutout, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (13, 9)))
    clean = cv2.inpaint(scene, cutout, 5, cv2.INPAINT_TELEA)
    filled = cv2.resize(clean, (w, end), interpolation=cv2.INTER_CUBIC)
    edge = cv2.resize(cv2.GaussianBlur(cutout, (7, 7), 1.5), (w, end), interpolation=cv2.INTER_LINEAR)
    top = Image.composite(Image.fromarray(filled), painting.crop((0, 0, w, end)), Image.fromarray(edge))
    bottom = tuple(int(c) for c in np.asarray(top)[-1].mean(axis=0))
    plate = Image.new("RGB", painting.size, bottom)
    plate.paste(top, (0, 0))
    return plate


def export(painting, profile, layer_path, far_path, far=None, mask=None):
    mask = mask if mask is not None else mask_for(painting, profile)
    middle = painting.copy()
    middle.putalpha(mask.filter(ImageFilter.GaussianBlur(0.8)))
    middle.save(layer_path, quality=93, method=6)
    if far is None:
        far = fill_background(painting, mask, profile)
    far.save(far_path, quality=93, method=6)

    middle_follow, far_follow = profile.get("follow", (0.45, 0.12))
    layout = {
        "center": profile["center"],
        "floor": round(1 - profile["floor"] / 194, 4),
        "middleFollow": middle_follow,
        "farFollow": far_follow,
    }
    if not profile.get("projectFloor", True):
        layout["projectFloor"] = False
    return layout
