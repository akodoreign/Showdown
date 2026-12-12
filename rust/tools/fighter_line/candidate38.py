"""Hand off an existing corrected model; never render, overwrite a raw bake or vote.

Use plan(line, fighter, version, candidate) to inspect the input pins. Pass its exact
`token` to submit(...) to park the same job at inspect. Only after visually checking
that candidate's Noon board, pass the same token to release(...). This uses the
regular flow.release and Line.publish; neither worker paths nor job specs change.
"""
import argparse
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import re
import stat

from PIL import Image
import flow
from line import Line, sha
from qa_assets.noon_layout import ANGLES, FRAME


TAG = 'candidate38:'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def component(name):
    require(isinstance(name, str) and re.fullmatch(r'[A-Za-z0-9_-]+', name)
            and not re.fullmatch(r'CON|PRN|AUX|NUL|(?:COM|LPT)[0-9]', name, re.I),
            'Expected a single plain directory name')
    return name


def local(path, directory=False):
    st = path.lstat()
    require(not (getattr(st, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
            and (stat.S_ISDIR if directory else stat.S_ISREG)(st.st_mode),
            f'Not a plain local {"directory" if directory else "file"}: {path}')
    return path


def lookup(c, fighter, version, stage):
    component(fighter)
    require(type(version) is int and version > 0, 'Invalid version')
    row = c.execute('SELECT * FROM jobs WHERE fighter=? AND version=?', (fighter, version)).fetchone()
    require(row and row['status'] == stage, f'Expected {stage}; stale or duplicate request')
    require(all(row[k] is None for k in ('model', 'image', 'picture', 'digest', 'decision', 'deadline')),
            'Cannot replace a published job')
    require(not c.execute('SELECT 1 FROM jobs WHERE fighter=? AND version>?', (fighter, version)).fetchone(),
            'Superseded job version')
    return row


def snapshot(line, row, candidate, hold_note):
    require(hold_note.startswith('qa:'), 'Not a QA hold')
    spec = json.loads(row['spec'])
    identity = {k: spec[k] for k in ('fighter', 'item', 'version', 'seed')}
    require(identity['fighter'] == row['fighter'] and identity['version'] == row['version']
            and all(type(identity[k]) is int for k in ('item', 'seed', 'version')), 'Job identity mismatch')
    root = line.root.resolve(strict=True)
    raw = line.folder(spec).absolute()
    require(raw == (line.root/row['fighter']/('v%03d' % row['version'])).absolute(), 'Unexpected job folder')
    local(raw.parent, True)
    local(raw, True)
    # Plain flow.release targets the raw directory. Never put a job in inspect
    # with surviving publication markers there; do not remove them either.
    require(not any(os.path.lexists(raw/name) for name in ('checked.sha', 'board.sha')),
            'Unexpected raw release markers')
    d = local(raw/component(candidate), True)
    require(d.resolve().is_relative_to(root), 'Candidate outside production root')
    pins = dict(job=identity, row_id=row['id'], spec_sha256=digest(row['spec'].encode()),
                directory=str(d.resolve()), hold_note=hold_note)
    for folder, key, status in [(raw, 'raw', 'fail'), (d, 'candidate', 'pass')]:
        model = local(folder/'paint.glb')
        require(model.stat().st_size > 0, 'Empty model')
        model_hash = pins[key+'_sha256'] = sha(model)
        qa = local(folder/'qa.json').read_bytes()
        pins[key+'_qa_sha256'] = digest(qa)
        report = json.loads(qa)
        require(report.get('status') == status and report.get('sha256') == model_hash
                and canonical(report.get('job')) == canonical(identity), f'{key} QA mismatch')
        if status == 'pass':
            require(report.get('issues') == [] and report.get('visual_approval') is False
                    and type(report.get('triangles')) is int and report['triangles'] >= 50_000,
                    'Incomplete candidate QA pass')
    require(pins['candidate_sha256'] != pins['raw_sha256'], 'Candidate is unchanged raw bake')
    board = local(d/'noon.png').read_bytes()
    pins['board_sha256'] = digest(board)
    with Image.open(io.BytesIO(board)) as image:
        require(image.format == 'PNG' and image.mode == 'RGB' and not image.is_animated
                and image.size == (len(ANGLES)*FRAME, FRAME+60), 'Invalid Noon board')
        require(image.info.get('paint_sha256') == pins['candidate_sha256']
                and image.info.get('yaw_degrees') == ','.join(str(a[1]) for a in ANGLES)
                and canonical(json.loads(image.info.get('job', 'null'))) == canonical(identity),
                'Board does not match candidate and job')
        image.verify()
    for name, expected in [('checked.sha', pins['candidate_sha256']), ('board.sha', pins['board_sha256'])]:
        if os.path.lexists(d/name):
            require(local(d/name).read_bytes() == expected.encode(), f'Conflicting {name}')
    return dict(pins, token=digest(canonical(pins).encode()))


def plan(line, fighter, version, candidate):
    with line.db() as c:
        row = lookup(c, fighter, version, 'hold')
        return snapshot(line, row, candidate, row['note'])


def submit(line, fighter, version, candidate, token):
    with line.db() as c:
        row = lookup(c, fighter, version, 'hold')
        pins = snapshot(line, row, candidate, row['note'])
        require(pins['token'] == token, 'Stale candidate pins')
        c.execute("UPDATE jobs SET status='inspect',note=? WHERE id=?", (TAG+canonical(pins), row['id']))
    return pins


class _ReleaseLine(Line):
    """Scope both flow.release transactions to this job/folder and one outer commit."""
    def __init__(self, source, connection, folder, row_id):
        self.root, self.ledger = source.root, source.ledger
        self.connection, self.candidate, self.row_id = connection, folder, row_id

    def db(self):
        return contextlib.nullcontext(self.connection)

    def folder(self, job):
        require(job['id'] == self.row_id, 'Unexpected publication target')
        return self.candidate


def marker(path, value, rollback):
    try:
        f = path.open('x', encoding='ascii')
    except FileExistsError:
        require(local(path).read_bytes() == value.encode(), f'Conflicting {path.name}')
        return
    with f:
        identity = os.fstat(f.fileno())
        def discard_owned_file():
            if os.path.lexists(path) and os.path.samestat(identity, path.lstat()):
                path.unlink()
        rollback.callback(discard_owned_file)
        f.write(value)


def release(line, fighter, version, candidate, token):
    with contextlib.ExitStack() as rollback:
        pins = _release(line, fighter, version, candidate, token, rollback)
        rollback.pop_all()  # Database commit succeeded; retain matching flow markers.
    return pins


def _release(line, fighter, version, candidate, token, rollback):
    with line.db() as c:
        row = lookup(c, fighter, version, 'inspect')
        require(row['note'].startswith(TAG), 'Not a submitted correction')
        recorded = json.loads(row['note'][len(TAG):])
        pins = snapshot(line, row, candidate, recorded['hold_note'])
        require(recorded == pins and token == pins['token'], 'Stale candidate pins')
        d = Path(pins['directory'])
        model, board = pins['candidate_sha256'], pins['board_sha256']
        marker(d/'checked.sha', model, rollback)
        marker(d/'board.sha', board, rollback)
        flow.release(_ReleaseLine(line, c, d, row['id']), fighter, version, model, board)
        result = c.execute('SELECT * FROM jobs WHERE id=?', (row['id'],)).fetchone()
        require((result['status'], result['model'], result['image'], result['digest'], result['picture']) ==
                ('review', str(d/'paint.glb'), str(d/'noon.png'), model, board), 'Publication mismatch')
        require(snapshot(line, row, candidate, recorded['hold_note']) == pins, 'Evidence changed during publication')
    return pins


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('action', choices=('plan', 'submit', 'release'))
    p.add_argument('--root', type=Path, required=True, help='existing production queue directory')
    p.add_argument('fighter')
    p.add_argument('version', type=int)
    p.add_argument('candidate', help='direct child directory of the version folder')
    p.add_argument('token', nargs='?')
    a = p.parse_args()
    if not (a.root/'queue.sqlite').is_file() or ((a.action == 'plan') != (a.token is None)):
        p.error('existing queue required; supply the plan token only for submit or release')
    line = Line(a.root)
    fn = {'plan': plan, 'submit': submit, 'release': release}[a.action]
    print(json.dumps(fn(line, a.fighter, a.version, a.candidate, *([a.token] if a.token else [])), indent=2))


if __name__ == '__main__':
    main()
