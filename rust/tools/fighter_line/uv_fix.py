"""CPU-only repair for isolated point-collapsed UV charts in static Hunyuan paint GLBs.

repair(src, dst) returns a JSON-compatible receipt, or raises ValueError if the
mapping is unsafe/unnecessary. It never edits src. Only one indexed primitive,
one bound float UV set, and one embedded RGB(A) PNG albedo are supported. The
original indices and positions are never regenerated, welded, split or reordered.
"""
import hashlib
import io
import json
from pathlib import Path
import struct
import tempfile

import cv2
import numpy as np
from PIL import Image

from qa_assets.glb import Asset, item, need


PATCH = 10  # patch radius in texels; center spacing leaves a sampling gutter
STEP = 25


def _layout(a):
    d = a.doc
    need(len(d['meshes']) == 1 and len(d['meshes'][0]['primitives']) == 1,
         'expected a single paint primitive')
    prim = d['meshes'][0]['primitives'][0]
    need(prim.get('mode', 4) == 4 and 'indices' in prim and not prim.get('targets')
         and not prim.get('extensions') and not d.get('skins'), 'expected static indexed TRIANGLES')
    att = prim['attributes']
    material, _ = a.material(prim['material'])
    maps = material['maps']; need(set(maps) == {'baseColorTexture'}, 'expected only an albedo map')
    base = maps['baseColorTexture']; uv_id = att[base['uv']]
    need(base['uv'].startswith('TEXCOORD_') and set(att) <= {'POSITION', 'NORMAL', base['uv']}
         and len(set(att.values())) == len(att), 'unsupported or aliased vertex attributes')
    uv = a.array(uv_id, 'uv'); pos = a.array(att['POSITION'], 'position')
    idx = a.array(prim['indices'], 'index'); acc = d['accessors'][uv_id]
    need(uv.dtype == np.dtype('<f4') and len(uv) == len(pos), 'expected float UV per position')
    need(len(idx) % 3 == 0 and idx.max() < len(pos), 'invalid triangle indices')
    image = item(d['images'], base['image'])
    need(image.get('mimeType') == 'image/png' and 'bufferView' in image, 'expected embedded PNG')
    uv_view, image_view = acc['bufferView'], image['bufferView']
    need(uv_view != image_view and all(v.get('bufferView') not in (uv_view, image_view)
         for i,v in enumerate(d['accessors']) if i != uv_id) and all(
         v.get('bufferView') not in (uv_view, image_view) for i,v in enumerate(d['images']) if i != base['image']),
         'aliased UV or image view')
    ranges = sorted((v.get('byteOffset', 0), v.get('byteOffset', 0) + len(a.view(i)[0]))
                    for i, v in enumerate(d['bufferViews']))
    need(all(p[1] <= q[0] for p, q in zip(ranges, ranges[1:])), 'overlapping buffer views')
    return idx.reshape(-1, 3), pos, uv, uv_id, image_view


def _area(points):
    v, w = points[:,1] - points[:,0], points[:,2] - points[:,0]
    return v[:,0]*w[:,1] - v[:,1]*w[:,0]


