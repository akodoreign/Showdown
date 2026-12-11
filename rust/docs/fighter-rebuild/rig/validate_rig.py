"""Read-only, bounded Showdown humanoid bind/weight gate. Python 3.10+."""
import argparse
import hashlib
import json
import math
import re
import struct
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ART = ROOT / 'art/True3d'
JSON_LIMIT = 4 * 1024 * 1024
BLOCK = 64 * 1024


def need(ok, message):
    if not ok:
        raise ValueError(message)


def exact(f, n):
    data = f.read(n)
    need(len(data) == n, 'truncated GLB')
    return data


def uint(x):
    need(type(x) is int and x >= 0, f'invalid nonnegative integer {x!r}')
    return x


def container(f):
    f.seek(0)
    magic, version, length = struct.unpack('<4sII', exact(f, 12))
    need(magic == b'glTF' and version == 2, 'expected GLB v2')
    need(length == f.seek(0, 2), 'incorrect GLB length')
    f.seek(12)
    size, tag = struct.unpack('<I4s', exact(f, 8))
    need(tag == b'JSON' and size % 4 == 0 and size <= JSON_LIMIT, 'invalid/oversize JSON chunk')
    g = json.loads(exact(f, size).decode('utf-8'))
    size, tag = struct.unpack('<I4s', exact(f, 8))
    start = f.tell()
    need(tag == b'BIN\0' and size % 4 == 0 and start + size == length, 'expected single embedded BIN chunk')
    need(g['asset']['version'] == '2.0' and len(g['buffers']) == 1 and 'uri' not in g['buffers'][0], 'expected glTF 2.0 embedded buffer')
    need(0 <= size - uint(g['buffers'][0]['byteLength']) <= 3, 'buffer length mismatch')
    return g, start


# Match the checked-in Rust table, not the node order of one installed fighter.
def contract():
    src = (ROOT / 'rust/crates/scene/src/mixamo.rs').read_text(encoding='utf-8')
    tab = src.split('pub const BONES:', 1)[1].split('];', 1)[0]
    bones = {b: p or None for b, p in re.findall(r'\("(\w+)", (?:None|Some\("(\w+)"\))\)', tab)}
    need(len(bones) == 65, 'unable to read 65 distinct bones from mixamo.rs')
    return bones


BONES = contract()
ENDS = {'HeadTop_End', 'LeftToe_End', 'RightToe_End'}
IDENT = tuple(int(i % 5 == 0) for i in range(16))
WEIGHT_EPS, BIND_EPS = 1e-6, 1e-5


def canonical(name):
    return re.sub(r'^mixamorig[0-9]*:?', '', name) or name


def mul(a, b):
    return tuple(sum(a[k*4+r]*b[c*4+k] for k in range(4)) for c in range(4) for r in range(4))


def local(n):
    def vector(a, size):
        need(len(a) == size and all(type(x) in (float, int) and math.isfinite(x) for x in a), 'invalid transform')
        return a
    if 'matrix' in n:
        need(not any(k in n for k in ('translation', 'rotation', 'scale')), 'matrix and TRS on same node')
        return vector(n['matrix'], 16)
    x,y,z,w = vector(n.get('rotation', [0,0,0,1]), 4)
    need(abs(x*x+y*y+z*z+w*w-1) <= 1e-5, 'non-unit rest quaternion')
    a,b,c = vector(n.get('scale', [1,1,1]), 3)
    t = vector(n.get('translation', [0,0,0]), 3)
    return ((1-2*(y*y+z*z))*a, 2*(x*y+w*z)*a, 2*(x*z-w*y)*a, 0,
            2*(x*y-w*z)*b, (1-2*(x*x+z*z))*b, 2*(y*z+w*x)*b, 0,
            2*(x*z+w*y)*c, 2*(y*z-w*x)*c, (1-2*(x*x+y*y))*c, 0, *t, 1)


def forest(nodes):
    parents = {}
    for i,n in enumerate(nodes):
        for j in n.get('children', []):
            need(uint(j) < len(nodes) and j not in parents, f'invalid/repeated child {j} at node {i}')
            parents[j] = i
    worlds = {}
    stack = [(i, IDENT) for i in range(len(nodes)) if i not in parents]
    while stack:
        i, base = stack.pop()
        worlds[i] = mul(base, local(nodes[i]))
        stack.extend((c, worlds[i]) for c in nodes[i].get('children', []))
    need(len(worlds) == len(nodes), 'cycle in node hierarchy')
    return parents, worlds


