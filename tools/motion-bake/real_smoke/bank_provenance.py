"""Read-only manifest-to-record provenance audit. Does not certify playback or a fresh bake."""
import argparse
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]


def audit(bank, art, selected=None):
    manifest = json.loads((bank / 'manifest.json').read_bytes())
    roster = json.loads((art / 'roster-receipt.json').read_bytes())['fighters']
    targets = {}
    for row in roster:
        actor = row['id']
        if selected is None or actor == selected:
            with (art / row['file']).open('rb') as stream:
                targets[actor] = hashlib.file_digest(stream, 'sha256').hexdigest()
    if not targets:
        raise ValueError('No matching roster fighter')
    errors, checked = [], 0
    for entry in manifest:
        folder = entry['folder']
        expected = set(entry['previewActors'])
        for actor, digest in targets.items():
            path = bank / folder / (actor + '.json')
            # Preview casting can be narrower than the shipped bank. Audit
            # extra installed records, but don't demand absent optional ones.
            if actor not in expected and not path.exists():
                continue
            checked += 1
            try:
                record = json.loads(path.read_bytes())
                if not isinstance(record, dict) or record.get('format') != 'showdown.native-motion.v1':
                    raise ValueError('invalid native record')
                if record.get('targetSha256') != digest:
                    raise ValueError('targetSha256 differs from installed GLB')
                source = record.get('source')
                source_hash = source.get('sha256') if isinstance(source, dict) else None
                if not isinstance(source_hash, str) or not re.fullmatch('[0-9a-f]{64}', source_hash):
                    raise ValueError('invalid source SHA-256')
                if 'sourceSha256' in entry and source_hash != entry['sourceSha256']:
                    raise ValueError('source hash differs from manifest')
            except (OSError, ValueError) as exc:
                errors.append(f'{folder}/{actor}: {exc}')
    return checked, errors


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fighter', help='Only inspect this roster member')
    args = parser.parse_args()
    count, errors = audit(ROOT / 'js/anim/local-motions-pack', ROOT / 'art/True3d', args.fighter)
    for error in errors:
        print(error)
    print(f'{count} expected records; {len(errors)} errors')
    raise SystemExit(bool(errors))
