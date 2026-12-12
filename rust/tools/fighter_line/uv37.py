"""Extend uv_fix to isolated, point-collapsed disks joined at single vertices.

A connected tree of boundary-only disks can share its original indices without
folding. Unsupported topology or atlas collisions fail before publication.
"""
from collections import defaultdict
import hashlib
import io
from pathlib import Path
import tempfile

import cv2
import numpy as np
from PIL import Image

from qa_assets.glb import Asset, need
from uv_fix import PATCH, STEP, _area, _encode, _layout


def _disks(triangles):
    """Find edge-connected disks and recover their directed boundaries."""
    faces = triangles.tolist()
    edges = defaultdict(list)
    adjacent = [[] for _ in faces]
    borders = [[] for _ in faces]
    for i, (x, y, z) in enumerate(faces):
        need(len({x, y, z}) == 3, 'degenerate chart face')
        for u, v in ((x, y), (y, z), (z, x)):
            edges[min(u, v), max(u, v)].append((i, u, v))
    for edge in edges.values():
        i, u, v = edge[0]
        if len(edge) == 1:
            borders[i].append((u, v))
        else:
            need(len(edge) == 2, 'nonmanifold chart edge')
            j, a, b = edge[1]
            need((a, b) == (v, u), 'folded chart winding')
            adjacent[i].append(j)
            adjacent[j].append(i)
    seen = set()
    for i in range(len(faces)):
        if i in seen:
            continue
        stack = [i]
        seen.add(i)
        disk, border, vertices = [], [], set()
        while stack:
            j = stack.pop()
            disk.append(faces[j])
            border.extend(borders[j])
            vertices.update(faces[j])
            for k in adjacent[j]:
                if k not in seen:
                    seen.add(k)
                    stack.append(k)
        nxt = dict(border)
        need(len(border) == len(nxt) == len(vertices)
             and set(nxt) == set(nxt.values()) == vertices
             and len(disk) == len(vertices) - 2, 'chart is not a boundary-only disk')
        boundary = []
        start = v = min(vertices)
        for _ in vertices:
            boundary.append(v)
            v = nxt[v]
        need(v == start and len(set(boundary)) == len(vertices), 'disconnected chart boundary')
        yield boundary, disk


def _charts(triangles):
    """Embed each tree of vertex-joined disks in one convex texel patch.

    Insert a child disk's boundary immediately after its joint, before resuming
    the parent's boundary. Subtrees occupy noninterleaving circular intervals;
    two disks' chords cannot cross. A second encounter with a joint from another
    branch is a cycle, not an invitation to duplicate or move that vertex.
    """
    disks = list(_disks(triangles))
    incident = defaultdict(list)
    for i, (boundary, _) in enumerate(disks):
        for v in boundary:
            incident[v].append(i)
    seen = set()
    for i in range(len(disks)):
        if i in seen:
            continue
        order, members, vertices = [], [], set()
        # False: visit a disk at its joint. True: emit a new vertex and visit
        # unprocessed disks incident to it. Use a stack for arbitrarily deep trees.
        stack = [(False, i, None)]
        while stack:
            emit, index, joint = stack.pop()
            if emit:
                v = index
                need(v not in vertices, 'cyclic chart junctions')
                vertices.add(v)
                order.append(v)
                stack.extend((False, j, v) for j in reversed(incident[v]) if j not in seen)
                continue
            need(index not in seen, 'cyclic chart junctions')
            seen.add(index)
            members.append(index)
            boundary, _ = disks[index]
            if joint is not None:
                k = boundary.index(joint)
                boundary = boundary[k + 1:] + boundary[:k]
            stack.extend((True, v, None) for v in reversed(boundary))
        theta = 2 * np.pi * np.arange(len(order)) / len(order)
        q = 5 * np.column_stack((np.cos(theta), np.sin(theta)))
        corner = {v: j for j, v in enumerate(order)}
        for j in members:
            boundary, faces = disks[j]
            polygon = q[[corner[v] for v in boundary]]
            next_point = np.roll(polygon, -1, axis=0)
            polygon_area = np.sum(polygon[:, 0] * next_point[:, 1] - polygon[:, 1] * next_point[:, 0])
            areas = _area(q[[[corner[v] for v in face] for face in faces]])
            need(areas.min() >= 1 and np.isclose(areas.sum(), polygon_area), 'unsafe chart projection')
        yield order, q


def _patches(xy, good_faces, size, count):
    """Find disjoint patches outside the original base-level sampling footprint."""
    w, h = size
    used = np.zeros((h, w), np.uint8)
    rounded = np.rint(xy).astype(np.int32)
    for f in good_faces:
        cv2.fillConvexPoly(used, rounded[f], 1)
    free = cv2.erode(1 - used, np.ones((STEP, STEP), np.uint8))
    spots = np.argwhere(free[14:-14:STEP, 14:-14:STEP]) * STEP + 14

    # Independently check the actual triangles, not only the rounded raster.
    # In texel-center coordinates, a patch's bilinear influence is contained
    # in its center bounds expanded by one texel; include a numerical margin.
    points = xy[good_faces]
    ends = np.roll(points, -1, axis=1)
    edges = ends - points
    sign = np.sign(_area(points))
    lo, hi = points.min(axis=1), points.max(axis=1)
    result = []
    margin = PATCH + 1.001
    for y, x in spots:
        low, high = np.array([x, y]) - margin, np.array([x, y]) + margin
        near = ((hi >= low) & (lo <= high)).all(axis=1)
        if near.any():
            # After the X/Y tests above, the remaining separating axes are the
            # triangle edge normals. Touching counts as occupied.
            corners = np.array([low, [high[0], low[1]], high, [low[0], high[1]]])
            offsets = corners - points[near, :, None, :]
            edge = edges[near, :, None, :]
            side = sign[near, None, None] * (edge[..., 0] * offsets[..., 1] - edge[..., 1] * offsets[..., 0])
            if not (side.max(axis=2) < -1e-8).any(axis=1).all():
                continue
        result.append((y, x))
        if len(result) == count:
            return result
    raise ValueError('not enough unused atlas patches')


