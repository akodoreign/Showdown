#!/usr/bin/env python3
"""Verify a native candidate from a fresh extraction, including asset-removal controls."""
import argparse
from contextlib import contextmanager
import hashlib
import os
from pathlib import Path
import re
import struct
import subprocess
import zipfile

from package_native_windows import LAUNCHER, MOTION, REPO, require_x64_pe, verify_zip


@contextmanager
def missing(path):
    held = path.with_name(path.name + '.held-for-smoke')
    path.rename(held)
    try:
        yield
    finally:
        held.rename(path)


def png_content(path):
    data = path.read_bytes()
    if data[:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack_from('>II', data, 16) != (800, 450):
        raise ValueError(f'not the expected 800x450 PNG: {path}')
    cursor = 8
    chunks = []
    while cursor < len(data):
        size, kind = struct.unpack_from('>I4s', data, cursor)
        if kind == b'IDAT':
            chunks.append(data[cursor + 8:cursor + 8 + size])
        if kind == b'IEND' and cursor + 12 == len(data) and chunks:
            return hashlib.sha256(b''.join(chunks)).hexdigest()
        cursor += size + 12
    raise ValueError(f'incomplete PNG: {path}')


def smoke(archive, commit, evidence, window):
    if os.name != 'nt' or evidence.is_relative_to(REPO):
        raise ValueError('run on Windows with evidence directory outside the checkout')
    receipt = verify_zip(archive, commit)
    evidence.mkdir(parents=True, exist_ok=False)
    package = evidence / 'Extracted Showdown'
    cwd = evidence / 'Unrelated CWD'
    cwd.mkdir()
    with zipfile.ZipFile(archive) as z:
        z.extractall(package)  # verify_zip has already enforced allowed regular member names.
    for name in (LAUNCHER, 'rokugan-app.exe'):
        require_x64_pe(package / name)
    env = {k: v for k, v in os.environ.items()
           if not k.upper().startswith('ROKUGAN_') and 'MOTION' not in k.upper()}
    env['LOCALAPPDATA'] = str(evidence / 'isolated-localappdata')
    assert not (cwd / 'assets').exists() and 'ROKUGAN_ROOT' not in env
    exe = package / LAUNCHER

    def run(label, flags, expected=0):
        result = subprocess.run([str(exe), *flags], env=env, cwd=cwd, capture_output=True,
                                text=True, encoding='utf-8', errors='replace', timeout=180)
        log = f'exit={result.returncode}\nstdout:\n{result.stdout}\nstderr:\n{result.stderr}'
        (evidence / f'{label}.log').write_text(log, encoding='utf-8')
        if result.returncode != expected:
            raise ValueError(f'{label} returned {result.returncode}, expected {expected}: {log}')
        return result

    def bout(label, frames):
        flags = ['--smoke-frames', str(frames), '--seed', '7', '--fighters', 'natsuko,haruki',
                 '--arena', 'kakita_garden', '--size', '800x450', '--png', f'{label}.png']
        result = run(label, flags)
        image = png_content(cwd / f'{label}.png')
        return result, image

    def no_fallback(result, allowed=()):
        unexpected = [line for line in result.stderr.splitlines()
                      if (line.startswith('app:') or 'fallback' in line.lower())
                      and not any(line.startswith(prefix) for prefix in allowed)]
        if unexpected:
            raise ValueError(f'positive smoke reported an asset/runtime failure: {unexpected}')

    complete, png = bout('match', 40000)
    no_fallback(complete)
    for proof in ('over=true', 'match_end=1', 'png 800x450'):
        if proof not in complete.stdout:
            raise ValueError(f'whole match lacks {proof}: {complete.stdout}')
    if not re.search(r'\bhit=[1-9][0-9]*', complete.stdout):
        raise ValueError(f'whole match reported no hits: {complete.stdout}')
    positive, positive_png = bout('control-intact', 600)
    no_fallback(positive)
    controls = (
        ('fighter', 'art/True3d/natsuko/natsuko_base.glb', 'fighter asset natsuko failed'),
        ('arena', 'assets/arenas/kakita_garden.glb', 'arena asset'),
        ('motion', MOTION + '/manifest.json', 'motion library:'),
    )
    for label, asset, marker in controls:
        with missing(package / asset):
            result, image = bout(f'control-without-{label}', 600)
        if marker not in result.stderr or image == positive_png:
            raise ValueError(f'{label} removal did not produce expected warning and pixel change: {result.stderr}')
    with missing(package / 'assets/sfx/sfx.json'):
        failed = run('control-without-audio-root', ['--help'], expected=1)
    if 'extract the entire ZIP' not in failed.stderr:
        raise ValueError('launcher failed to report missing packaged audio root')
    bad_flag = run('argument-exit-code', ['--packager-no-such-flag'], expected=2)
    if 'unknown argument' not in bad_flag.stderr:
        raise ValueError('launcher did not forward CLI argument')
    if window:
        result = run('window', ['--window-secs', '4', '--no-audio'])
        no_fallback(result, ('app: audio degraded to silent: no audio device attached', 'app: window '))
        if not re.search(r'\b[1-9][0-9]* frames\b', result.stdout):
            raise ValueError(f'window report has no live frames: {result.stdout}')
        print(result.stdout.strip())
    print(complete.stdout.strip())
    print(f'Passed packaged fighter, arena, motion and audio-root removal controls; match IDAT SHA-256 {png}')
    print(f'Verified {len(receipt["files"])} payload entries. Evidence: {evidence}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('zip', type=Path)
    parser.add_argument('--commit', required=True)
    parser.add_argument('--evidence', required=True, type=Path, help='new directory outside checkout')
    parser.add_argument('--window', action='store_true', help='also open a four-second native window')
    args = parser.parse_args()
    smoke(args.zip.resolve(), args.commit, args.evidence.resolve(), args.window)


if __name__ == '__main__':
    main()
