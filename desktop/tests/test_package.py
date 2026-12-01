"""Exercise the actual Rust build and ZIP writer without another multi-GB game bundle."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import build_windows as pack


@unittest.skipUnless(os.name == "nt", "Windows x64 packaging")
class PackageTest(unittest.TestCase):
    def test_incomplete_committed_atlas(self):
        names = "assets/sprites3d/natsuko/meta.json\0assets/sprites3d/natsuko/atlas_0.webp\0"
        meta = {"pages": ["atlas_0.webp"], "basePages": ["base_0.webp"], "frames": {"idle": [0]}}
        manifest = json.dumps(meta).encode()
        with patch.object(pack, "git", side_effect=[names.encode(), manifest, manifest]):
            with self.assertRaises(ValueError) as error:
                pack.check_fighter_atlases("abcdef", ["natsuko", "rensei"])
        self.assertIn("assets/sprites3d/natsuko/base_0.webp", str(error.exception))
        self.assertIn("assets/sprites3d/rensei/meta.json", str(error.exception))
        with patch.object(pack, "git", side_effect=[names.encode(), manifest, b'{"frames":{"idle":[],"heavy_s":[]}}']):
            with self.assertRaisesRegex(ValueError, "missing 1 combat poses, including heavy_s"):
                pack.check_fighter_atlases("abcdef", ["natsuko"])

    def test_missing_committed_atlas_patch(self):
        prefix = "assets/sprites3d/sachiko/"
        names = "\0".join(prefix + file for file in ("meta.json", "atlas_0.webp", "base_0.webp"))
        frames = b'{"frames":{"idle":[0]}}'
        for field, page in (("hemFit", "hem_0.webp"), ("baseFit", "hair_0.webp")):
            meta = {**json.loads(frames), "pages": ["atlas_0.webp"], "basePages": ["base_0.webp"],
                    field: [{"page": page, "rects": [[1, 2, 3, 4]]}]}
            with self.subTest(field=field), patch.object(
                pack, "git", side_effect=[names.encode(), json.dumps(meta).encode(), frames]
            ):
                with self.assertRaises(ValueError) as error:
                    pack.check_fighter_atlases("abcdef", ["sachiko"])
                self.assertIn(prefix + page, str(error.exception))

    def test_committed_game_and_launcher(self):
        with tempfile.TemporaryDirectory(prefix="rs-fixture-") as tmp:
            root = Path(tmp)
            for name in ("Cargo.toml", "Cargo.lock", "build.rs", "README.md", "src/main.rs", "src/lib.rs"):
                dest = root / "desktop" / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / "desktop" / name, dest)
            paths = [p for p in pack.GAME_PATHS if not p.startswith(":")]
            for i, p in enumerate(paths):
                if p in ("js", "css", "vendor", "assets", "art/True3d/tailoring"):
                    paths[i] += "/sample"
            for p in paths + ["art/True3d/test/combat-body.glb", "art/True3d/test/weapons/model.glb"]:
                path = root / p
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            for roster, group in (("clothing-roster.json", "fighters"), ("special-outfits-roster.json", "costumes")):
                (root / "art/True3d" / roster).write_text(json.dumps({group: []}))
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@localhost", "-c",
                            "commit.gpgSign=false", "commit", "-qm", "fixture"], cwd=root, check=True)
            sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
            (root / "demo.html").write_bytes(b"uncommitted")
            (root / "desktop/src/main.rs").write_text("deliberately not compilable")
            output = root / "test.zip"
            with patch.object(pack, "ROOT", root):
                pack.build(sha, output)
                repeat = root / "repeat.zip"
                pack.build(sha, repeat)
            self.assertEqual(output.read_bytes(), repeat.read_bytes())
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(archive.read("game/demo.html"), b"fixture")
                self.assertEqual(json.loads(archive.read("game/build.json")), {"commit": sha, "version": "0.1.1"})
                for name in (pack.EXE, "WebView2Loader.dll"):
                    self.assertEqual(archive.read(name)[:2], b"MZ")
                self.assertIn(b"--demo", archive.read("Play Demo.bat"))
            digest = hashlib.sha256(output.read_bytes()).hexdigest()
            self.assertEqual((root / "test.zip.sha256").read_text(), f"{digest}  test.zip\n")


if __name__ == "__main__":
    unittest.main()
