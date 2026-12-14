"""Locate exact game-source bytes in one local HF snapshot; never substitute by title."""
import argparse
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]
REV = 'b1c7f4975ea3261d3d0aa2379f6e24754ccde9d8'


def audit(bank, catalog):
    index = {}
    for meta in sorted((catalog / '.cache/huggingface/download/animation').glob('*.fbx.metadata')):
        fields = meta.read_text().splitlines()
        if len(fields) >= 2 and fields[0] == REV and re.fullmatch('[0-9a-f]{64}', fields[1]):
            index.setdefault(fields[1], []).append(meta.stem)
    if not index:
        raise ValueError('no source pins for expected catalog revision')
    rows = []
    for entry in json.loads((bank / 'manifest.json').read_bytes()):
        actor = entry['previewActors'][0]
        record = json.loads((bank / entry['folder'] / (actor + '.json')).read_bytes())
        pin = record['source']['sha256']
        if not re.fullmatch('[0-9a-f]{64}', pin) or entry.get('sourceSha256', pin) != pin:
            raise ValueError(f"{entry['folder']}: invalid or conflicting source pin")
        verified = []
        for name in index.get(pin, []):
            with (catalog / 'animation' / name).open('rb') as f:
                if hashlib.file_digest(f, 'sha256').hexdigest() != pin:
                    raise ValueError(f'{name}: FBX bytes differ from metadata')
            verified.append(name)
        rows.append(dict(folder=entry['folder'], witnessActor=actor, sha256=pin, verified=verified))
    return dict(revision=REV, indexedFiles=sum(map(len, index.values())), clips=rows)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--catalog', type=Path, default=Path('C:/AI/mixamo-hf'))
    args = parser.parse_args()
    print(json.dumps(audit(ROOT / 'js/anim/local-motions-pack', args.catalog), indent=2))
