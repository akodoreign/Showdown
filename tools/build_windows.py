"""Package a committed Showdown revision as an offline Windows x64 game."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-gnu"
EXE = "Rokugan Showdown.exe"
GAME_PATHS = (
    "index.html", "demo.html", "js", "css", "vendor", "assets", "README.md", "CREDITS.md",
    "LICENSE-Traveler.txt", "tools/foley/SOURCES.md",
    "art/True3d/clothing-roster.json", "art/True3d/special-outfits-roster.json",
    "art/True3d/tailoring", ":(glob)art/True3d/*/combat-body.glb",
    ":(glob)art/True3d/*/weapons/**",
)


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def check_fighter_atlases(sha, actors):
    tracked = set(git("ls-tree", "-r", "--name-only", "-z", sha, "--", "assets/sprites3d").decode().split("\0"))
    missing = []
    for actor in actors:
        prefix = f"assets/sprites3d/{actor}/"
        manifest = prefix + "meta.json"
        if manifest not in tracked:
            missing.append(manifest)
            continue
        meta = json.loads(git("show", f"{sha}:{manifest}"))
        pages, bases = meta.get("pages", []), meta.get("basePages", [])
        if not pages or len(bases) != len(pages) or "idle" not in meta.get("frames", {}):
            raise ValueError(f"{manifest}: incomplete outfit, covered-body or idle frames in {sha}")
        # Both sets of artwork are generated from the same fighter-specific combat pose list.
        pose_list = json.loads(git("show", f"{sha}:assets/sprites/{actor}/meta.json"))["frames"]
        missing_poses = pose_list.keys() - meta["frames"].keys()
        if missing_poses:
            raise ValueError(f"{manifest}: missing {len(missing_poses)} combat poses, including {min(missing_poses)}")
        fit_pages = [fit["page"] for key in ("hemFit", "baseFit") for fit in meta.get(key, []) if fit]
        missing.extend(prefix + p for p in pages + bases + fit_pages if prefix + p not in tracked)
    if missing:
        raise ValueError(f"Missing committed fighter art in {sha}: " + ", ".join(missing))


def game_paths(sha):
    paths = list(GAME_PATHS)
    for roster, group, fields in [
        ("clothing-roster.json", "fighters", ("file", "fit")),
        ("special-outfits-roster.json", "costumes", ("outfit", "fit_receipt")),
    ]:
        rows = json.loads(git("show", f"{sha}:art/True3d/{roster}"))[group]
        if group == "fighters":
            check_fighter_atlases(sha, [row["id"] for row in rows])
        paths.extend("art/True3d/" + row[field] for row in rows for field in fields)
    return paths


def compile_launcher(sha, work):
    source = work / "desktop"
    with tarfile.open(fileobj=io.BytesIO(git("archive", sha, "--", "desktop/src", "desktop/Cargo.toml",
                                             "desktop/Cargo.lock", "desktop/build.rs"))) as tar:
        # Cargo's freshness check uses mtimes. Never restore an old commit timestamp over a newer cached build.
        tar.extractall(work, filter=lambda entry, dest: tarfile.data_filter(entry, dest).replace(mtime=None))
    pkg = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    output = subprocess.run(
        ["cargo", "rustc", "--release", "--locked", "--target", TARGET, "--bin", pkg["name"],
         "--message-format=json-render-diagnostics", "--", "-C", "link-arg=-Wl,--no-insert-timestamp"],
        cwd=source, stdout=subprocess.PIPE, check=True,
    )
    exe = loader = None
    for line in output.stdout.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-artifact" and event["target"]["name"] == pkg["name"] and event["executable"]:
            exe = Path(event["executable"])
        if event["reason"] == "build-script-executed" and "#webview2-com-sys@" in event["package_id"]:
            loader = Path(event["out_dir"]) / "x64/WebView2Loader.dll"
    if not exe or not exe.is_file() or not loader or not loader.is_file():
        raise RuntimeError("Cargo did not produce both the Windows launcher and the matching x64 WebView2 loader")
    return pkg["version"], exe, loader


def build(commit, output):
    if os.name != "nt":
        raise SystemExit("Build on Windows x64 with Rust/MinGW-w64 and Python 3.12+ (see desktop/README.md).")
    if output.suffix.lower() != ".zip":
        raise SystemExit("Specify an output .zip file")
    checksum = output.with_name(output.name + ".sha256")
    if output.exists() or checksum.exists():
        raise SystemExit("Output already exists; choose a fresh name.")
    sha = git("rev-parse", "--verify", "--end-of-options", commit + "^{commit}").decode().strip()
    paths = game_paths(sha)
    output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="rs-") as tmp, tempfile.TemporaryDirectory(dir=output.parent) as stage:
        version, exe, loader = compile_launcher(sha, Path(tmp))
        # Git streams committed game files directly into the final ZIP. No duplicate game tree on disk.
        bundle = Path(stage) / output.name
        subprocess.run(["git", "-C", str(ROOT), "archive", "--format=zip", "-6", "--prefix=game/",
                        "-o", str(bundle), sha, "--", *paths], check=True)
        with zipfile.ZipFile(bundle, "a") as result:
            stamp = result.getinfo("game/demo.html").date_time
            result.getinfo("game/index.html")
            for name, content in (
                (EXE, exe.read_bytes()),
                ("WebView2Loader.dll", loader.read_bytes()),
                ("Desktop README.md", git("show", f"{sha}:desktop/README.md")),
                ("Play Demo.bat", f'@start "" "%~dp0{EXE}" --demo\r\n'.encode("ascii")),
                ("game/build.json", (json.dumps({"commit": sha, "version": version}) + "\n").encode()),
            ):
                if name in result.NameToInfo:
                    raise RuntimeError(f"Unexpected duplicate ZIP member: {name}")
                result.writestr(zipfile.ZipInfo(name, stamp), content, compress_type=zipfile.ZIP_DEFLATED)
        if bundle.stat().st_size >= 2 * 1024**3:
            raise RuntimeError("Archive exceeds the GitHub single-asset size limit")
        with zipfile.ZipFile(bundle) as result:
            corrupt = result.testzip()
            if corrupt:
                raise RuntimeError(f"ZIP CRC check failed for {corrupt}")
        with bundle.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        checksum_tmp = Path(stage) / checksum.name
        checksum_tmp.write_text(f"{digest}  {output.name}\n", encoding="ascii")
        bundle.rename(output)
        checksum_tmp.rename(checksum)
        print(f"{output.name}: {output.stat().st_size:,} bytes; commit {sha}; sha256 {digest}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--commit", default="HEAD")
    args = parser.parse_args()
    build(args.commit, args.output.resolve())
