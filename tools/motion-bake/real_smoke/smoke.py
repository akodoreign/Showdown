"""One pinned local FBX → fresh extraction → both checkout writers. Default: plan only."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
from contextlib import contextmanager

HERE = Path(__file__).resolve().parent
BAKE = HERE.parent
REPO = BAKE.parents[1]
ART = REPO / 'art/True3d'
CAT = Path('C:/AI/mixamo-hf')
ID = '00041fd3325430d72c5a947e1171de3b'
SHA = '5b5c0156877d3b84ba7a9b7d50fdb02a5bda5a4c8fc504339db26484b0f47f4f'
REV = 'b1c7f4975ea3261d3d0aa2379f6e24754ccde9d8'
FBX = CAT / 'animation' / (ID + '.fbx')
LOCAL = Path.home() / 'AppData/Local'
SCRATCH = LOCAL / 'hermes/cache/scratch'
QUEUE = SCRATCH / 'showdown-heavy-queue/heavyq.py'
BLENDER = LOCAL / 'Programs/Blender/blender-5.3.0-windows-x64/blender.exe'
WRITERS = ('retarget.py', 'retarget-vector.py')
SIDES = ('Left', 'Right')
CANON = {'Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head', 'HeadTop_End'}
for side in SIDES:
    CANON.update(side + x for x in ('Shoulder', 'Arm', 'ForeArm', 'Hand', 'UpLeg', 'Leg', 'Foot', 'ToeBase', 'Toe_End'))
    CANON.update(f'{side}Hand{finger}{i}' for finger in ('Thumb','Index','Middle','Ring','Pinky') for i in range(1, 5))


def require(ok, why):
    if not ok:
        raise ValueError(why)


SOURCE_JOINTS = CANON | {'LeftEye', 'RightEye'}

def labels_map(labels, side, expected=CANON):
    mapping = {}
    for name in labels:
        key = re.sub(r'^mixamorig\d*:?','',name)
        require(key not in mapping, f'{side} duplicate {key}: {name}')
        mapping[key] = name
    require(mapping.keys() == expected, f'{side} missing={sorted(expected - mapping.keys())} extra={sorted(mapping.keys() - expected)}')
    return mapping


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def source_check():
    raw = FBX.read_bytes()
    meta = (CAT / '.cache/huggingface/download/animation' / (FBX.name + '.metadata')).read_text().splitlines()
    require(meta[:2] == [REV, SHA] and hashlib.sha256(raw).hexdigest() == SHA, 'FBX pin or HF revision/etag mismatch')
    require(raw.startswith(b'Kaydara FBX Binary  \x00\x1a\x00'), 'not a binary FBX')
    require(read(CAT/'index/animation_frames.json').get(ID) == 66, 'frame index drift')
    # Literal model labels in these hash-pinned bytes, NOT evaluated action channels.
    raw_labels = [s.decode('ascii') for s in re.findall(rb'mixamorig:[A-Za-z0-9_]+(?=\x00\x01Model)', raw)]
    labels_map(raw_labels, 'FBX models')
    require(b'mixamo.com\x00\x01AnimStack' in raw, 'expected stack missing')
    return dict(dataset='jasongzy/Mixamo', revision=REV, sha256=SHA, path=str(FBX), indexFrames=66, modelLabels=raw_labels)


def skin_labels(nodes, joints, actor):
    require(all(type(i) is int and 0 <= i < len(nodes) for i in joints), f'{actor}: invalid joint index')
    labels = [nodes[i]['name'] for i in joints]
    keys = list(labels_map(labels, actor))
    joint = dict(zip(keys, joints))
    parents = {i: [] for i in joints}
    for parent, node in enumerate(nodes):
        for child in node.get('children', []):
            if child in parents:
                parents[child].append(parent)
    # An exported armature may wrap the hip in a non-joint scene node.
    hip_parents = parents[joint['Hips']]
    require(len(hip_parents) <= 1 and not set(hip_parents).intersection(joints), f'{actor}: invalid Hips parent')
    chains = [['Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head', 'HeadTop_End']]
    for side in SIDES:
        chains.append(['Spine2'] + [side+x for x in ('Shoulder', 'Arm', 'ForeArm', 'Hand')])
        chains.append(['Hips'] + [side+x for x in ('UpLeg', 'Leg', 'Foot', 'ToeBase', 'Toe_End')])
        for finger in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'):
            chains.append([side+'Hand'] + [f'{side}Hand{finger}{i}' for i in range(1, 5)])
    for chain in chains:
        for p, c in zip(chain, chain[1:]):
            require(parents[joint[c]] == [joint[p]], f'{actor}: {c} must have sole direct parent {p}')
    return labels


def target(row):
    actor = row['id']
    require(re.fullmatch('[a-z0-9_-]+', actor) and row['file'] == f'{actor}/{actor}_base.glb', 'invalid fighter path')
    path = ART / row['file']
    raw = path.read_bytes()
    h = hashlib.sha256(raw).hexdigest()
    require(h == row['glb_sha256'], f'{actor} receipt hash mismatch: {h}')
    magic, ver, total, size, kind = struct.unpack_from('<4sIII4s', raw)
    require((magic, ver, total, kind) == (b'glTF', 2, len(raw), b'JSON'), f'{actor}: bad GLB header')
    d = json.loads(raw[20:20+size]); skins = d['skins']
    require(len(skins) == 1, f'{actor}: unexpected skin count')
    labels = skin_labels(d['nodes'], skins[0]['joints'], actor)
    return dict(actor=actor, path=str(path), sha256=h, labels=labels)


def preflight():
    src = source_check()
    receipt = ART / 'roster-receipt.json'
    rows = read(receipt)['fighters']
    js = 'import {ROSTER} from "./js/roster.js"; console.log(JSON.stringify(ROSTER.map(f=>f.id)))'
    ids = json.loads(subprocess.check_output(['node','--input-type=module','-e',js], cwd=REPO))
    rids = [r['id'] for r in rows]
    require(len(ids) == len(set(ids)) == len(rows) == 15 and set(ids) == set(rids), f'combat roster/receipt mismatch: {ids}, {rids}')
    targets, errors = [], []
    for r in rows:
        try:
            targets.append(target(r))
        except (OSError, ValueError, KeyError) as exc:
            errors.append(f"{r['id']}: {exc}")
    require(not errors, '\n'.join(errors))
    scripts = [BAKE / s for s in ('extract.py', *WRITERS, 'mixamo_names.py', 'target_binds.py')] + [HERE/'smoke.py', HERE/'verify.py']
    return dict(source=src, targets=targets, rosterReceipt=digest(receipt), scripts={p.name:digest(p) for p in scripts})


def commands(plan, work):
    source = work/'extracted.json'
    yield [str(BLENDER), '-b', '--factory-startup', '--disable-autoexec', '-t', '1', '--python-exit-code', '7', '-P', str(BAKE/'extract.py'), '--', str(work/FBX.name), str(source), '--fps','60']
    for t in plan['targets']:
        for script in WRITERS:
            yield [sys.executable, '-B', str(BAKE/script), str(source), t['path'], str(work/(script[:-3]+'-'+t['actor']+'.json'))]


@contextmanager
def admission(job, env):
    # No takeover of an older slot; a timeout/nonzero is a hard stop.
    env = env | {'HEAVYQ_MAX_AGE_MIN':'inf'}
    q = [sys.executable, '-B', str(QUEUE)]
    subprocess.run([*q, 'acquire', job, '--timeout-min','20'], env=env, check=True, timeout=1250)
    try:
        yield
    finally:
        subprocess.run([*q, 'release', job], env=env, check=True, timeout=30)


def launch_guard(job):
    import psutil
    require(read(QUEUE.with_name('heavy.lock'))['job'] == job, 'lost shared lock')
    require(psutil.virtual_memory().available >= 9 * 1024**3, 'less than 9 GiB available (8 GiB reserve + headroom)')
    busy = {p.info['name'].lower() for p in psutil.process_iter(['name']) if p.info['name']} & {'blender.exe','cargo.exe','rustc.exe','nvcc.exe'}
    require(not busy, f'conflicting process: {busy}')


def run(plan, work, cmds):
    import numpy, scipy
    from verify import extraction, record, compare
    require(BLENDER.is_file() and QUEUE.is_file(), 'Blender or shared queue missing')
    env = os.environ | dict.fromkeys(('TMP','TEMP','TMPDIR'), str(work)) | dict.fromkeys(('OPENBLAS_NUM_THREADS','OMP_NUM_THREADS','MKL_NUM_THREADS','PYTHONDONTWRITEBYTECODE'), '1')
    job = 'real-mixamo-'+work.name
    def execute(cmd, output):
        launch_guard(job)
        require(output.parent == work and not output.exists(), 'expected fresh scratch output')
        with (work/'process.log').open('ab') as f:
            subprocess.run(cmd, cwd=work, env=env, stdout=f, stderr=subprocess.STDOUT, check=True, timeout=180)
    checks=[]
    with admission(job, env):
        # Imported media sidecars, if any, must not land beside a catalog asset.
        staged = work/FBX.name
        with staged.open('xb') as f: f.write(FBX.read_bytes())
        try:
            require(digest(staged)==SHA,'staged source differs from pin')
            execute(cmds[0],work/'extracted.json')
        finally:
            staged.unlink()
        extracted=work/'extracted.json'; extraction_hash=digest(extracted)
        src=read(extracted); extraction(src)
        for i,t in enumerate(plan['targets']):
            records=[]
            for j,writer in enumerate(WRITERS):
                cmd=cmds[1+2*i+j]; out=Path(cmd[-1]); execute(cmd,out); rec=read(out)
                metrics=record(src,t,rec); records.append(rec)
                checks.append(dict(actor=t['actor'],writer=writer,file=out.name,sha256=digest(out),**metrics))
            compare(*records)
        require(digest(extracted)==extraction_hash and preflight()==plan, 'input drift during run')
    return dict(status='one_real_take_both_writers_verified', extractionSha256=extraction_hash, python=sys.version, numpy=numpy.__version__, scipy=scipy.__version__, blenderSha256=digest(BLENDER), records=checks)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    modes=p.add_mutually_exclusive_group()
    modes.add_argument('--dry-run',action='store_true'); modes.add_argument('--run-with-shared-queue',action='store_true')
    a=p.parse_args()
    work=Path(tempfile.mkdtemp(prefix='mixamo-smoke-',dir=SCRATCH))
    print('Scratch:',work,flush=True)
    def save(name, obj):
        with (work/name).open('x',encoding='utf-8') as f: json.dump(obj,f,indent=2,allow_nan=False)
    try:
        plan=preflight(); cmds=list(commands(plan,work)); save('plan.json',plan | dict(commands=cmds,status='preflight_only'))
        if not a.run_with_shared_queue:
            print(f"Preflight only: {len(plan['targets'])} receipt-matched skins; {len(cmds)-1} writer jobs planned, 0 run."); return
        result=run(plan,work,cmds); save('verified.json',result); print(result['status'],len(result['records']))
    except Exception as exc:
        save('failed.json',dict(status='not_verified',error=repr(exc))); raise


if __name__ == '__main__':
    main()