def _paint(faces, positions, orig, pixels):
    uv = orig.copy()
    h, w = pixels.shape[:2]
    size = np.array([w, h])
    need(((orig >= 0) & (orig <= 1)).all(), 'wrapped UVs not safe for atlas placement')
    xyz = positions[faces].astype(float)
    need((np.cross(xyz[:, 1] - xyz[:, 0], xyz[:, 2] - xyz[:, 0]) != 0).any(1).all(),
         'degenerate geometry')
    st = orig[faces].astype(float)
    bad = np.abs(_area(st)) <= 1e-14
    need(bad.any(), 'no collapsed UV triangles')
    need((st[bad] == st[bad, :1]).all(), 'only point-collapsed UV triangles are safe to remap')
    fixed = np.unique(faces[bad])
    good_faces = faces[~bad]
    good = np.unique(good_faces)
    need(not np.intersect1d(fixed, good).size, 'collapsed face shares vertices with valid UVs')
    need(len(good), 'island lacks an exact-position color donor')
    charts = list(_charts(faces[bad]))
    xy = orig.astype(float) * size - .5
    spots = _patches(xy, good_faces, size, len(charts))

    wanted = {tuple(p) for p in positions[fixed]}
    donors = defaultdict(list)
    nearest = np.clip(np.rint(xy).astype(np.int32), (0, 0), size - 1)
    for i in good:
        key = tuple(positions[i])
        if key in wanted:
            x, y = nearest[i]
            donors[key].append(pixels[y, x])
    colors = {key: np.median(samples, axis=0) for key, samples in donors.items()}
    painted = pixels.copy()
    yy, xx = np.mgrid[-PATCH:PATCH + 1, -PATCH:PATCH + 1]
    grid = np.stack((xx, yy), axis=-1)
    for (ids, q), (y, x) in zip(charts, spots):
        uv[ids] = (q + [x + .5, y + .5]) / size
        rgb, locations = [], []
        for i, j in enumerate(ids):
            color = colors.get(tuple(positions[j]))
            if color is not None:
                rgb.append(color)
                locations.append(i)
        need(rgb, 'island lacks an exact-position color donor')
        weights = 1 / (.25 + ((grid[:, :, None, :] - q[locations]) ** 2).sum(-1))
        region = np.s_[y - PATCH:y + PATCH + 1, x - PATCH:x + PATCH + 1]
        painted[region] = np.rint((weights / weights.sum(2, keepdims=True)) @ np.asarray(rgb)).astype('uint8')
    keep = np.ones(len(orig), dtype=bool)
    keep[fixed] = False
    need(uv[keep].tobytes() == orig[keep].tobytes()
         and (_area(uv[faces[bad]].astype(float)) > 1e-14).all(), 'UV preservation or repair verification failed')
    return uv, painted, int(bad.sum()), len(charts)


def repair(src: Path, dst: Path) -> dict:
    """Write only a verified static paint GLB to a distinct destination."""
    src, dst = Path(src), Path(dst)
    need(src.resolve() != dst.resolve() and not (dst.exists() and dst.samefile(src)), 'source and destination alias')
    raw = src.read_bytes()
    a = Asset(raw)
    need(not (set(a.doc.get('extensionsUsed', ())) - {'KHR_materials_unlit'}), 'unsupported GLB extensions')
    faces, pos, orig, uv_id, iv = _layout(a)
    uv_view = a.doc['accessors'][uv_id]['bufferView']
    payload = {i: a.view(i)[0] for i in range(len(a.doc['bufferViews'])) if i not in (uv_view, iv)}
    png = a.view(iv)[0]
    # A 16-bit RGB PNG can look like ordinary RGB after Pillow downconverts it.
    need(bytes(png[12:16]) == b'IHDR' and png[24] == 8, 'expected 8-bit PNG atlas')
    with Image.open(io.BytesIO(png)) as pic:
        need(pic.format == 'PNG' and pic.mode in ('RGB', 'RGBA') and not pic.info,
             'expected plain 8-bit RGB(A) atlas')
        pixels = np.array(pic)
    uv, painted, count, islands = _paint(faces, pos, orig, pixels)
    candidate = _encode(a, uv, uv_id, iv, painted)
    b = Asset(candidate)
    f2, p2, u2, _, iv2 = _layout(b)
    need(faces.tobytes() == f2.tobytes() and pos.tobytes() == p2.tobytes()
         and all(b.view(i)[0] == data for i, data in payload.items()), 'geometry or other buffer view changed')
    need(uv.tobytes() == u2.tobytes(), 'serialized UV mismatch')
    with Image.open(io.BytesIO(b.view(iv2)[0])) as pic:
        need(np.array_equal(painted, np.asarray(pic)), 'serialized albedo mismatch')
    with tempfile.NamedTemporaryFile(dir=dst.parent, prefix='.uv37-', delete=False) as out:
        stage = Path(out.name)
        try:
            out.write(candidate)
        except BaseException:
            out.close()
            stage.unlink()
            raise
    try:
        stage.replace(dst)
    finally:
        stage.unlink(missing_ok=True)
    return dict(collapsed_triangles=count, islands=islands, source_sha256=hashlib.sha256(raw).hexdigest(),
                sha256=hashlib.sha256(candidate).hexdigest())
