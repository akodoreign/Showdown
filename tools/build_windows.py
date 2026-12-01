"""Package a committed Showdown revision as an offline Windows x64 game."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
PACKAGER = ROOT / "desktop/node_modules/@electron/packager/bin/electron-packager.mjs"
GAME_PATHS = (
    "index.html", "js", "css", "vendor", "assets", "README.md", "CREDITS.md",
    "LICENSE-Traveler.txt", "tools/foley/SOURCES.md",
    "art/True3d/clothing-roster.json", "art/True3d/special-outfits-roster.json",
    "art/True3d/tailoring", ":(glob)art/True3d/*/combat-body.glb",
    ":(glob)art/True3d/*/weapons/**",
)


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def game_paths(sha):
    paths = list(GAME_PATHS)
    for roster, group, fields in [
        ("clothing-roster.json", "fighters", ("file", "fit")),
        ("special-outfits-roster.json", "costumes", ("outfit", "fit_receipt")),
    ]:
        rows = json.loads(git("show", f"{sha}:art/True3d/{roster}"))[group]
        paths.extend("art/True3d/" + row[field] for row in rows for field in fields)
    return paths


def build(commit, output):
    if os.name != "nt":
        raise SystemExit("Build on Windows with Node.js 22.12+ and Python 3.12+.")
    if not PACKAGER.is_file():
        raise SystemExit(r"Install the pinned packager first: npm ci --prefix desktop")
    if output.suffix.lower() != ".zip":
        raise SystemExit("Specify an output .zip file")
    checksum = output.with_name(output.name + ".sha256")
    if output.exists() or checksum.exists():
        raise SystemExit("Output already exists; choose a fresh name.")
    sha = git("rev-parse", "--verify", "--end-of-options", commit + "^{commit}").decode().strip()
    output.parent.mkdir(exist_ok=True, parents=True)
    # Keep deeply nested outfit filenames below MAX_PATH on stock Windows installations.
    with tempfile.TemporaryDirectory(prefix="rs-") as tmp:
        work = Path(tmp)
        source = work / "app"
        game = source / "game"
        game.mkdir(parents=True)
        # A Git archive, not a copy of the working directory: ignore WIP and source-art staging.
        expected = {}
        with subprocess.Popen(["git", "-C", str(ROOT), "archive", sha, "--", *game_paths(sha)],
                              stdout=subprocess.PIPE) as archive:
            with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
                for member in tar:
                    if member.isfile():
                        expected["resources/app/game/" + member.name] = member.size
                    tar.extract(member, game, filter="data")
            archive.stdout.close()
            if archive.wait():
                raise RuntimeError("Could not export the requested revision")
        for name in ("main.cjs", "package.json"):
            (source / name).write_bytes(git("show", f"{sha}:desktop/{name}"))
        pkg = json.loads((source / "package.json").read_bytes())
        (game / "build.json").write_text(json.dumps({"commit": sha, "version": pkg["version"]}) + "\n")
        unpacked = work / "bundle"
        subprocess.run(["node", str(PACKAGER), str(source), pkg["productName"],
                        "--platform=win32", "--arch=x64", "--no-prune", "--no-asar",
                        "--electron-version=" + pkg["config"]["electronVersion"],
                        "--app-version=" + pkg["version"], "--out=" + str(unpacked)], check=True)
        directory, = unpacked.iterdir()
        if not (directory / (pkg["productName"] + ".exe")).is_file():
            raise RuntimeError("Packager did not produce the game executable")
        bundle = work / output.name
        def raise_walk_error(error):
            raise error

        with zipfile.ZipFile(bundle, "x", zipfile.ZIP_DEFLATED, compresslevel=6) as result:
            for root, dirs, filenames in directory.walk(on_error=raise_walk_error):
                dirs.sort()
                for name in sorted(filenames):
                    entry = root / name
                    result.write(entry, entry.relative_to(directory))
            for name, size in expected.items():
                if result.getinfo(name).file_size != size:
                    raise RuntimeError(f"Packaged asset differs in size from Git: {name}")
        if bundle.stat().st_size >= 2 * 1024**3:
            raise RuntimeError("Archive exceeds the GitHub single-asset size limit")
        with bundle.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        checksum_tmp = work / checksum.name
        checksum_tmp.write_text(f"{digest}  {output.name}\n", encoding="ascii")
        shutil.move(bundle, output)
        shutil.move(checksum_tmp, checksum)
        print(f"{output.name}: {output.stat().st_size:,} bytes; commit {sha}; sha256 {digest}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--commit", default="HEAD")
    args = parser.parse_args()
    build(args.commit, args.output.resolve())
