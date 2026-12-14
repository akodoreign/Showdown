"""Verify the pinned real FBX import alone, without requiring or certifying a target rig."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import smoke
from verify import extraction


def inputs():
    paths = [smoke.BAKE / 'extract.py', smoke.BAKE / 'mixamo_names.py',
             smoke.HERE / 'verify.py', smoke.HERE / 'smoke.py', Path(__file__)]
    return {'source': smoke.source_check(), 'scripts': {p.name: smoke.digest(p) for p in paths}}


def run(work):
    plan = inputs()
    env = os.environ | dict.fromkeys(('TMP', 'TEMP', 'TMPDIR'), str(work)) | {'PYTHONDONTWRITEBYTECODE': '1'}
    job = 'source-only-' + work.name
    with smoke.admission(job, env):
        smoke.launch_guard(job)
        with tempfile.TemporaryDirectory(dir=work) as temp:
            staged = Path(temp) / smoke.FBX.name
            staged.write_bytes(smoke.FBX.read_bytes())
            smoke.require(smoke.digest(staged) == smoke.SHA, 'staged source pin mismatch')
            cmd = next(smoke.commands({'targets': []}, Path(temp)))
            with (work / 'blender.log').open('xb') as log:
                subprocess.run(cmd, cwd=temp, env=env, check=True, timeout=180, stdout=log, stderr=subprocess.STDOUT)
            extracted = Path(temp) / 'extracted.json'
            sample = smoke.read(extracted)
            extraction(sample)
            smoke.require(inputs() == plan, 'source or verifier changed during extraction')
            digest = smoke.digest(extracted)
            extracted.replace(work / 'extracted.json')
    return plan | {'status': 'source_import_only', 'extractionSha256': digest,
                   'samples': len(sample['times']), 'joints': len(sample['names']), 'action': sample['action']}


if __name__ == '__main__':
    work = Path(tempfile.mkdtemp(dir=smoke.SCRATCH, prefix='mixamo-source-'))
    print(work, flush=True)
    result = run(work)
    (work / 'verified.json').write_text(json.dumps(result, indent=2), encoding='utf-8')
    print(result['status'], result['samples'], result['joints'])
