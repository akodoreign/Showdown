"""Record the Showdown character decal gate with Rust Anything, then replay Rust."""
import argparse
import copy
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile

REPO = Path(__file__).resolve().parents[2]
ORIGINAL = Path('tools/playtest/decal-v2-character.mjs')
ART = Path('art/True3d/decal-v2/character')
MANIFEST = ART / 'placements.json'
TITLE = '32 distinct original character choices are bound to native body projections'
# The TAP stack identifies the failing assertion, not just a nonzero exit.
RULES = {9: 'manifest-missing', 10: 'manifest-json', 13: 'body-pin',
         15: 'body-digest', 16: 'glb-json', 18: 'body-skin', 20: 'default',
         22: 'option-id', 23: 'atlas-digest', 24: 'dimensions', 25: 'coverage',
         26: 'meshes', 27: 'primitive-material', 28: 'cell-pin', 29: 'field-digest',
         30: 'eligible-coverage', 32: 'basis', 35: 'option-count'}
EDITS = {
    'atlas-digest': ('atlasSha256', '0' * 64),
    'dimensions': ('width', 0),
    'coverage': ('coverage', .45),
    'meshes': ('meshes', ['WrongMesh']),
    'primitive-material': ('material', 999),
    'cell-pin': ('cellSha256', 'A' * 64),
    'field-digest': ('fieldSha256', '0' * 64),
    'eligible-coverage': ('eligibleCoverage', 1.01),
    'basis': ('down', [1, 0, 0]),
}
CASES = ('installed', 'manifest-missing', 'manifest-json', 'body-pin', 'body-digest',
         'glb-json', 'body-skin', 'default', 'option-id', *EDITS, 'option-count')


def fixture(base, name, manifest, inputs):
    for p in inputs:
        dest = base / p
        dest.parent.mkdir(parents=True, exist_ok=True)
        try:
            os.link(REPO / p, dest)
        except OSError:
            shutil.copyfile(REPO / p, dest)
    if name == 'manifest-missing':
        return
    if name == 'installed':
        shutil.copyfile(REPO / MANIFEST, base / MANIFEST)
        return
    if name == 'manifest-json':
        (base / MANIFEST).write_text('{', encoding='utf-8')
        return
    doc = copy.deepcopy(manifest)
    actor = doc['actors']['natsuko']
    option_id = next(iter(actor['options']))
    option = actor['options'][option_id]
    if name in EDITS:
        key, value = EDITS[name]
        option[key] = value
    elif name == 'body-pin':
        actor['body'] = 'A' * 64
    elif name == 'body-digest':
        actor['body'] = '0' * 64
    elif name in ('glb-json', 'body-skin'):
        body = base / 'art/True3d' / actor['file']
        raw = body.read_bytes()
        length, = struct.unpack_from('<I', raw, 12)
        if name == 'glb-json':
            chunk = b'}' + b' ' * (length - 1)
        else:
            tree = json.loads(raw[20:20 + length])
            node = next(n for n in tree['nodes'] if n['name'] == 'Body_Base')
            node['skin'] = -1
            chunk = json.dumps(tree, separators=(',', ':')).encode()
            chunk += b' ' * (-len(chunk) % 4)
        glb = bytearray(raw[:20]) + chunk + raw[20 + length:]
        struct.pack_into('<II', glb, 8, len(glb), len(chunk))
        # Never write through the fixture's hard link to the checkout.
        body.unlink()
        body.write_bytes(glb)
        actor['body'] = sha256(glb).hexdigest()
    elif name == 'default':
        actor['default'] = 'missing-option'
    elif name == 'option-id':
        actor['options']['wrong-fighter-binding'] = actor['options'].pop(option_id)
        actor['default'] = 'off'
    elif name == 'option-count':
        actor['options'].pop(option_id)
        actor['default'] = 'off'
    else:
        raise ValueError(name)
    (base / MANIFEST).write_text(json.dumps(doc), encoding='utf-8')


