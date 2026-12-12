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

    def test_build_snapshot_contains_workspace_and_embedded_motion_inputs(self):
        import tomllib
        from package_native_windows import REPO, SOURCE_ROOTS
        source = self.root / 'source'
        snapshot(REPO, 'HEAD', SOURCE_ROOTS, source)
        workspace = tomllib.loads((source / 'rust/Cargo.toml').read_text(encoding='utf8'))
        for member in workspace['workspace']['members']:
            with self.subTest(member=member):
                self.assertTrue((source / 'rust' / member / 'Cargo.toml').is_file())
        for ext in ('json', 'bin'):
            path = f'js/anim/humanoid-motions.{ext}'
            with self.subTest(path=path):
                self.assertTrue((source / path).is_file())
                self.assertGreater((source / path).stat().st_size, 0)
                self.assertFalse(payload_path(path))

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
            # Stock companions ordinary fights mount: held-prop binds and kit
            # extras, hair portraits/bands and Natsuko's right-arm guard.
            'art/True3d/natsuko/weapons/natsuko_yari.glb',
            'art/True3d/hair/mitsue/portrait.glb',
            'art/True3d/gendo/weapons/gendo_bo.glb',
            'art/True3d/gendo/weapons/gendo_jitte.glb',
            'art/True3d/haruki/weapons/haruki_bo.glb',
            'art/True3d/mitsue/weapons/mitsue_shuriken.glb',
            'art/True3d/natsuko/wardrobe/Armor_Shoulder_R.glb',
            'art/True3d/sachiko/weapons/sachiko_tetsubo.glb',
            'art/True3d/tamotsu/weapons/tamotsu_arrow.glb',
            'art/True3d/tamotsu/weapons/tamotsu_quiver.glb',
            'art/True3d/tamotsu/weapons/tamotsu_scimitar.glb',
            'art/True3d/tamotsu/weapons/tamotsu_yumi.glb',
            'art/True3d/hair/akuro/portrait.glb',
            'art/True3d/hair/chihaya/portrait.glb',
            'art/True3d/hair/gendo/portrait.glb',
            'art/True3d/hair/haruki/portrait.glb',
            'art/True3d/hair/katsuo/portrait.glb',
            'art/True3d/hair/natsuko/portrait.glb',
            'art/True3d/hair/rensei/portrait.glb',
            'art/True3d/hair/sachiko/portrait.glb',
            'art/True3d/hair/sayo/portrait.glb',
            'art/True3d/hair/shizue/portrait.glb',
            'art/True3d/hair/shogen/portrait.glb',
            'art/True3d/hair/tamotsu/portrait.glb',
            'art/True3d/hair/yasurugi/portrait.glb',
            'art/True3d/hair/sachiko/signature-band.glb',
            'art/True3d/hair/shizue/signature-band.glb',
            'CREDITS.md', 'LICENSE-Traveler.txt', 'tools/foley/SOURCES.md',
        ]
        excluded = [
            'art/backdrops/tomb_of_iuchiban_111.png', 'art/True3d/natsuko/reference-front.png',
            'art/True3d/natsuko/weapons/katana.glb', 'art/True3d/wardrobe/leather.glb',
            # Unmounted weapons, fitting metadata and previous-iteration hair stay out.
            # Rensei's authored tanto has no Stock mount; the sibling kit props now ship.
            'art/True3d/hair/mitsue/courier-previous.glb', 'art/True3d/hair/mitsue/fit.json',
            'art/True3d/hair/yosai/portrait.glb',
            'art/True3d/hair/natsuko/01-indigo-lamellar.headfit.json',
            'art/True3d/katsuo/weapons/katsuo_saya.glb',
            'art/True3d/rensei/weapons/rensei_tanto.glb',
            *(f'art/True3d/{id}/weapons/fit.json' for id in (
                'akuro', 'chihaya', 'gendo', 'haruki', 'katsuo', 'mitsue', 'natsuko', 'rensei',
                'sachiko', 'sayo', 'shizue', 'shogen', 'tamotsu', 'yasurugi', 'yosai',
            )),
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

    def test_stock_fighter_props_are_required_and_snapshotted(self):
        from package_native_windows import REPO, REQUIRED, snapshot_payload
        expected = {
            'art/True3d/chihaya/weapons/chihaya_kodachi.glb',
            'art/True3d/chihaya/weapons/chihaya_saya.glb',
            'art/True3d/gendo/weapons/gendo_bo.glb',
            'art/True3d/gendo/weapons/gendo_jitte.glb',
            'art/True3d/hair/akuro/portrait.glb',
            'art/True3d/hair/chihaya/portrait.glb',
            'art/True3d/hair/gendo/portrait.glb',
            'art/True3d/hair/haruki/portrait.glb',
            'art/True3d/hair/katsuo/portrait.glb',
            'art/True3d/hair/mitsue/portrait.glb',
            'art/True3d/hair/natsuko/portrait.glb',
            'art/True3d/hair/rensei/portrait.glb',
            'art/True3d/hair/sachiko/portrait.glb',
            'art/True3d/hair/sachiko/signature-band.glb',
            'art/True3d/hair/sayo/portrait.glb',
            'art/True3d/hair/shizue/portrait.glb',
            'art/True3d/hair/shizue/signature-band.glb',
            'art/True3d/hair/shogen/portrait.glb',
            'art/True3d/hair/tamotsu/portrait.glb',
            'art/True3d/hair/yasurugi/portrait.glb',
            'art/True3d/haruki/weapons/haruki_bo.glb',
            'art/True3d/katsuo/weapons/katsuo_nodachi.glb',
            'art/True3d/mitsue/weapons/mitsue_saya.glb',
            'art/True3d/mitsue/weapons/mitsue_shuriken.glb',
            'art/True3d/mitsue/weapons/mitsue_tanto.glb',
            'art/True3d/natsuko/wardrobe/Armor_Shoulder_R.glb',
            'art/True3d/natsuko/weapons/natsuko_yari.glb',
            'art/True3d/rensei/weapons/rensei_katana.glb',
            'art/True3d/rensei/weapons/rensei_saya.glb',
            'art/True3d/sachiko/weapons/sachiko_tetsubo.glb',
            'art/True3d/sayo/weapons/sayo_katana.glb',
            'art/True3d/sayo/weapons/sayo_saya.glb',
            'art/True3d/shizue/weapons/shizue_katana.glb',
            'art/True3d/shizue/weapons/shizue_saya.glb',
            'art/True3d/shogen/weapons/shogen_katana.glb',
            'art/True3d/shogen/weapons/shogen_saya.glb',
            'art/True3d/tamotsu/weapons/tamotsu_arrow.glb',
            'art/True3d/tamotsu/weapons/tamotsu_quiver.glb',
            'art/True3d/tamotsu/weapons/tamotsu_scimitar.glb',
            'art/True3d/tamotsu/weapons/tamotsu_yumi.glb',
            'art/True3d/yasurugi/weapons/yasurugi_katana.glb',
            'art/True3d/yasurugi/weapons/yasurugi_saya.glb',
        }
        for path in sorted(expected):
            with self.subTest(path=path):
                self.assertIn(path, REQUIRED)
                self.assertTrue(payload_path(path))
        commit = git(REPO, 'rev-parse', 'HEAD').decode().strip()
        roots = sorted({path.rsplit('/', 1)[0] for path in expected})
        dest = self.root / 'stock-props'
        snapshot_payload(REPO, commit, dest, roots=roots)
        actual = {p.relative_to(dest).as_posix() for p in dest.rglob('*') if p.is_file()}
        self.assertEqual(actual, expected)

    def test_gauntlet_shader_is_exported_for_builds_but_not_shipped_raw(self):
        from package_native_windows import REPO, SOURCE_ROOTS
        shader = 'assets/stages/tomb_of_iuchiban_gauntlet.wgsl'
        self.assertIn(shader, SOURCE_ROOTS)
        self.assertTrue((REPO / shader).is_file())
        self.assertFalse(payload_path(shader))

    def test_stage_pieces_ship_climbing_hand_and_steppe_pilot(self):
        from package_native_windows import ASSET_ROOTS, REPO, REQUIRED, SOURCE_ROOTS, STAGE_PIECES
        self.assertEqual(len(STAGE_PIECES), 5)
        self.assertIn('art/setpieces/meshes/setpiece_oni_hand_climb_00001_.glb', STAGE_PIECES)
        for path in STAGE_PIECES:
            with self.subTest(path=path):
                self.assertTrue((REPO / path).is_file())
                self.assertIn(path, ASSET_ROOTS)
                self.assertIn(path, SOURCE_ROOTS)
                self.assertIn(path, REQUIRED)
                self.assertTrue(payload_path(path))
        for spare in ('prepared/steppe_hawk_loop.mp4', 'prepared/bake_steppe_cards.py',
                      'meshes/setpiece_oni_hand_00001_.glb', 'prepared/manifest.json'):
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

    def wardrobe_fixture(self, omit=None):
        catalog_path = 'art/True3d/wardrobe/catalog.json'
        looks = {
            'gendo': ('02-first-listed', '01-second-listed'),
            'natsuko': ('01-lamellar', '02-travel'),
        }
        fighters = {fighter: [{'file': f'art/True3d/wardrobe/{fighter}/{look}.glb'}
                              for look in rows] for fighter, rows in looks.items()}
        catalog = json.dumps({'version': 1, 'fighters': fighters}).encode()
        expected = {row['file'] for rows in fighters.values() for row in rows}
        defaults = {rows[0]['file'] for rows in fighters.values()}
        files = {name: name.encode() for name in expected if name != omit}
        files.update({catalog_path: catalog,
                      'art/True3d/wardrobe/gendo/unregistered.glb': b'experiment',
                      'art/True3d/wardrobe/gendo/reference.png': b'authoring',
                      'assets/music/title.ogg': b'existing runtime file'})
        repo = self.root / 'wardrobe-repo'
        repo.mkdir()
        git(repo, 'init', '-q')
        for name, data in files.items():
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        git(repo, '-c', 'core.autocrlf=false', 'add', '.')
        git(repo, '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid',
            '-c', 'commit.gpgsign=false', 'commit', '-qm', 'wardrobe fixture')
        commit = git(repo, 'rev-parse', 'HEAD').decode().strip()
        (repo / catalog_path).write_bytes(b'{}')  # Must read pinned bytes, not the worktree.
        return repo, commit, catalog_path, catalog, expected, defaults

    def test_wardrobe_all_snapshots_only_registered_glbs_and_the_catalog(self):
        from package_native_windows import snapshot_payload
        repo, commit, catalog_path, catalog, expected, _ = self.wardrobe_fixture()
        dest = self.root / 'all'
        snapshot_payload(repo, commit, dest, 'all', roots=('art/True3d', 'assets'))
        self.assertEqual({p.relative_to(dest).as_posix() for p in dest.rglob('*') if p.is_file()},
                         expected | {catalog_path, 'assets/music/title.ogg'})
        self.assertEqual((dest / catalog_path).read_bytes(), catalog)

    def test_wardrobe_modes_round_trip_exact_members_and_keep_the_catalog(self):
        from package_native_windows import snapshot_payload
        repo, commit, catalog_path, catalog, all_looks, defaults = self.wardrobe_fixture()
        for mode, selected in ((None, set()), ('off', set()), ('default', defaults), ('all', all_looks)):
            with self.subTest(mode=mode):
                dest = self.root / f'{mode}-payload'
                options = {} if mode is None else {'outfits': mode}
                snapshot_payload(repo, commit, dest, roots=('art/True3d', 'assets'), **options)
                output = self.root / f'{mode}.zip'
                source = {'commit': commit}
                if mode in ('all', 'default'):
                    source['outfits'] = mode
                manifest = write_package(dest, output, source)
                self.assertEqual(verify_zip(output, commit), manifest)
                with zipfile.ZipFile(output) as archive:
                    self.assertEqual(set(archive.namelist()), selected | {
                        'manifest.json', catalog_path, 'assets/music/title.ogg'})
                    self.assertEqual(archive.read(catalog_path), catalog)
        self.assertEqual((self.root / 'None.zip').read_bytes(), (self.root / 'off.zip').read_bytes())

    def test_wardrobe_snapshot_rejects_missing_selected_glb(self):
        from package_native_windows import snapshot_payload
        missing = 'art/True3d/wardrobe/gendo/01-second-listed.glb'
        repo, commit, *_ = self.wardrobe_fixture(omit=missing)
        snapshot_payload(repo, commit, self.root / 'default', 'default', roots=('art/True3d', 'assets'))
        with self.assertRaisesRegex(ValueError, 'missing.*01-second-listed'):
            snapshot_payload(repo, commit, self.root / 'all', 'all', roots=('art/True3d', 'assets'))

    def test_wardrobe_verifier_rejects_extra_or_missing_outfits(self):
        from package_native_windows import snapshot_payload
        repo, commit, *_ = self.wardrobe_fixture()
        dest = self.root / 'default'
        snapshot_payload(repo, commit, dest, 'default', roots=('art/True3d', 'assets'))
        output = self.root / 'candidate.zip'
        with self.assertRaisesRegex(ValueError, 'missing.*01-second-listed'):
            write_package(dest, output, {'commit': commit, 'outfits': 'all'})
        unregistered = 'art/True3d/wardrobe/gendo/unregistered.glb'
        (dest / unregistered).write_bytes(b'experiment')
        with self.assertRaisesRegex(ValueError, 'unexpected package path.*unregistered'):
            write_package(dest, output, {'commit': commit, 'outfits': 'default'})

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
