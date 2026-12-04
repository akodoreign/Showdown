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
    "art/True3d/roster-receipt.json", ":(glob)art/True3d/*/*_base.glb",
    ":(glob)art/True3d/*/weapons/**", ":(glob)art/True3d/*/wardrobe/*.glb",
    ":(glob)art/True3d/wardrobe/**", ":(glob)art/True3d/hair/**", ":(glob)art/True3d/decal-v2/**",
    ":(exclude,glob)art/True3d/hair/**/*-previous.glb",
)


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def check_fighter_models(sha, fighters):
    tracked = set(git("ls-tree", "-r", "--name-only", "-z", sha, "--", "art/True3d", "js").decode().split("\0"))
    rig = json.loads(git("show", f"{sha}:js/showdown-rig.json"))
    missing = []
    for fighter in fighters:
        actor = fighter["id"]
        model = "art/True3d/" + fighter["file"]
        if model not in tracked:
            missing.append(model)
        if armor := fighter.get("armor"):
            armor_model = "art/True3d/" + armor["file"]
            if armor_model not in tracked:
                missing.append(armor_model)
        if fighter.get("bindPose"):
            continue
        if actor not in rig["figures"]:
            missing.append(f"js/showdown-rig.json:figures.{actor}")
        prefix = f"art/True3d/{actor}/weapons/"
        manifest = prefix + "fit.json"
        if manifest not in tracked:
            missing.append(manifest)
            continue
        equipment = json.loads(git("show", f"{sha}:{manifest}"))
        if equipment["roster_weapon"] != "fists" and not any(
            item["role"] == "primary" and item["kind"] == equipment["roster_weapon"]
            for item in equipment["assets"]
        ):
            raise ValueError(f"{manifest}: missing primary weapon")
        missing.extend(prefix + item["file"] for item in equipment["assets"] if prefix + item["file"] not in tracked)
    if missing:
        raise ValueError(f"Missing committed True3D fighter assets in {sha}: " + ", ".join(missing))


def game_paths(sha):
    roster = json.loads(git("show", f"{sha}:art/True3d/roster-receipt.json"))
    check_fighter_models(sha, roster["fighters"])
    return list(GAME_PATHS)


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