def probe(kind, case):
    work = Path(__file__).resolve().parent
    root = work / 'fixtures' / case
    if kind == 'original':
        result = subprocess.run(['node', '--test', '--test-reporter=tap', ORIGINAL],
                                cwd=root, capture_output=True, text=True, encoding='utf-8')
        if result.returncode == 0 and f'ok 1 - {TITLE}' in result.stdout and not result.stderr:
            print('PASS')
            return 0
        line = re.search(r'decal-v2-character\.mjs:(\d+):\d+', result.stdout.split('stack: |', 1)[-1])
        if (result.returncode == 1 and f'not ok 1 - {TITLE}' in result.stdout
                and line and int(line[1]) in RULES and not result.stderr):
            print('REJECT ' + RULES[int(line[1])])
            return 1
    elif kind == 'rust':
        exe = work / ('candidate.exe' if os.name == 'nt' else 'candidate')
        result = subprocess.run([exe], cwd=root, capture_output=True, text=True, encoding='utf-8')
        if result.returncode == 0 and result.stdout == TITLE + '\n' and not result.stderr:
            print('PASS')
            return 0
        rule = re.fullmatch(r'([a-z-]+): [^\n]+\n', result.stderr)
        if result.returncode == 1 and not result.stdout and rule and rule[1] in RULES.values():
            print('REJECT ' + rule[1])
            return 1
    else:
        raise ValueError(kind)
    print(f'Unexpected {kind} result for {case}: {result!r}', file=sys.stderr)
    return 2


def run(args):
    rust_anything, binary, scratch = (p.resolve() for p in (args.rust_anything, args.binary, args.scratch))
    if scratch.is_relative_to(REPO):
        raise ValueError('scratch must be outside the checkout')
    version = subprocess.check_output([rust_anything, '--version'], text=True).strip()
    if version != 'rust-anything 5.1.1':
        raise ValueError(f'expected Rust Anything 5.1.1, got {version!r}')
    manifest = json.loads((REPO / MANIFEST).read_bytes())
    bodies = [Path('art/True3d') / row['file'] for row in manifest['actors'].values()]
    if any(not path.is_relative_to('art/True3d') or '..' in path.parts for path in bodies):
        raise ValueError('expected checkout-relative body files')
    inputs = {ORIGINAL, *bodies, *(p.relative_to(REPO) for p in (REPO / ART).rglob('*')
                                  if p.is_file() and p.relative_to(REPO) != MANIFEST)}
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='character-decal-parity-', dir=scratch) as tmp:
        work = Path(tmp)
        for case in CASES:
            fixture(work / 'fixtures' / case, case, manifest, inputs)
        if not args.record_only:
            shutil.copy2(binary, work / ('candidate.exe' if os.name == 'nt' else 'candidate'))
        shutil.copyfile(__file__, work / 'adapter.py')
        (work / 'inputs.jsonl').write_text(''.join(
            json.dumps({'name': case, 'args': [case]}) + '\n' for case in CASES), encoding='utf-8')
        py = Path(sys.executable).as_posix()
        subprocess.run([rust_anything, 'app', 'record', '.', '--inputs', 'inputs.jsonl',
                        '--no-traps', '--', py, 'adapter.py', 'original'], cwd=work, check=True)
        for case in CASES:
            captures = work / 'rust/app-cases'
            expected = 'PASS' if case == 'installed' else 'REJECT ' + case
            actual = (captures / f'{case}.stdout').read_text(encoding='utf-8').strip()
            stderr = (captures / f'{case}.stderr').read_text(encoding='utf-8')
            if actual != expected or stderr:
                raise RuntimeError(f'{case}: expected {expected!r}, got {actual!r} / {stderr!r}')
        subprocess.run([rust_anything, 'app', 'replay', '.'], cwd=work, check=True)
        if not args.record_only:
            build = shlex.join([py, 'adapter.py', 'rust'])
            subprocess.run([rust_anything, 'app', 'replay', '.', '--build', build], cwd=work, check=True)
        print(f'Checked {len(CASES)} cases: installed checkout + {len(CASES) - 1} isolated negative fixtures.')


if __name__ == '__main__':
    if Path(__file__).name == 'adapter.py':
        sys.exit(probe(*sys.argv[1:]))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--rust-anything', required=True, type=Path)
    parser.add_argument('--scratch', required=True, type=Path)
    parser.add_argument('--record-only', action='store_true', help='verify the JS baseline without a Rust binary')
    run(parser.parse_args())
