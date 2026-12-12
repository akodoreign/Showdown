"""CPU-only unlit diagnostic, adapted from Review28/cpu_sheet.py."""
import numpy as np
from PIL import Image, ImageDraw

from .noon_layout import ANGLES

BACKGROUND = (37, 41, 48)


def wrap(s, mode):
    if mode == 10497:
        return s % 1
    if mode == 33648:
        return 1 - abs(s % 2 - 1)
    return np.clip(s, 0, 1)


def draw_mesh(frame, depth, verts, tri, uv, paint, size):
    texture, factor, modes, cutoff = paint
    points = verts[tri]
    low = np.clip(np.ceil(points[:, :, :2].min(1)-.5).astype(int), 0, size)
    high = np.clip(np.floor(points[:, :, :2].max(1)-.5).astype(int)+1, 0, size)
    width, height = (high-low).T
    a, b, c = points.transpose(1, 0, 2)
    ab, ac = b-a, c-a
    det = ab[:, 0]*ac[:, 1]-ab[:, 1]*ac[:, 0]
    counts = width * height * (abs(det) > 1e-10)
    ends = counts.cumsum()
    if not len(ends):
        return
    # Bound working memory by candidate pixels, not draw size / triangle count.
    for first in range(0, int(ends[-1]), 131072):
        samples = np.arange(first, min(first+131072, int(ends[-1])))
        ids = np.searchsorted(ends, samples, side='right')
        off = samples - (ends[ids]-counts[ids])
        x, y = low[ids, 0]+off % width[ids], low[ids, 1]+off // width[ids]
        dx, dy = x+.5-a[ids, 0], y+.5-a[ids, 1]
        u = (dx*ac[ids, 1]-dy*ac[ids, 0])/det[ids]
        v = (ab[ids, 0]*dy-ab[ids, 1]*dx)/det[ids]
        inside = (u >= -1e-10) & (v >= -1e-10) & (u+v <= 1+1e-10)
        ids, u, v, x, y = (s[inside] for s in (ids, u, v, x, y))
        z = a[ids, 2]+u*ab[ids, 2]+v*ac[ids, 2]
        pixel = y*size+x
        nearer = z > depth[pixel]
        ids, u, v, z, pixel = (s[nearer] for s in (ids, u, v, z, pixel))
        if not len(ids):
            continue
        t = uv[tri[ids]]
        st = t[:, 0]+(t[:, 1]-t[:, 0])*u[:, None]+(t[:, 2]-t[:, 0])*v[:, None]
        h, w = texture.shape[:2]
        tx = np.minimum((wrap(st[:, 0], modes[0])*w).astype(int), w-1)
        ty = np.minimum((wrap(st[:, 1], modes[1])*h).astype(int), h-1)
        rgba = texture[ty, tx]
        solid = rgba[:, 3]*(factor[3]/255) >= cutoff
        rgba, z, pixel = (s[solid] for s in (rgba, z, pixel))
        np.maximum.at(depth, pixel, z)
        won = z == depth[pixel]
        rgb = rgba[won, :3]
        if not np.all(factor[:3] == 1):
            rgb = rgb/255.
            linear = np.where(rgb <= .04045, rgb/12.92, ((rgb+.055)/1.055)**2.4)*factor[:3]
            rgb = np.rint(255*np.where(linear <= .0031308, 12.92*linear, 1.055*linear**(1/2.4)-.055))
        frame[pixel[won]] = rgb


def sheet(meshes, bounds, size=320):
    lo, hi = bounds
    span, center = hi-lo, lo+(hi-lo)*.5
    scale = .9*size/max(span[1], np.hypot(span[0], span[2]))
    out = Image.new('RGB', (len(ANGLES)*size, size+46), (23, 26, 32))
    draw, views = ImageDraw.Draw(out), []
    for i, (key, degrees, label) in enumerate(ANGLES):
        yaw = np.deg2rad(degrees)
        c, s = np.cos(yaw), np.sin(yaw)
        depth = np.full(size*size, -np.inf)
        frame = np.full((size*size, 3), BACKGROUND, dtype=np.uint8)
        for pos, tri, uv, paint, live in meshes:
            x, y, z = (pos-center).T
            screen = np.column_stack((size/2+(c*x-s*z)*scale, size/2-y*scale, x*s+z*c))
            draw_mesh(frame, depth, screen, tri[live], uv, paint, size)
        views.append(dict(view=key, yaw_degrees=degrees, covered_pixels=int(np.isfinite(depth).sum())))
        out.paste(Image.fromarray(frame.reshape(size, size, 3)), (i*size, 46))
        draw.text((i*size+8, 29), label, fill='white')
    return out, views


def mark(board, issues):
    if board is None:
        board = Image.new('RGB', (1000, 100), BACKGROUND)
        reason = (issues[0] if issues else 'Unknown failure').replace('\n', ' ')
        ImageDraw.Draw(board).text((12, 38), f'No renderable mesh: {reason[:120]}', fill='white')
    heading = 'CPU UNLIT DIAGNOSTIC  /  ' + ('TECHNICAL FAIL' if issues else 'TECHNICAL PASS')
    ImageDraw.Draw(board).text((8, 6), heading + '  /  NOT VISUAL APPROVAL',
                               fill='#ff9d91' if issues else 'white')
    return board
