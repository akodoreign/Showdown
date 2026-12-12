#!/usr/bin/env python3
"""Build/verify a review-only native Showdown Windows x64 ZIP from a pinned Git commit."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile

REPO = Path(__file__).resolve().parents[2]
TARGET = 'x86_64-pc-windows-msvc'
LAUNCHER = 'Rokugan Showdown.exe'
APP = 'rokugan-app.exe'
MOTION = 'js/anim/local-motions-pack'
CANONICAL_MOTION_TREE = 'c45c445d688e5fb0c7c71f9420978f8118e705d0'  # v0.91.2
MOTION_RELEASE_COMMIT = 'd4edea08888bc81f9860ade2a6d206be7573fa1d'
NOTICES = ('CREDITS.md', 'LICENSE-Traveler.txt', 'tools/foley/SOURCES.md',
           'rust/crates/ui/assets/fonts/OFL-ShipporiMincho.txt')
STAGE_PIECES = (
    'art/setpieces/meshes/setpiece_persimmon_horse_00001_.glb',
    'art/setpieces/meshes/setpiece_oni_hand_climb_00001_.glb',
    *(f'art/setpieces/prepared/steppe_{kind}_card.webp' for kind in ('grass', 'hawk', 'cloud_camp')),
)
ASSET_ROOTS = ('assets', 'art/True3d', MOTION, *NOTICES, *STAGE_PIECES)
# The Tomb shader is compiled into the binary. The precise Steppe runtime
# inputs are also present in the source snapshot for the CPU asset gates.
# Cargo resolves every workspace member. anim/build.rs embeds selected bank
# records at compile time; neither source bank belongs in the player payload.
SOURCE_ROOTS = ('rust/Cargo.toml', 'rust/Cargo.lock', 'rust/crates', 'rust/tools/motion-parity',
                'js/anim/humanoid-motions.json', 'js/anim/humanoid-motions.bin',
                'assets/stages/tomb_of_iuchiban_gauntlet.wgsl', *STAGE_PIECES)
ROSTER = 'art/True3d/roster-receipt.json'
# Explicit runtime artwork only. Do not admit arbitrary layer experiments or source paint.
STAGE_IDS = ('dragon_monastery', 'kaiu_wall', 'kakita_garden', 'lion_ford', 'phoenix_temple',
             'plains_of_thunder', 'river_bridge', 'scorpion_rooftops', 'squid_shrine',
             'tomb_of_iuchiban', 'unicorn_steppe')
STAGE_ART = tuple(f'assets/stages/{stage}{suffix}' for stage in STAGE_IDS
                  for suffix in ('.webp', '_depth.png', '_middle.webp', '_far.webp'))
WARDROBE = 'art/True3d/wardrobe'
WARDROBE_CATALOG = f'{WARDROBE}/catalog.json'
OUTFIT_MODES = ('off', 'default', 'all')
REQUIRED = (*NOTICES, *STAGE_ART, *STAGE_PIECES, ROSTER, WARDROBE_CATALOG,
            'assets/sfx/sfx.json', 'assets/stages/stages.json',
            'art/True3d/bosses/iuchiban/true-form.glb',
            # Exact runtime meshes ordinary Stock fights request, admitted in every
            # --outfits mode. Blades, hip saya and the yari resolve through
            # app/runtime/held_prop.rs; Tamotsu's scimitar and the jitte/shuriken/
            # yumi/arrow/quiver extras through held_prop/stock.rs; hair portraits,
            # signature bands and Natsuko's right-arm guard through render's
            # assets/stock.rs. Catalog wardrobe GLBs stay mode-gated separately.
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
            f'{MOTION}/manifest.json')
PATTERNS = tuple(re.compile(p) for p in (
    r'art/True3d/([a-z0-9_]+)/\1_base\.glb',
    r'assets/arenas/[a-z0-9_]+\.glb',
    r'assets/busts/[a-z0-9_]+/[a-z0-9_-]+\.png',
    r'assets/sfx/[a-zA-Z0-9_-]+\.ogg',
    r'assets/music/[a-z0-9_]+\.ogg',
    r'assets/voice/(?:en|ja)/[a-z0-9_]+/(?:[a-zA-Z0-9_-]+\.ogg|voice\.json)',
    rf'{MOTION}/[a-z0-9_-]+/[a-z0-9_]+\.json',
))


def git(repo, *args):
    return subprocess.check_output(['git', '-C', str(repo), *args])


def payload_path(name, outfits=frozenset()):
    return name in outfits or name in REQUIRED or any(pattern.fullmatch(name) for pattern in PATTERNS)


def wardrobe_paths(catalog, mode):
    """Select exact v1 registry paths, never a blanket wardrobe glob."""
    if mode not in OUTFIT_MODES:
        raise ValueError(f'unknown outfit mode: {mode!r}')
    if mode == 'off':
        return set()
    if (not isinstance(catalog, dict) or catalog.get('version') != 1
            or not isinstance(catalog.get('fighters'), dict)):
        raise ValueError('expected a version 1 wardrobe catalog with fighter lists')
    all_paths, defaults = set(), set()
    for fighter, rows in catalog['fighters'].items():
        if not re.fullmatch('[a-z0-9_]+', fighter) or not isinstance(rows, list):
            raise ValueError(f'invalid wardrobe fighter list: {fighter!r}')
        for i, row in enumerate(rows):
            name = row.get('file') if isinstance(row, dict) else None
            if not isinstance(name, str) or not re.fullmatch(rf'{WARDROBE}/{fighter}/[a-z0-9_-]+\.glb', name):
                raise ValueError(f'invalid wardrobe GLB path for {fighter}: {name!r}')
            if name in all_paths:
                raise ValueError(f'duplicate wardrobe GLB path: {name}')
            all_paths.add(name)
            if i == 0:
                defaults.add(name)
    return all_paths if mode == 'all' else defaults


def motion_policy(tree):
    if tree != CANONICAL_MOTION_TREE:
        raise ValueError('motion tree differs from the v0.91.2 credited pack; review before bundling')


def snapshot(repo, commit, roots, dest, include=lambda _: True):
    """Export regular files only, without consulting the checkout or staging a worktree."""
    dest.mkdir(parents=True, exist_ok=True)
    seen = set()
    with subprocess.Popen(['git', '-C', str(repo), '-c', 'core.autocrlf=false', 'archive', '--format=tar',
                           commit, '--', *roots], stdout=subprocess.PIPE) as process:
        try:
            with tarfile.open(fileobj=process.stdout, mode='r|') as tar:
                for entry in tar:
                    if entry.isdir() or not include(entry.name):
                        continue
                    if (not entry.isfile() or '\\' in entry.name or ':' in entry.name
                            or any(p in ('', '.', '..') for p in entry.name.split('/'))):
                        raise ValueError(f'not a safe regular Git archive file: {entry.name}')
                    if entry.name.casefold() in seen:
                        raise ValueError(f'duplicate Windows path: {entry.name}')
                    seen.add(entry.name.casefold())
                    path = dest / entry.name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    source = tar.extractfile(entry)
                    if source is None:
                        raise ValueError(f'no data for archive file: {entry.name}')
                    with source, path.open('xb') as out:
                        shutil.copyfileobj(source, out)
        except BaseException:
            process.kill()
            raise
        if process.wait():
            raise ValueError(f'git archive failed for {commit}: {roots}')


def snapshot_payload(repo, commit, dest, outfits='off', *, roots=ASSET_ROOTS):
    catalog = json.loads(git(repo, 'show', f'{commit}:{WARDROBE_CATALOG}')) if outfits != 'off' else None
    selected = wardrobe_paths(catalog, outfits)
    snapshot(repo, commit, roots, dest, lambda name: payload_path(name, selected))
    missing = sorted(name for name in selected if not (dest / name).is_file())
    if missing:
        raise ValueError(f'missing pinned wardrobe GLBs: {missing}')


def sha_file(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def read_json(path):
    return json.loads(path.read_text(encoding='utf-8'))


def motion_target_status(target, current, previous, released):
    if target == current:
        return 'current'
    if target and target == previous == released:
        return 'previous'
    return 'stale'


def audit_runtime(root, released_receipt):
    def require(path):
        if not (root / path).is_file():
            raise ValueError(f'missing pinned runtime file: {path}')

    for path in REQUIRED:
        require(path)
    digests = {}
    released = {entry['id']: entry['glb_sha256'] for entry in released_receipt['fighters']}
    for entry in read_json(root / ROSTER)['fighters']:
        actor = entry['id']
        path = f'art/True3d/{actor}/{actor}_base.glb'
        require(path)
        digest = sha_file(root / path)
        if digest != entry['glb_sha256']:
            raise ValueError(f'base model does not match pinned receipt: {path}')
        digests[actor] = (digest, entry.get('previous_glb_sha256'), released.get(actor))
    rows = read_json(root / MOTION / 'manifest.json')
    paths = {f'{row["folder"]}/{actor}.json' for row in rows for actor in row['previewActors']}
    actual = {p.relative_to(root / MOTION).as_posix() for p in (root / MOTION).glob('*/*.json')}
    # Preview actors are a subset: the reviewed release tree includes retargets
    # outside preview casting. Keep the exact reviewed data tree, not just previews.
    folders = {row['folder'] for row in rows}
    if (len(rows) != 68 or len(folders) != len(rows) or len(actual) != 1005
            or not paths <= actual or {Path(p).parent.name for p in actual} != folders):
        raise ValueError(f'pinned motion manifest/clip closure failed: {len(rows)} sets; {len(actual)} clips; '
                         f'missing={sorted(paths - actual)[:5]}')
    statuses = Counter()
    stale = []
    for name in sorted(actual):
        target = read_json(root / MOTION / name)['targetSha256']
        hashes = digests.get(Path(name).stem)
        status = motion_target_status(target, *hashes) if hashes else 'stale'
        statuses[status] += 1
        if status == 'stale':
            stale.append(name)
    if stale:
        raise ValueError(f'motion target hashes differ from current or released previous receipt ({len(stale)}): '
                         f'{stale[:5]}')
    if set(read_json(root / 'assets/stages/stages.json')) != set(STAGE_IDS):
        raise ValueError('pinned stage catalog differs from runtime artwork allowlist')
    for arena in STAGE_IDS:
        if arena != 'tomb_of_iuchiban':
            require(f'assets/arenas/{arena}.glb')
    return {'sets': len(rows), 'clips': len(actual), 'current_targets': statuses['current'],
            'previous_targets': statuses['previous']}


def require_x64_pe(path):
    with path.open('rb') as stream:
        if stream.read(2) != b'MZ':
            raise ValueError(f'not a Windows PE executable: {path}')
        stream.seek(0x3c)
        stream.seek(int.from_bytes(stream.read(4), 'little'))
        if stream.read(6) != b'PE\0\0\x64\x86':
            raise ValueError(f'not an x64 Windows PE executable: {path}')
        stream.seek(18, os.SEEK_CUR)
        if stream.read(2) != struct.pack('<H', 0x20b):
            raise ValueError(f'not a PE32+ executable: {path}')


def sidecar(path):
    return path.with_suffix(path.suffix + '.sha256')


def write_package(payload, output, source):
    if output.exists() or sidecar(output).exists():
        raise FileExistsError(f'refusing to overwrite {output} or its sidecar')
    files = sorted(p for p in payload.rglob('*') if p.is_file())
    manifest = {'schema': 1, 'source': source, 'files': [
        {'path': p.relative_to(payload).as_posix(), 'size': p.stat().st_size, 'sha256': sha_file(p)}
        for p in files]}
    wrote_zip = wrote_sidecar = False
    try:
        with output.open('xb') as stream:
            wrote_zip = True
            with zipfile.ZipFile(stream, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=5) as z:
                for p in files:
                    info = zipfile.ZipInfo(p.relative_to(payload).as_posix())
                    info.compress_type = zipfile.ZIP_DEFLATED
                    info.file_size = p.stat().st_size
                    with p.open('rb') as data, z.open(info, 'w') as member:
                        shutil.copyfileobj(data, member)
                z.writestr('manifest.json', json.dumps(manifest, indent=2) + '\n')
        with sidecar(output).open('x', encoding='ascii', newline='\n') as file:
            wrote_sidecar = True
            file.write(f'{sha_file(output)}  {output.name}\n')
        verify_zip(output, source['commit'])
    except BaseException:
        if wrote_zip:
            output.unlink(missing_ok=True)
        if wrote_sidecar:
            sidecar(output).unlink(missing_ok=True)
        raise
    return manifest


def verify_zip(output, commit):
    if sidecar(output).read_text(encoding='ascii').strip() != f'{sha_file(output)}  {output.name}':
        raise ValueError('ZIP SHA-256 sidecar mismatch')
    with zipfile.ZipFile(output) as z:
        manifest = json.loads(z.read('manifest.json'))
        if manifest['schema'] != 1 or manifest['source']['commit'] != commit:
            raise ValueError(f'wrong manifest schema or source commit (expected {commit})')
        expected = {row['path']: row for row in manifest['files']}
        names = z.namelist()
        if (len(expected) != len(manifest['files']) or len({n.casefold() for n in names}) != len(names)
                or set(names) != {*expected, 'manifest.json'}):
            raise ValueError('ZIP members differ from unique manifest paths')
        outfits = manifest['source'].get('outfits', 'off')
        catalog = None
        if outfits in OUTFIT_MODES[1:]:
            if WARDROBE_CATALOG not in expected:
                raise ValueError(f'missing wardrobe catalog: {WARDROBE_CATALOG}')
            catalog = json.loads(z.read(WARDROBE_CATALOG))
        selected = wardrobe_paths(catalog, outfits)
        missing = selected - expected.keys()
        if missing:
            raise ValueError(f'missing packaged wardrobe GLBs: {sorted(missing)}')
        for name, row in expected.items():
            if not (payload_path(name, selected) or name in (APP, LAUNCHER, 'README.txt')):
                raise ValueError(f'unexpected package path: {name}')
            with z.open(name) as member:
                digest = hashlib.sha256()
                for block in iter(lambda: member.read(1024 * 1024), b''):
                    digest.update(block)
            if digest.hexdigest() != row['sha256'] or z.getinfo(name).file_size != row['size']:
                raise ValueError(f'archive content does not match manifest: {name}')
    return manifest


def build(output, commit, scratch, target_cache, outfits='off'):
    if os.name != 'nt':
        raise ValueError('this packager builds on Windows with the x64 MSVC Rust target')
    if output.exists() or sidecar(output).exists():
        raise FileExistsError(f'refusing to overwrite {output} or its sidecar')
    for path in (scratch, output, target_cache):
        if path and path.is_relative_to(REPO):
            raise ValueError(f'build/output paths must be outside the checkout: {path}')
    resolved = git(REPO, 'rev-parse', '--verify', f'{commit}^{{commit}}').decode().strip()
    if resolved != commit:
        raise ValueError('source must name the commit itself')
    tree = git(REPO, 'rev-parse', '--verify', f'{commit}:{MOTION}').decode().strip()
    motion_policy(tree)
    scratch.mkdir(parents=True, exist_ok=True)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='native-', dir=scratch) as temp:
        work = Path(temp)
        source, payload = work / 'source', work / 'payload'
        snapshot(REPO, commit, SOURCE_ROOTS, source)
        snapshot_payload(REPO, commit, payload, outfits)
        released_receipt = json.loads(git(REPO, 'show', f'{MOTION_RELEASE_COMMIT}:{ROSTER}'))
        motion_audit = audit_runtime(payload, released_receipt)
        env = os.environ.copy()
        for key in list(env):
            if (key in {'RUSTFLAGS', 'RUSTC', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER',
                        'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS', 'CARGO_BUILD_RUSTC',
                        'CARGO_BUILD_RUSTC_WRAPPER', 'CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER'}
                    or key.startswith('CARGO_TARGET_')):
                env.pop(key)
        # Static MSVC/UCRT avoids requiring a separately installed VC redistributable.
        env['RUSTFLAGS'] = '-C target-feature=+crt-static'
        # Explicit paths, target and lock; no arbitrary prebuilt EXE input.
        target = target_cache or work / 'target'
        rustc = subprocess.check_output(['rustc', '--version'], cwd=source, env=env, text=True).strip()
        cargo = subprocess.check_output(['cargo', '--version'], cwd=source, env=env, text=True).strip()
        command = ['cargo', 'build', '--offline', '--locked', '--release', '--target', TARGET,
                   '--target-dir', str(target), '--manifest-path', str(source / 'rust/Cargo.toml'),
                   '-p', 'rokugan-app', '--bin', 'rokugan-app']
        print(f'Building {commit} with {rustc}; {cargo}', flush=True)
        subprocess.run(command, cwd=source, env=env, check=True)
        shutil.copyfile(target / TARGET / 'release' / APP, payload / APP)
        # Capture exactly the tool bytes used for the candidate, not the app tree.
        launcher_source = work / 'native_windows_launcher.rs'
        shutil.copyfile(Path(__file__).with_name(launcher_source.name), launcher_source)
        launcher_exe = work / LAUNCHER
        subprocess.run(['rustc', '--edition=2024', '--target', TARGET, '-Dwarnings', '-O',
                        '-C', 'target-feature=+crt-static', str(launcher_source), '-o', str(launcher_exe)],
                       cwd=source, env=env, check=True)
        shutil.copyfile(launcher_exe, payload / LAUNCHER)
        for name in (APP, LAUNCHER):
            require_x64_pe(payload / name)
        (payload / 'README.txt').write_text(
            'Rokugan Showdown — native Windows x64 review candidate\n\n'
            'Extract the entire ZIP. Run Rokugan Showdown.exe, not the internal rokugan-app.exe.\n'
            'Keep both EXEs next to assets, art and js. The launcher points the native game at\n'
            'this folder; no browser, WebView2, local server, or Python is needed to play.\n'
            'Settings and story progress use %LOCALAPPDATA%\\RokuganShowdown.\n'
            'See CREDITS.md and notices for asset attribution; its legacy launcher paragraph\n'
            'does not apply to this candidate. Unpublished U8 review build.\n', encoding='utf-8')
        manifest = write_package(payload, output, {
            'commit': commit, 'method': 'git archive + cargo build --offline --locked --release',
            'target': TARGET, 'crt': 'static', 'cargo': cargo, 'rustc': rustc,
            'cargo_lock_sha256': sha_file(source / 'rust/Cargo.lock'), 'motion_tree': tree,
            'motion_prior_release_commit': MOTION_RELEASE_COMMIT, 'motion_audit': motion_audit,
            'launcher_source_sha256': sha_file(launcher_source),
            'packager_source_sha256': sha_file(Path(__file__)),
            **({'outfits': outfits} if outfits != 'off' else {}),
        })
    print(f'{output} ({len(manifest["files"])} payload files; source {commit})')
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('zip', type=Path)
    parser.add_argument('--commit', required=True, help='full 40-character source commit')
    parser.add_argument('--verify', action='store_true', help='only verify ZIP and sidecar')
    parser.add_argument('--scratch', type=Path, help='required outside-checkout scratch directory for a build')
    parser.add_argument('--target-cache', type=Path, help='optional trusted external Cargo target dir')
    parser.add_argument('--outfits', choices=OUTFIT_MODES, default='off',
                        help='build with no outfit GLBs (off; default), the first catalog look per fighter '
                             '(default), or every registered look (all)')
    args = parser.parse_args()
    if not re.fullmatch('[0-9a-f]{40}', args.commit) or args.zip.suffix.lower() != '.zip':
        parser.error('a full lowercase commit SHA and a .zip output are required')
    if not args.verify and args.scratch is None:
        parser.error('build requires --scratch')
    try:
        if args.verify:
            result = verify_zip(args.zip.resolve(), args.commit)
            print(f'OK: {len(result["files"])} payload files; source {args.commit}')
        else:
            build(args.zip.resolve(), args.commit, args.scratch.resolve(),
                  args.target_cache and args.target_cache.resolve(), outfits=args.outfits)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError, zipfile.BadZipFile) as exc:
        sys.exit(f'native package: {exc}')


if __name__ == '__main__':
    main()
