"""Offline candidate handoff tests: all jobs, evidence and votes live in TemporaryDirectory."""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

from PIL import Image, PngImagePlugin
from line import Line, sha
from qa_assets.noon_layout import ANGLES, FRAME


class Candidate(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.ledger = root/'ledger.json'
        self.votes = json.dumps({'events': [{'points': -1, 'line_key': 'previous'}]})
        self.ledger.write_text(self.votes)
        self.line = Line(root/'queue', self.ledger)
        self.job = dict(fighter='pilot', version=1, seed=173, item=42)
        self.line.seed([self.job])
        self.line.finish(self.line.claim('prepare'), 'hold', 'qa: collapsed UVs')
        self.raw = self.line.folder(self.job)
        self.fix = self.raw/'fix38'
        self.fix.mkdir(parents=True)
        for d, data, good in [(self.raw, b'original', False), (self.fix, b'corrected', True)]:
            (d/'paint.glb').write_bytes(data)
            report = dict(job=self.job, sha256=sha(d/'paint.glb'), status='pass' if good else 'fail',
                          issues=[] if good else ['collapsed UVs'], triangles=70000, visual_approval=False)
            (d/'qa.json').write_text(json.dumps(report))
        self.board()

    def board(self, job=None, digest=None):
        meta = PngImagePlugin.PngInfo()
        meta.add_text('job', json.dumps(job or self.job))
        meta.add_text('paint_sha256', digest or sha(self.fix/'paint.glb'))
        meta.add_text('yaw_degrees', ','.join(str(a[1]) for a in ANGLES))
        Image.new('RGB', (FRAME*len(ANGLES), FRAME+60)).save(self.fix/'noon.png', pnginfo=meta)

    def row(self):
        with self.line.db() as c:
            return dict(c.execute('SELECT * FROM jobs WHERE id=1').fetchone())

    def test_hold_inspect_and_explicit_release(self):
        self.assertIsNotNone(importlib.util.find_spec('candidate38'), 'candidate handoff not implemented')
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        before = self.row()
        raw = {p.name: p.read_bytes() for p in self.raw.iterdir() if p.is_file()}
        receipt = api.plan(*args)
        self.assertEqual(before, self.row())
        api.submit(*args, receipt['token'])
        self.assertEqual('inspect', self.row()['status'])
        self.assertIsNone(self.row()['deadline'])
        api.release(*args, receipt['token'])
        after = self.row()
        self.assertEqual(after['status'], 'review')
        self.assertIsNotNone(after['deadline'])
        self.assertIsNone(after['decision'])
        for key in ('id', 'spec', 'fighter', 'version'):
            self.assertEqual(before[key], after[key])
        for filename, path, digest in [('paint.glb', 'model', 'digest'), ('noon.png', 'image', 'picture')]:
            self.assertEqual(Path(after[path]), self.fix/filename)
            self.assertEqual(after[digest], sha(self.fix/filename))
        self.assertEqual(self.votes, self.ledger.read_text())
        self.assertEqual(raw, {p.name: p.read_bytes() for p in self.raw.iterdir() if p.is_file()})
        self.line.vote(after['id'], 'remake')
        self.assertEqual([-1, -1], [e['points'] for e in json.loads(self.ledger.read_text())['events']])
        new = self.line.claim('prepare')
        self.assertEqual((new['version'], new['seed']), (2, self.job['seed']+1))
        self.assertEqual(self.line.folder(new), self.raw.parent/'v002')

    def test_changed_evidence_before_submit_and_release(self):
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        token = api.plan(*args)['token']
        for action in (api.submit, api.release):
            before = self.row()
            for path in [self.fix/'qa.json', self.fix/'paint.glb', self.fix/'noon.png',
                         self.raw/'paint.glb', self.raw/'qa.json']:
                with self.subTest(action=action.__name__, path=str(path)):
                    data = path.read_bytes()
                    # A whitespace-only edit still changes the reviewed QA receipt.
                    path.write_bytes(data+b' ')
                    with self.assertRaises(ValueError):
                        action(*args, token)
                    self.assertEqual(before, self.row())
                    path.write_bytes(data)
            action(*args, token)
        self.assertEqual(self.votes, self.ledger.read_text())

    def test_duplicate_submissions_and_release_do_not_restart_review_clock(self):
        import candidate38 as api
        from concurrent.futures import ThreadPoolExecutor
        args = self.line, 'pilot', 1, 'fix38'
        token = api.plan(*args)['token']
        for action in (api.submit, api.release):
            def attempt():
                try:
                    action(*args, token)
                    return True
                except ValueError:
                    return False
            with ThreadPoolExecutor(2) as pool:
                replies = [pool.submit(attempt) for _ in range(2)]
                self.assertEqual(sorted(r.result() for r in replies), [False, True])
            after = self.row()
            for duplicate in (api.submit, action):
                with self.assertRaises(ValueError):
                    duplicate(*args, token)
            self.assertEqual(self.row(), after)
        self.assertEqual(self.votes, self.ledger.read_text())

    def test_stale_state_or_token_cannot_move_job(self):
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        token = api.plan(*args)['token']
        with self.assertRaises(ValueError):
            api.release(*args, token)  # no implicit submit
        for status, note in [('hold', 'paint: other stage'), ('hold', 'qa: newer failure'),
                             ('running:qa', 'qa: collapsed UVs'), ('great', '')]:
            with self.line.db() as c:
                c.execute('UPDATE jobs SET status=?,note=?', (status, note))
            before = self.row()
            with self.assertRaises(ValueError):
                api.submit(*args, token)
            self.assertEqual(self.row(), before)
        with self.line.db() as c:
            c.execute("UPDATE jobs SET status='hold',note='qa: collapsed UVs'")
        self.line.seed([dict(self.job, version=2)])
        with self.assertRaises(ValueError):
            api.submit(*args, token)
        self.assertEqual(self.row()['status'], 'hold')

    def test_wrong_board_or_qa_identity_or_nonpassing_qa(self):
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        for kwargs in [dict(job=dict(self.job, seed=1)), dict(digest='0'*64)]:
            self.board(**kwargs)
            with self.assertRaisesRegex(ValueError, 'Board'):
                api.plan(*args)
        self.board()
        path = self.fix/'qa.json'
        good = json.loads(path.read_bytes())
        for delta in [dict(sha256='0'*64), dict(job=dict(self.job, version=2)), dict(status='fail'),
                      dict(issues=['uncleared']), dict(triangles=10)]:
            path.write_text(json.dumps(dict(good, **delta)))
            with self.assertRaises(ValueError):
                api.plan(*args)
        self.assertEqual(self.row()['status'], 'hold')

    def test_candidate_path_and_inspect_pin_cannot_be_substituted(self):
        import candidate38 as api
        import shutil
        args = self.line, 'pilot', 1
        token = api.plan(*args, 'fix38')['token']
        for bad in ('.', '..', '../fix38', str(self.fix), 'fix38:alias'):
            with self.assertRaises(ValueError):
                api.submit(*args, bad, token)
        api.submit(*args, 'fix38', token)
        shutil.copytree(self.fix, self.raw/'other')
        before = self.row()
        for folder, pin in [('other', token), ('fix38', '0'*64)]:
            with self.assertRaises(ValueError):
                api.release(*args, folder, pin)
        self.assertEqual(before, self.row())

    def test_release_failure_rolls_back_publication_and_new_sidecars(self):
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        token = api.plan(*args)['token']
        # Existing conflicting marker belongs to someone else; never overwrite it.
        api.submit(*args, token)
        before = self.row()
        marker = self.fix/'board.sha'
        marker.write_text('old')
        with self.assertRaises(ValueError):
            api.release(*args, token)
        self.assertEqual(marker.read_text(), 'old')
        self.assertFalse((self.fix/'checked.sha').exists())
        marker.unlink()
        # Real DB failure between flow.release's claim and Line.publish's update.
        import sqlite3
        with self.line.db() as c:
            c.execute("CREATE TRIGGER fail BEFORE UPDATE ON jobs WHEN NEW.status='review' "
                      "BEGIN SELECT RAISE(ABORT,'injected publication failure'); END")
        with self.assertRaises(sqlite3.IntegrityError):
            api.release(*args, token)
        self.assertEqual(self.row(), before)
        self.assertFalse(marker.exists())
        self.assertFalse((self.fix/'checked.sha').exists())
        self.assertEqual(self.votes, self.ledger.read_text())

    def test_preexisting_bad_marker_or_missing_evidence_cannot_enter_inspect(self):
        import candidate38 as api
        args = self.line, 'pilot', 1, 'fix38'
        token = api.plan(*args)['token']
        marker = self.fix/'board.sha'
        marker.write_text('pinned to another board')
        with self.assertRaises(ValueError):
            api.submit(*args, token)
        self.assertEqual('hold', self.row()['status'])
        self.assertEqual('pinned to another board', marker.read_text())
        marker.unlink()
        (self.fix/'noon.png').unlink()
        with self.assertRaises(FileNotFoundError):
            api.submit(*args, token)
        self.assertEqual('hold', self.row()['status'])

    def test_cli_from_separate_processes(self):
        import subprocess
        import sys
        def run(action, *token):
            cmd = [sys.executable, '-B', str(Path(__file__).with_name('candidate38.py')),
                   '--root', str(self.line.root), action, 'pilot', '1', 'fix38', *token]
            return json.loads(subprocess.check_output(cmd))
        plan = run('plan')
        self.assertEqual(plan, run('submit', plan['token']))
        self.assertEqual(self.row()['status'], 'inspect')
        self.assertEqual(plan, run('release', plan['token']))
        self.assertEqual(self.row()['status'], 'review')
        self.assertEqual(self.votes, self.ledger.read_text())

    def test_rejects_raw_folder_already_publishable_by_standard_flow(self):
        import candidate38 as api
        # An ordinary flow.release(Line(), ...) must not publish the raw bake
        # once we move this job to inspect, even if old sidecars survived.
        (self.raw/'checked.sha').write_text(sha(self.raw/'paint.glb'))
        (self.raw/'noon.png').write_bytes((self.fix/'noon.png').read_bytes())
        (self.raw/'board.sha').write_text(sha(self.raw/'noon.png'))
        with self.assertRaises(ValueError):
            api.plan(self.line, 'pilot', 1, 'fix38')
        self.assertEqual(self.row()['status'], 'hold')


if __name__ == '__main__':
    unittest.main()