class Access:
    """Descriptor only. Two interleaved attribute readers can share one handle."""
    def __init__(self, g, idx, shape, types, normalized=False):
        a = g['accessors'][uint(idx)]
        ct = a['componentType']
        need(ct in types and a['type'] == shape and 'sparse' not in a, f'accessor {idx}: unsupported format/sparse')
        need(a.get('normalized', False) is (normalized and ct != 5126), f'accessor {idx}: invalid normalized flag')
        self.ct, self.count = ct, uint(a['count'])
        v = g['bufferViews'][uint(a['bufferView'])]
        need(v['buffer'] == 0 and not v.get('extensions'), f'accessor {idx}: unsupported view')
        self.fmt = struct.Struct('<' + str({'MAT4':16, 'VEC4':4, 'VEC3':3}[shape]) + {5121:'B',5123:'H',5126:'f'}[ct])
        self.stride = uint(v.get('byteStride', self.fmt.size))
        self.offset = uint(v.get('byteOffset', 0)) + uint(a.get('byteOffset', 0))
        length = uint(v['byteLength'])
        need(self.count and self.fmt.size <= self.stride <= 252 and ('byteStride' not in v or self.stride % 4 == 0), f'accessor {idx}: count/stride')
        need(v.get('byteOffset', 0) + length <= g['buffers'][0]['byteLength'] and
             a.get('byteOffset', 0) + (self.count-1)*self.stride + self.fmt.size <= length, f'accessor {idx}: out of bounds')

    def rows(self, f, start):
        per = BLOCK // self.stride
        for i in range(0, self.count, per):
            n = min(per, self.count - i)
            f.seek(start + self.offset + i*self.stride)
            block = exact(f, (n-1)*self.stride + self.fmt.size)
            for j in range(n):
                yield self.fmt.unpack_from(block, j*self.stride)


def inspect(f, g, start, strict=True):
    nodes = g['nodes']
    parents, worlds = forest(nodes)
    issues = {}
    report = {'skins': [], 'primitives': [], 'issues': issues}

    def issue(code, example):
        entry = issues.setdefault(code, {'count': 0, 'examples': []})
        entry['count'] += 1
        if len(entry['examples']) < 5:
            entry['examples'].append(example)

    palettes = []
    for si, skin in enumerate(g['skins']):
        joints = skin['joints']
        names = [nodes[uint(j)].get('name', '') for j in joints]
        canon = list(map(canonical, names))
        by_node = dict(zip(joints, canon))
        palettes.append(canon)
        seen = set(canon)
        expected = set(BONES) if seen & ENDS else set(BONES) - ENDS
        form = 'Full' if seen == set(BONES) else 'NoEnds' if seen == set(BONES)-ENDS else 'invalid'
        info = {'skin': si, 'joints': len(joints), 'form': form, 'max_bind_error': None}
        report['skins'].append(info)
        for name in sorted(expected - seen): issue('missing', f'skin {si}: {name}')
        for name in sorted(seen - set(BONES)): issue('extra', f'skin {si}: {name}')
        for name,n in Counter(canon).items():
            if n > 1: issue('duplicate', f'skin {si}: {name} x{n}')
        if strict and form != 'Full': issue('release_form', f'skin {si}: {form}; require all 65')
        for j, raw, name in zip(joints, names, canon):
            if strict and raw != 'mixamorig:' + name: issue('release_name', f'skin {si} node {j}: {raw}')
            parent = by_node.get(parents.get(j))
            if name in BONES and BONES[name] != parent:
                issue('parent', f'skin {si} node {j} {name}: expected {BONES[name]}, got {parent}')
        if 'skeleton' in skin:
            root = uint(skin['skeleton'])
            hips = next((j for j,n in zip(joints,canon) if n == 'Hips'), None)
            while hips is not None and hips != root: hips = parents.get(hips)
            if hips is None: issue('skeleton_root', f'skin {si}: node {root} not Hips or its ancestor')
        if 'inverseBindMatrices' not in skin:
            issue('inverse_bind', f'skin {si}: no explicit inverseBindMatrices')
            continue
        ib = Access(g, skin['inverseBindMatrices'], 'MAT4', (5126,))
        if ib.count != len(joints):
            issue('inverse_bind', f'skin {si}: {ib.count} matrices for {len(joints)} palette slots')
            continue
        info['max_bind_error'] = 0.0
        for k,(mat,j) in enumerate(zip(ib.rows(f,start),joints)):
            prod = mul(worlds[j], mat)
            err = max(abs(a-b) for a,b in zip(prod, IDENT)) if all(map(math.isfinite,prod)) else math.inf
            if math.isfinite(err): info['max_bind_error'] = max(info['max_bind_error'], err)
            if err > BIND_EPS: issue('inverse_bind', f'skin {si} palette {k} {canon[k]}: identity residual {err:.9g}')

    roots = g['scenes'][uint(g.get('scene', 0))]['nodes']
    need(all(uint(i) < len(nodes) and i not in parents for i in roots), 'invalid default scene roots')
    active = set()
    stack = list(roots)
    while stack:
        i = stack.pop()
        if i not in active:
            active.add(i)
            stack.extend(nodes[i].get('children', []))
    if not any('skin' in nodes[i] for i in active): issue('default_scene', 'no skinned node reachable in default scene')
    for ni,n in enumerate(nodes):
        if 'skin' not in n:
            if 'mesh' in n:
                for pi,prim in enumerate(g['meshes'][uint(n['mesh'])]['primitives']):
                    if any(k.startswith(('WEIGHTS_', 'JOINTS_')) for k in prim['attributes']):
                        issue('unbound_weights', f"node {ni} mesh {n['mesh']} primitive {pi}: weights/joints but no skin")
            continue
        si, mi = uint(n['skin']), uint(n['mesh'])
        palette = palettes[si]
        if ni in active and not set(g['skins'][si]['joints']) <= active:
            issue('default_scene', f'node {ni}: skin {si} has joints outside default scene')
        prims = g['meshes'][mi]['primitives']
        need(prims, f'empty skinned mesh {mi}')
        for pi,prim in enumerate(prims):
            where = f'node {ni} mesh {mi} primitive {pi}'
            attr = prim['attributes']
            extra = sorted(k for k in attr if k.startswith(('WEIGHTS_', 'JOINTS_')) and k not in ('JOINTS_0','WEIGHTS_0'))
            if extra: issue('extra_set', f'{where}: {extra} outside four-slot native contract')
            p = Access(g, attr['POSITION'], 'VEC3', (5126,))
            ja = Access(g, attr['JOINTS_0'], 'VEC4', (5121,5123))
            wa = Access(g, attr['WEIGHTS_0'], 'VEC4', (5121,5123,5126), True)
            need(ja.count == wa.count == p.count, f'{where}: POSITION/JOINTS/WEIGHTS count mismatch')
            scale = {5121:255, 5123:65535, 5126:1}[wa.ct]
            stats = {'node':ni,'mesh':mi,'primitive':pi,'skin':si,'vertices':p.count,'max_sum_error':0.0,'max_influences':0}
            report['primitives'].append(stats)
            for v,(js,ws) in enumerate(zip(ja.rows(f,start),wa.rows(f,start))):
                if max(js) >= len(palette): issue('joint_index', f'{where} vertex {v}: {js} outside {len(palette)} joints')
                if not all(math.isfinite(w) and 0 <= w <= scale for w in ws): issue('weight_range', f'{where} vertex {v}: {ws} (scale {scale})')
                err = abs(sum(ws)/scale-1)
                if math.isfinite(err): stats['max_sum_error'] = max(stats['max_sum_error'], err)
                if not err <= WEIGHT_EPS: issue('weight_sum', f'{where} vertex {v}: sum={sum(ws)/scale:.9g}')
                used = [j for j,w in zip(js,ws) if w > 0]
                if len(set(used)) < len(used): issue('duplicate_influence', f'{where} vertex {v}: {used}')
                if any(j < len(palette) and palette[j] in ENDS for j in used): issue('weighted_end', f'{where} vertex {v}: {[palette[j] for j in used if j < len(palette) and palette[j] in ENDS]}')
                stats['max_influences'] = max(stats['max_influences'], len(used))
    need(report['primitives'], 'no skinned mesh primitives')
    return report