def _charts(triangles):
    """Map isolated triangle fans/strips whose vertices form one simple boundary.

    Draw the boundary as a convex polygon. Same winding, nonzero area and area
    conservation reject folds, overlaps and non-disk topology. Unlike PCA this
    does not squash skinny 3-D faces into subpixel slivers.
    """
    adjacent = {}
    for i, face in enumerate(triangles.tolist()):
        for v in face:
            adjacent.setdefault(v, []).append(i)
    seen = set()
    for i in range(len(triangles)):
        if i in seen:
            continue
        stack = [i]; seen.add(i); faces = []
        while stack:
            face = triangles[stack.pop()].tolist(); faces.append(face)
            for v in face:
                for j in adjacent[v]:
                    if j not in seen:
                        stack.append(j); seen.add(j)
        edges = {}
        for x,y,z in faces:
            for u,v in ((x,y),(y,z),(z,x)):
                edges.setdefault(tuple(sorted((u,v))), []).append((u,v))
        border = []
        for edge in edges.values():
            if len(edge) == 1:
                border.append(edge[0]); continue
            need(len(edge) == 2 and edge[0] == edge[1][::-1], 'nonmanifold or folded chart')
        nxt = dict(border); verts = set(np.ravel(faces).tolist())
        need(len(border) == len(nxt) == len(verts) and set(nxt) == set(nxt.values()) == verts
             and len(faces) == len(verts)-2, 'chart is not a simple boundary-only disk')
        order = []; v = min(verts)
        for _ in verts:
            order.append(v); v = nxt[v]
        need(v == order[0] and len(set(order)) == len(verts), 'disconnected chart boundary')
        theta = 2*np.pi*np.arange(len(order))/len(order)
        q = 5*np.column_stack((np.cos(theta), np.sin(theta)))
        corner = {v:i for i,v in enumerate(order)}
        areas = _area(q[[[corner[v] for v in face] for face in faces]])
        polygon_area = 25*len(order)*np.sin(2*np.pi/len(order))
        need(areas.min() >= 1 and np.isclose(areas.sum(), polygon_area), 'unsafe chart projection')
        yield order, q


def _paint(f, pos, orig, pixels):
    uv = orig.copy(); h,w = pixels.shape[:2]; scale = np.array([w,h])
    need(((orig >= 0) & (orig <= 1)).all(), 'wrapped UVs not safe for atlas placement')
    xyz = pos[f].astype(float)
    need((np.cross(xyz[:,1]-xyz[:,0], xyz[:,2]-xyz[:,0]) != 0).any(1).all(), 'degenerate geometry')
    st = orig[f].astype(float); bad = abs(_area(st)) <= 1e-14
    need(bad.any(), 'no collapsed UV triangles')
    need((st[bad] == st[bad,:1]).all(), 'only point-collapsed UV triangles are safe to remap')
    need(not np.intersect1d(f[bad], f[~bad]).size, 'collapsed face shares vertices with valid UVs')
    charts = list(_charts(f[bad])); used = np.zeros((h,w), np.uint8)
    xy = np.rint(orig*scale-.5).astype(np.int32)
    for tri in f[~bad]:
        cv2.fillConvexPoly(used, xy[tri], 1)
    # 21x21 painted patches, a 2-texel conservative ring around valid chart
    # rasterization, plus atlas edge margin (safe for repeat/linear sampling).
    free = cv2.erode(1-used, np.ones((STEP,STEP), np.uint8))
    spots = np.argwhere(free[14:-14:STEP,14:-14:STEP])*STEP+14
    need(len(spots) >= len(charts), 'not enough unused atlas patches')
    wanted = {tuple(p) for p in pos[np.unique(f[bad])]}; donors = {}
    for i in np.unique(f[~bad]):
        key = tuple(pos[i]);
        if key in wanted:
            x,y = np.clip(xy[i], (0,0), scale-1)
            donors.setdefault(key, []).append(pixels[y,x])
    painted = pixels.copy(); yy,xx = np.mgrid[-PATCH:PATCH+1,-PATCH:PATCH+1]; grid = np.stack((xx,yy), -1)
    for (ids,q),(y,x) in zip(charts, spots):
        region = np.s_[y-PATCH:y+PATCH+1,x-PATCH:x+PATCH+1]
        need(not used[region].any(), 'occupied atlas patch')
        uv[ids] = (q + [x+.5,y+.5])/scale
        colors = [(i,np.median(donors[tuple(pos[j])],axis=0)) for i,j in enumerate(ids) if tuple(pos[j]) in donors]
        need(colors, 'island lacks an exact-position color donor')
        v, rgb = zip(*colors)
        weights = 1/(.25+((grid[:,:,None,:]-q[list(v)])**2).sum(-1))
        painted[region] = np.rint((weights/weights.sum(2,keepdims=True)) @ np.asarray(rgb)).astype('uint8')
    keep = np.ones(len(orig), bool); keep[np.unique(f[bad])] = False
    need(uv[keep].tobytes() == orig[keep].tobytes() and np.all(abs(_area(uv[f].astype(float))) > 1e-14),
         'UV preservation or repair verification failed')
    return uv, painted, int(bad.sum()), len(charts)


