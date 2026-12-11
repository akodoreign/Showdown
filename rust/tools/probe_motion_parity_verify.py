#!/usr/bin/env python3
"""Motion parity artifact verification; standard library only, no repository writes."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256, file_digest
from pathlib import Path
import gzip
import json
import sys


def digest(path):
    with path.open('rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()


def read(path):
    return json.loads(path.read_text(encoding='utf-8'))


def seal_native(path):
    rig = read(path)
    body = digest(Path(rig['bodySource']))
    assert body == rig['expectedOracleBodySha256'], 'native selected a different GLB than the reference witness'
    rig['bodySha'] = body
    rig['bindSha'] = sha256(json.dumps(rig['nodes'], separators=(',', ':'), sort_keys=True).encode()).hexdigest()
    path.write_text(json.dumps(rig, indent=2) + '\n', encoding='utf-8')
    print(f'native body SHA-256: {body}; bind SHA-256: {rig["bindSha"]}')


def extract(directory, actor, route, output):
    with gzip.open(directory / f'{actor}.jsonl.gz', 'rb') as source, output.open('wb') as dest:
        needle = f'"scenario_id":"{actor}/{route}/'.encode()
        n = 0
        for line in source:
            if line.startswith(b'{' + needle):
                dest.write(line)
                n += 1
    assert n, 'empty extraction'
    print(f'{output}: {n} frames')


def verify(directory, archive, adapter=None):
    index = read(directory / 'motions-index.json')
    for path, claimed in index['pins'].items():
        assert digest(archive / path) == claimed, f'stale source/asset: {path}'
    if adapter:
        assert digest(adapter) == index['adapterSha'], 'different probe adapter bytes'
    actors = [s['fighter'] for s in index['status']]
    assert len(actors) == len(set(actors)), 'duplicate fighter status'
    declared = {c['scenario_id']: c for c in index['cases']}
    assert len(declared) == len(index['cases']), 'duplicate scenario IDs'
    total, n_joints = 0, 0
    complete = Counter()
    vector_hashes = index.get('vectorSha256')
    gallery = index['format']['plane'] == 'js-training-motion-browser-cpu'
    if vector_hashes is not None:
        actual = {p.name for p in directory.glob('*.jsonl.gz')}
        assert actual == set(vector_hashes), 'vector files differ from their receipt'
        for name, want in vector_hashes.items():
            assert digest(directory / name) == want, f'vector SHA mismatch: {name}'
    for trace in sorted(directory.glob('*.jsonl.gz')):
        actor = trace.name.split('.')[0]
        rig = read(directory / f'rig-{actor}.json')
        assert rig['bodySha'] == digest(archive / rig['source']), f'{actor} body SHA'
        assert not rig['issues'], (actor, rig['issues'])
        for i, n in enumerate(rig['nodes']):
            assert n['parent'] is None or 0 <= n['parent'] < i
        assert len(rig['jointOrder']) == sum(n['joint'] for n in rig['nodes'])
        prev_case, prev_wall, prev_sim = None, None, None
        with gzip.open(trace, 'rb') as stream:
            for raw in stream:
                # The first fields are deliberately fixed; parse metadata only
                # to reconcile every frame without allocating every TRS. JS
                # rejects nonfinite vectors; Rust verifies FK separately.
                meta, sep, packed = raw.partition(b',"rotations":' if gallery else b',"nodes":')
                assert sep and packed.endswith(b']}\n'), trace
                assert packed.count(b'],[') == len(rig['nodes']), trace
                f = json.loads(meta + b'}')
                case = f['scenario_id']
                assert case in declared and f['actor_slot'] == declared[case]['actor_slot']
                wall, sim = f['wall_tick'], f['sim_tick']
                assert type(wall) is type(sim) is int and 0 <= sim <= wall
                assert f['source'] and all(s['provider'] and s['source'] is not None for s in f['source'])
                assert f['facing'] in (-1, 1)
                c = declared[case]
                if gallery:
                    assert wall == complete[case] and sim == 0 and c['facings'] == [f['facing']]
                    assert len(f['source']) == 1 and abs(f['source'][0]['seconds'] - wall / 60) < 1e-7
                else:
                    assert wall == c['warmup'] + complete[case] + 1
                if case == prev_case:
                    assert wall == prev_wall + 1 and sim in (prev_sim, prev_sim + 1), (case, wall, sim)
                else:
                    assert case not in complete, case
                prev_case, prev_wall, prev_sim = case, wall, sim
                complete[case] += 1
                total += 1
                n_joints += len(rig['jointOrder'])
    for case, c in declared.items():
        assert complete[case] == c.get('frames', 0), (case, complete[case], c)
    print(json.dumps({'archive': index['revision'], 'fighterStatus': dict(Counter(x['status'] for x in index['status'])),
                      'caseStatus': dict(Counter(x['status'] for x in index['cases'])), 'frames':total,'jointFrames':n_joints,
                      'sourceOrAssetPins':len(index['pins']), 'bindingIssues':index.get('bindingIssues'),
                      'missingAssets':index['missing']},sort_keys=True))


if __name__ == '__main__':
    p = ArgumentParser(description=__doc__)
    cmd = p.add_subparsers(required=True, dest='command')
    v = cmd.add_parser('verify'); v.add_argument('directory', type=Path); v.add_argument('archive', type=Path)
    v.add_argument('--adapter', type=Path)
    x = cmd.add_parser('extract'); x.add_argument('directory', type=Path); x.add_argument('actor'); x.add_argument('route'); x.add_argument('output', type=Path)
    n = cmd.add_parser('seal-native'); n.add_argument('bind', type=Path)
    a = p.parse_args()
    try:
        if a.command == 'verify': verify(a.directory, a.archive, a.adapter)
        if a.command == 'extract': extract(a.directory, a.actor, a.route, a.output)
        if a.command == 'seal-native': seal_native(a.bind)
    except (AssertionError, ValueError, OSError) as error:
        sys.exit(f'verification failed: {error}')