def audit_file(path, identifier, expected, strict):
    row = {'id': identifier, 'path': path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else str(path),
           'receipt_sha256': expected, 'issues': {}}
    try:
        with path.open('rb') as f:
            h = hashlib.sha256()
            while block := f.read(BLOCK): h.update(block)
            row.update(sha256=h.hexdigest(), bytes=f.tell())
            doc, start = container(f)
            row.update(inspect(f, doc, start, strict))
    except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError, OverflowError, RecursionError) as exc:
        row['issues']['unreadable_or_unsupported'] = {'count': 1, 'examples': [f'{type(exc).__name__}: {exc}']}
    if expected is not None and expected != row.get('sha256'):
        row['issues']['receipt_hash'] = {'count': 1, 'examples': [f"expected {expected}; observed {row.get('sha256')}"]}
    row['passed'] = not row['issues']
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('glb', type=Path, nargs='*', help='candidates; omit to scan the installed roster receipt')
    parser.add_argument('--runtime-names', action='store_true', help='permit the 62-no-ends form and runtime name aliases (not release acceptance)')
    parser.add_argument('--report', type=Path, help='write JSON to a NEW file instead of stdout')
    args = parser.parse_args()
    if args.glb:
        inputs = [(p.resolve(), p.stem, None) for p in args.glb]
    else:
        roster = json.loads((ART/'roster-receipt.json').read_text(encoding='utf-8'))['fighters']
        inputs = [(ART/x['file'], x['id'], x['glb_sha256']) for x in roster]
        need(inputs and len(set(i for _,i,_ in inputs)) == len(inputs), 'empty or duplicate fighter IDs in receipt')
        need(all(isinstance(h,str) and re.fullmatch('[0-9a-f]{64}',h) for _,_,h in inputs), 'invalid receipt hash')
    rows = [audit_file(p,i,h,not args.runtime_names) for p,i,h in inputs]
    text = json.dumps({'schema':1,'profile':'runtime-names' if args.runtime_names else 'release-names',
                       'bind_tolerance':BIND_EPS,'weight_sum_tolerance':WEIGHT_EPS,'models':rows}, indent=2, allow_nan=False)
    if args.report:
        with args.report.open('x',encoding='utf-8',newline='\n') as out: print(text,file=out)
    else: print(text)
    return 0 if all(r['passed'] for r in rows) else 1


if __name__ == '__main__':
    raise SystemExit(main())