def _encode(a, uv, uv_id, image_view, painted):
    d = a.doc; acc = d['accessors'][uv_id]; view = d['bufferViews'][acc['bufferView']]
    binary = bytearray(a.bin)
    dest = np.ndarray(uv.shape, '<f4', binary, view.get('byteOffset',0)+acc.get('byteOffset',0),
                      (view.get('byteStride',8),4))
    dest[:] = uv; del dest
    stream = io.BytesIO(); Image.fromarray(painted).save(stream, 'PNG'); png = stream.getvalue()
    iv = d['bufferViews'][image_view]; start = iv.get('byteOffset',0); old = iv['byteLength']
    pad = (old-len(png)) % 4  # retain every other view's alignment and payload
    delta = len(png)+pad-old
    binary[start:start+old] = png + b'\0'*pad; iv['byteLength'] = len(png)
    for v in d['bufferViews']:
        if v.get('byteOffset',0) > start:
            v['byteOffset'] += delta
    d['buffers'][0]['byteLength'] = len(binary); binary += b'\0'*(-len(binary)%4)
    acc.update(min=uv.min(0).tolist(), max=uv.max(0).tolist())
    j = json.dumps(d, separators=(',',':'), allow_nan=False).encode(); j += b' '*(-len(j)%4)
    return struct.pack('<4sIII4s',b'glTF',2,28+len(j)+len(binary),len(j),b'JSON') + j + struct.pack('<I4s',len(binary),b'BIN\0') + binary


def repair(src: Path, dst: Path) -> dict:
    """Publish only a fully validated candidate to a distinct destination."""
    src, dst = Path(src), Path(dst)
    need(src.resolve() != dst.resolve() and not (dst.exists() and dst.samefile(src)), 'source and destination alias')
    raw = src.read_bytes(); a = Asset(raw)
    f, pos, orig, uv_id, iv = _layout(a)
    png = a.view(iv)[0]
    # Pillow exposes a 16-bit RGB PNG as mode RGB after downconversion. Check
    # IHDR before decoding so untouched texels can never lose precision.
    need(bytes(png[12:16]) == b'IHDR' and png[24] == 8, 'expected 8-bit PNG atlas')
    with Image.open(io.BytesIO(png)) as pic:
        need(pic.mode in ('RGB','RGBA') and not pic.info, 'expected plain 8-bit RGB(A) atlas')
        pixels = np.array(pic)
    uv, painted, count, islands = _paint(f, pos, orig, pixels)
    candidate = _encode(a, uv, uv_id, iv, painted)
    b = Asset(candidate); f2, p2, u2, _, iv2 = _layout(b)
    need(f.tobytes() == f2.tobytes() and pos.tobytes() == p2.tobytes(), 'geometry changed')
    need(uv.tobytes() == u2.tobytes(), 'serialized UV mismatch')
    with Image.open(io.BytesIO(b.view(iv2)[0])) as pic:
        need(np.array_equal(painted, np.asarray(pic)), 'serialized albedo mismatch')
    with tempfile.NamedTemporaryFile(dir=dst.parent, prefix='.uv-', delete=False) as out:
        stage = Path(out.name)
        try:
            out.write(candidate)
        except BaseException:
            out.close(); stage.unlink(); raise
    try:
        stage.replace(dst)
    finally:
        stage.unlink(missing_ok=True)
    return dict(collapsed_triangles=count, islands=islands, source_sha256=hashlib.sha256(raw).hexdigest(),
                sha256=hashlib.sha256(candidate).hexdigest())
