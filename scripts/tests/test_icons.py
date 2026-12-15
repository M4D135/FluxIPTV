from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


@unittest.skipUnless(sys.platform == "darwin", "Requires macOS ImageIO")
class IconTests(unittest.TestCase):
    def test_unexpected_banner_directory_rolls_back_both_catalogs(self):
        script = Path(__file__).resolve().parents[1] / "make-icons.swift"
        with tempfile.TemporaryDirectory(prefix="dock été ") as temp:
            root = Path(temp)
            catalog = root / "FluxIPTVMac/Assets.xcassets"
            television = root / "FluxIPTVMac/AssetsTV.xcassets"
            banner = root / "ports/android/res/drawable-xhdpi/flux_tv_banner.png"
            for folder in (catalog, banner):
                folder.mkdir(parents=True)
                (folder / "marker").write_text("keep")
            binary = root / "icons"
            subprocess.run(["swiftc", script, "-o", binary], check=True)
            result = subprocess.run([binary, root], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"flux_tv_banner.png", result.stderr)
            for folder in (catalog, banner):
                self.assertEqual((folder / "marker").read_text(), "keep")
            self.assertFalse(television.exists())
            self.assertFalse(list(root.glob(".icons-*")))
            (banner / "marker").unlink()
            banner.rmdir()
            for _ in range(2):
                subprocess.run([binary, root], capture_output=True, check=True)
                self.assertTrue(banner.is_file())
                for folder in (catalog, television):
                    self.assertTrue((folder / "Contents.json").is_file())
                self.assertFalse(list(root.glob(".icons-*")))
