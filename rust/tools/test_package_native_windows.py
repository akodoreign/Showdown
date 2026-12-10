"""Run with python -m unittest discover -s rust/tools -p test_package_native_windows.py."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
import zipfile

from package_native_windows import (CANONICAL_MOTION_TREE, git, motion_policy,
                                    payload_path, snapshot, verify_zip, write_package)


class NativePackageTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def test_native_runtime_allowlist(self):
        included = [
            'art/True3d/natsuko/natsuko_base.glb', 'art/True3d/roster-receipt.json',
            'art/True3d/wardrobe/catalog.json', 'assets/arenas/kakita_garden.glb',
            'art/True3d/bosses/iuchiban/true-form.glb',
            'assets/stages/tomb_of_iuchiban.webp', 'assets/stages/stages.json',
            'assets/stages/tomb_of_iuchiban_depth.png',
            # Both the layered default and calibrated depth fallback ship.
            'assets/stages/kakita_garden.webp', 'assets/stages/kakita_garden_depth.png',
            'assets/stages/unicorn_steppe_depth.png', 'assets/stages/kakita_garden_far.webp',
            'assets/stages/tomb_of_iuchiban_middle.webp', 'assets/stages/tomb_of_iuchiban_far.webp',
            'assets/busts/natsuko/neutral.png', 'assets/sfx/sfx.json',
            'assets/sfx/swing_0.ogg', 'assets/music/title.ogg',
            'assets/voice/en/natsuko/voice.json', 'assets/voice/ja/natsuko/intro_1.ogg',
            'js/anim/local-motions-pack/manifest.json', 'js/anim/local-motions-pack/idle/natsuko.json',
            'CREDITS.md', 'LICENSE-Traveler.txt', 'tools/foley/SOURCES.md',
        ]
        excluded = [
            'art/backdrops/tomb_of_iuchiban_111.png', 'art/True3d/natsuko/reference-front.png',
            'art/True3d/natsuko/weapons/katana.glb', 'art/True3d/wardrobe/leather.glb',
            'art/True3d/a/b_base.glb', 'assets/stages/old_far.webp',
            'art/True3d/bosses/iuchiban/author_true_form.py', 'art/True3d/bosses/iuchiban/reference.png',
            'assets/stages/tomb_of_iuchiban_gauntlet.wgsl', 'assets/private/portrait.png',
            'js/anim/local-motions-pack/idle/source.fbx', 'js/anim/legacy.js', 'WebView2Loader.dll',
            'desktop/README.md', 'index.html', 'assets/arenas/../private.glb',
        ]
        for path in included:
            with self.subTest(path=path):
                self.assertTrue(payload_path(path))
        for path in excluded:
            with self.subTest(path=path):
                self.assertFalse(payload_path(path))

    def test_gauntlet_shader_is_exported_for_builds_but_not_shipped_raw(self):
        from package_native_windows import REPO, SOURCE_ROOTS
        shader = 'assets/stages/tomb_of_iuchiban_gauntlet.wgsl'
        self.assertIn(shader, SOURCE_ROOTS)
        self.assertTrue((REPO / shader).is_file())
        self.assertFalse(payload_path(shader))

    def test_steppe_pilot_ships_only_its_mesh_and_card_atlases(self):
        from package_native_windows import ASSET_ROOTS, REPO, REQUIRED, SOURCE_ROOTS, STEPPE_PIECES
        self.assertEqual(len(STEPPE_PIECES), 4)
        for path in STEPPE_PIECES:
            with self.subTest(path=path):
                self.assertTrue((REPO / path).is_file())
                self.assertIn(path, ASSET_ROOTS)
                self.assertIn(path, SOURCE_ROOTS)
                self.assertIn(path, REQUIRED)
                self.assertTrue(payload_path(path))
        for spare in ('prepared/steppe_hawk_loop.mp4', 'prepared/bake_steppe_cards.py',
                      'meshes/setpiece_oni_hand_climb_00001_.glb', 'prepared/manifest.json'):
            self.assertFalse(payload_path(f'art/setpieces/{spare}'))

    def test_all_stage_art_is_pinned_and_required(self):
        from package_native_windows import REPO, REQUIRED, STAGE_ART
        stages = REPO / 'assets/stages'
        ids = json.loads((stages / 'stages.json').read_text())
        expected = {f'assets/stages/{stage}{ext}' for stage in ids
                    for ext in ('.webp', '_far.webp', '_middle.webp', '_depth.png')}
        self.assertEqual(expected, set(STAGE_ART))
        self.assertTrue(expected <= set(REQUIRED))
        self.assertTrue(expected <= set(git(REPO, 'ls-files', 'assets/stages').decode().splitlines()))

    def test_snapshot_uses_only_pinned_tracked_bytes(self):
        repo = self.root / 'repo'
        repo.mkdir()
        git(repo, 'init', '-q')
        git(repo, 'config', 'core.autocrlf', 'true')
        tracked = {'assets/music/title.ogg': b'pinned\n', 'assets/stages/old_far.webp': b'excluded'}
        for name, data in tracked.items():
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        git(repo, '-c', 'core.autocrlf=false', 'add', '.')
        git(repo, '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid',
            '-c', 'commit.gpgsign=false', 'commit', '-qm', 'fixture')
        commit = git(repo, 'rev-parse', 'HEAD').decode().strip()
        (repo / 'assets/music/title.ogg').write_bytes(b'dirty')
        (repo / 'assets/music/private.ogg').write_bytes(b'untracked')
        dest = self.root / 'export'
        snapshot(repo, commit, ('assets',), dest, payload_path)
        self.assertEqual({p.relative_to(dest).as_posix(): p.read_bytes()
                          for p in dest.rglob('*') if p.is_file()}, {'assets/music/title.ogg': b'pinned\n'})

    def test_motion_gate_rejects_changed_tree(self):
        motion_policy(CANONICAL_MOTION_TREE)
        with self.assertRaisesRegex(ValueError, 'review'):
            motion_policy('0' * 40)

    def test_motion_target_accepts_native_previous_but_not_a_stale_receipt(self):
        from package_native_windows import motion_target_status

        current = 'a' * 64
        previous = 'b' * 64
        self.assertEqual(motion_target_status(current, current, previous, previous), 'current')
        self.assertEqual(motion_target_status(previous, current, previous, previous), 'previous')
        self.assertEqual(motion_target_status(previous, current, previous, 'c' * 64), 'stale')

    def test_manifest_and_sidecar_bind_exact_payload_and_commit(self):
        payload = self.root / 'payload'
        payload.mkdir()
        (payload / 'rokugan-app.exe').write_bytes(b'fixture')
        output = self.root / 'candidate.zip'
        source = {'commit': 'a' * 40, 'method': 'pinned fixture'}
        manifest = write_package(payload, output, source)
        self.assertEqual(verify_zip(output, source['commit']), manifest)
        with zipfile.ZipFile(output) as z:
            self.assertEqual(json.loads(z.read('manifest.json'))['source'], source)
        self.assertEqual(output.with_suffix('.zip.sha256').read_text().strip(),
                         hashlib.sha256(output.read_bytes()).hexdigest() + '  candidate.zip')
        with self.assertRaises(FileExistsError):
            write_package(payload, output, source)
        with self.assertRaisesRegex(ValueError, 'source commit'):
            verify_zip(output, 'b' * 40)
        output.with_suffix('.zip.sha256').write_text('bad sidecar\n')
        with self.assertRaisesRegex(ValueError, 'sidecar'):
            verify_zip(output, source['commit'])


if __name__ == '__main__':
    unittest.main()
