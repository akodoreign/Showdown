"""Use the pinned rust-anything fork to record .010 asset routing and replay the actual Rust resolver."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


DESKTOP = Path(__file__).resolve().parents[1]
BASE = "274d9e92b08ca951147a613f65a9b8020fa7d195"
CASES = (
    ("title", "GET", "game/index.html"),
    ("demo", "GET", "game/demo.html?quick"),
    ("asset-head", "HEAD", "game/assets/sprites3d/sachiko/atlas_0.webp"),
    ("spaces", "GET", "game/outfit%20set/blue.glb"),
    ("encoded-separator", "GET", "game/css%2Fstyle.css"),
    ("wrong-host", "GET", "other/index.html"),
    ("wrong-method", "POST", "game/index.html"),
    ("empty-segment", "GET", "game/js//main.js"),
    ("malformed-escape", "GET", "game/a%G0"),
    ("invalid-utf8", "GET", "game/%FF"),
    ("backslash", "GET", "game/a%5Cb"),
    ("colon", "HEAD", "game/a%3Ab"),
)


def main(update, executable):
    with tempfile.TemporaryDirectory(prefix="rs-port-") as tmp:
        work = Path(tmp)
        shutil.copy(DESKTOP / "tests/original.cjs", work)
        (work / "main.cjs").write_bytes(subprocess.check_output(
            ["git", "show", f"{BASE}:desktop/main.cjs"], cwd=DESKTOP))
        (work / "inputs.jsonl").write_text("".join(
            json.dumps({"name": name, "args": [method, "showdown://" + path]}) + "\n"
            for name, method, path in CASES), encoding="utf-8")
        subprocess.run(["rust-anything", "app", "record", ".", "--inputs", "inputs.jsonl", "--no-traps",
                        "--", "node", "original.cjs", "main.cjs"], cwd=work, check=True)
        recorded = work / "rust/app-cases"
        rows = []
        for name, method, path in CASES:
            output = (recorded / f"{name}.stdout").read_text(encoding="utf-8").strip()
            if not output or (recorded / f"{name}.stderr").stat().st_size:
                raise RuntimeError(f"The original handler failed for {name}")
            rows.append(f"{method}\tshowdown://{path}\t{output}\n")
        capture = DESKTOP / "tests/protocol.tsv"
        if update:
            capture.write_text("".join(rows), encoding="utf-8", newline="\n")
        elif capture.read_text(encoding="utf-8") != "".join(rows):
            raise RuntimeError("The reference recording differs from protocol.tsv")
    subprocess.run(["node", str(DESKTOP / "tests/replay.cjs"), str(executable.resolve())], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path, help="release EXE with WebView2Loader.dll beside it")
    parser.add_argument("--update", action="store_true", help="replace the committed reference fixture")
    args = parser.parse_args()
    main(args.update, args.executable)
