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
    def test_missing_original_model_and_rig(self):
        names = b"art/True3d/natsuko/weapons/fit.json\0"
        equipment = b'{"roster_weapon":"fists","assets":[]}'
        with patch.object(pack, "git", side_effect=[names, b'{"figures":{}}', equipment]):
            with self.assertRaises(ValueError) as error:
                pack.check_fighter_models("abcdef", [{"id": "natsuko", "file": "natsuko/natsuko_base.glb"}])
        self.assertIn("art/True3d/natsuko/natsuko_base.glb", str(error.exception))
        self.assertIn("figures.natsuko", str(error.exception))

    def test_missing_committed_weapon(self):
        fighter = {"id": "natsuko", "file": "natsuko/natsuko_base.glb"}
        names = b"art/True3d/natsuko/natsuko_base.glb\0art/True3d/natsuko/weapons/fit.json\0"
        for assets in ([], [{"file": "yari.glb", "role": "primary", "kind": "yari"}]):
            equipment = json.dumps({"roster_weapon": "yari", "assets": assets}).encode()
            with self.subTest(assets=assets), patch.object(pack, "git", side_effect=[
                names, b'{"figures":{"natsuko":{}}}', equipment,
            ]):
                with self.assertRaises(ValueError) as error:
                    pack.check_fighter_models("abcdef", [fighter])
                self.assertIn("weapon" if not assets else "yari.glb", str(error.exception))

    def test_committed_game_and_launcher(self):
        with tempfile.TemporaryDirectory(prefix="rs-fixture-") as tmp:
            root = Path(tmp)
            for name in ("Cargo.toml", "Cargo.lock", "build.rs", "README.md", "src/main.rs", "src/lib.rs"):
                dest = root / "desktop" / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / "desktop" / name, dest)
            runtime_art = [
                "art/True3d/wardrobe/catalog.json", "art/True3d/wardrobe/test/01-look.glb",
                "art/True3d/hair/test/fit.json", "art/True3d/hair/test/portrait.glb",
                "art/True3d/decal-v2/weapons/placements.js", "art/True3d/decal-v2/outfits/mark.png",
            ]
            paths = [p for p in pack.GAME_PATHS if not p.startswith(":") and p not in runtime_art]
            for i, p in enumerate(paths):
                if p in ("js", "css", "vendor", "assets"):
                    paths[i] += "/sample"
            for p in set(paths + runtime_art + ["art/True3d/test/test_base.glb",
                      "art/True3d/test/weapons/model.glb", "art/True3d/test/wardrobe/armor.glb",
                      "art/True3d/hair/test/courier-previous.glb"]):
                path = root / p
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            (root / "art/True3d/roster-receipt.json").write_text('{"fighters":[]}')
            (root / "js/showdown-rig.json").write_text('{"figures":{}}')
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
                self.assertEqual(json.loads(archive.read("game/build.json")), {"commit": sha, "version": "0.91.1"})
                for name in (pack.EXE, "WebView2Loader.dll"):
                    self.assertEqual(archive.read(name)[:2], b"MZ")
                self.assertIn(b"--demo", archive.read("Play Demo.bat"))
                for name in runtime_art:
                    self.assertEqual(archive.read("game/" + name), b"fixture")
                self.assertNotIn("game/art/True3d/hair/test/courier-previous.glb", archive.namelist())
            digest = hashlib.sha256(output.read_bytes()).hexdigest()
            self.assertEqual((root / "test.zip.sha256").read_text(), f"{digest}  test.zip\n")


if __name__ == "__main__":
    unittest.main()
