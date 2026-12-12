"""Downstream Showdown assembly-line QA. check() is strictly CPU-only."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw, PngImagePlugin

from qa_assets.cpu_preview import mark, sheet
from qa_assets.glb import Asset, need
from qa_assets.noon_layout import ANGLES, FRAME


MIN_TRIANGLES = 50_000
ALBEDO_SIZE = [4096, 4096]


def _job(job):
    fighter = job['fighter']
    need(isinstance(fighter, str) and fighter.isascii() and fighter.islower()
         and all(c.isalnum() or c in '_-' for c in fighter), 'expected lowercase fighter id')
    identity = {'fighter': fighter}
    for key in ('seed', 'item', 'version'):
        value = job[key]
        need(type(value) is int, f'job {key} must be int')
        identity[key] = value
    return identity


def _connectivity(packets):
    """Face islands by shared edges after exact world-position weld, independent of UVs.

    Weld across material primitives too; a corner-only contact is not a continuous surface.
    Never use an epsilon to bridge nearby but separate parts. Exclude degenerate faces.
    """
    points = np.concatenate([pos[tri[live]] for pos, tri, _, _, live in packets]).reshape(-1, 3)
    welded, inverse = np.unique(points, axis=0, return_inverse=True)
    faces = inverse.reshape(-1, 3)
    canonical = np.sort(faces, axis=1)
    duplicate_faces = len(faces) - len(np.unique(canonical, axis=0))
    edges = np.sort(faces[:, [(0, 1), (1, 2), (2, 0)]].reshape(-1, 2), axis=1)
    _, edge_id, counts = np.unique(edges, axis=0, return_inverse=True, return_counts=True)
    edge_id = edge_id.ravel()
    order = np.argsort(edge_id)
    shares = np.flatnonzero(edge_id[order[1:]] == edge_id[order[:-1]])
    parents = list(range(len(faces)))
    sizes = [1]*len(faces)

    def find(a):
        while parents[a] != a:
            parents[a] = parents[parents[a]]
            a = parents[a]
        return a

    for a, b in zip((order[shares]//3).tolist(), (order[shares+1]//3).tolist()):
        a, b = find(a), find(b)
        if a != b:
            if sizes[a] < sizes[b]:
                a, b = b, a
            parents[b] = a
            sizes[a] += sizes[b]
    components = sorted((sizes[i] for i, parent in enumerate(parents) if i == parent), reverse=True)
    return dict(component_count=len(components), component_triangles=components,
                welded_vertices=len(welded), duplicate_faces=duplicate_faces,
                boundary_edges=int(np.count_nonzero(counts == 1)),
                nonmanifold_edges=int(np.count_nonzero(counts > 2)))


def _publish(target, writer):
    """Publish complete evidence atomically; no partial PNG or success receipt."""
    with tempfile.NamedTemporaryFile(dir=target.parent, prefix=f'.{target.name}-', delete=False) as fp:
        staged = Path(fp.name)
        try:
            writer(fp)
        except BaseException:
            fp.close()
            staged.unlink()
            raise
    try:
        staged.replace(target)
    finally:
        staged.unlink(missing_ok=True)


def check(job: dict, folder: Path) -> dict:
    """Check paint.glb and publish QA evidence. A pass is technical, not visual approval."""
    folder = Path(folder).resolve()
    qa, preview = folder / 'qa.json', folder / 'preview.png'
    qa.unlink(missing_ok=True)  # A rerun starts without a consumable prior receipt.
    report = dict(status='fail', job=None, sha256=None, issues=[], triangles=0, surface_triangles=0,
                  materials=[], primitives=[], connectivity=None, views=[], preview=preview.name,
                  visual_approval=False)
    issues = report['issues']
    board = None
    try:
        report['job'] = _job(job)
        raw = (folder / 'paint.glb').read_bytes()
        report['sha256'] = hashlib.sha256(raw).hexdigest()
        packets, bounds = Asset(raw).inspect(report)
        if report['surface_triangles'] < MIN_TRIANGLES:
            issues.append(f'Expected at least {MIN_TRIANGLES} nondegenerate triangles; got {report["surface_triangles"]}')
        for material in report['materials']:
            size = material['maps']['baseColorTexture']['size']
            if size != ALBEDO_SIZE:
                issues.append(f'Material {material["index"]}: expected 4096x4096 embedded base color; got {size[0]}x{size[1]}')
        top = report['connectivity'] = _connectivity(packets)
        if top['component_count'] != 1:
            issues.append(f'Expected one edge-connected surface after UV-seam weld; got {top["component_count"]}')
        if top['duplicate_faces']:
            issues.append(f'{top["duplicate_faces"]} duplicate geometry triangles after UV-seam weld')
        board, report['views'] = sheet(packets, bounds)
        if any(v['covered_pixels'] == 0 for v in report['views']):
            issues.append('Empty CPU diagnostic view')
    except (OSError, ValueError, TypeError, KeyError, IndexError, AttributeError, SyntaxError,
            ArithmeticError, struct.error, Image.DecompressionBombError, RecursionError) as exc:
        issues.append(f'{type(exc).__name__}: {exc}')
    _publish(preview, lambda fp: mark(board, issues).save(fp, format='PNG'))
    if not issues:
        report['status'] = 'pass'
    _publish(qa, lambda fp: fp.write((json.dumps(report, indent=2, allow_nan=False)+'\n').encode('utf-8')))
    return report


def _blender_executable():
    override = os.environ.get('SHOWDOWN_BLENDER')
    if override:
        executable = shutil.which(override)
        if executable is None:
            raise FileNotFoundError(f'SHOWDOWN_BLENDER not executable: {override}')
        return executable
    known = (Path.home() / 'AppData/Local/Programs/Blender'
             / 'blender-5.3.0-windows-x64/blender.exe')
    if known.is_file():  # The pilot's installed build, when present.
        return str(known)
    executable = shutil.which('blender')
    if not executable:
        raise FileNotFoundError('Blender not found; set SHOWDOWN_BLENDER to its executable')
    return executable


def _noon_board(staging, identity, digest):
    header = 60
    board = Image.new('RGB', (len(ANGLES)*FRAME, FRAME+header), '#161a21')
    draw = ImageDraw.Draw(board)
    draw.text((10, 7), f'{identity["fighter"].upper()}  /  ITEM {identity["item"]}  /  VERSION {identity["version"]}'
                         '  /  01 - BALANCED NOON LIGHT  /  VISUAL REVIEW PENDING', fill='white')
    draw.text((10, 24), f'SEED {identity["seed"]}  /  GLB SHA-256: {digest}', fill='#c0cad9')
    for i, (name, _, label) in enumerate(ANGLES):
        path = staging / f'{name}.png'
        if not path.is_file():
            raise RuntimeError(f'missing Noon view: {name}')
        with Image.open(path) as img:
            need(img.format == 'PNG' and img.size == (FRAME, FRAME) and img.mode == 'RGBA'
                 and not getattr(img, 'is_animated', False), f'invalid Noon view: {name}')
            img.verify()
        with Image.open(path) as img:
            alpha = img.getchannel('A')
            box = alpha.getbbox()
            need(box is not None, f'empty Noon view: {name}')
            need(0 < box[0] and 0 < box[1] and box[2] < FRAME and box[3] < FRAME,
                 f'clipped Noon view: {name}')
            panel = Image.new('RGB', img.size, '#252d39')
            panel.paste(img, mask=alpha)
            board.paste(panel, (i*FRAME, header))
        draw.text((i*FRAME+10, 43), label, fill='#d4dded')
    meta = PngImagePlugin.PngInfo()
    meta.add_text('paint_sha256', digest)
    meta.add_text('job', json.dumps(identity, sort_keys=True))
    meta.add_text('yaw_degrees', ','.join(str(deg) for _, deg, _ in ANGLES))
    return board, meta


def render(job: dict, folder: Path) -> Path:
    """Render checked paint.glb via Blender; caller must hold the heavy queue lock.

    The board is an unsigned review candidate. No Blender work is done in check().
    """
    folder = Path(folder).resolve()
    source, target = folder / 'paint.glb', folder / 'noon.png'
    target.unlink(missing_ok=True)  # Failed retries must not leave a stale board.
    identity = _job(job)
    receipt = json.loads((folder / 'qa.json').read_text(encoding='utf-8'))
    need(receipt.get('status') == 'pass' and receipt.get('issues') == [] and receipt.get('job') == identity,
         'No matching passing CPU QA receipt')
    triangles = receipt.get('triangles')
    need(type(triangles) is int and triangles >= MIN_TRIANGLES, 'Invalid CPU QA triangle count')
    raw = source.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    need(receipt.get('sha256') == digest, 'paint.glb changed since CPU QA')
    script = Path(__file__).resolve().parent / 'qa_assets' / 'blender_noon.py'
    with tempfile.TemporaryDirectory(dir=folder, prefix='.noon-') as scratch:
        staging = Path(scratch)
        checked = staging / 'paint.glb'
        checked.write_bytes(raw)
        del raw
        command = [_blender_executable(), '--background', '--factory-startup', '--disable-autoexec',
                   '--python-exit-code', '1', '--python', str(script), '--',
                   str(checked), str(staging), str(triangles)]
        try:
            subprocess.run(command, check=True, timeout=1200, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace')
        except subprocess.CalledProcessError as exc:
            raise RuntimeError(f'Blender Noon render failed ({exc.returncode}):\n{(exc.stdout or "")[-3500:]}') from exc
        board, meta = _noon_board(staging, identity, digest)
    need(hashlib.sha256(source.read_bytes()).hexdigest() == digest, 'paint.glb changed during Noon render')
    _publish(target, lambda fp: board.save(fp, format='PNG', pnginfo=meta))
    return target
