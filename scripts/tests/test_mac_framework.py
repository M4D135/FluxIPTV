from pathlib import Path
import runpy
import sys
import tempfile
import unittest


SCRIPTS = Path(__file__).resolve().parents[1]


class FrameworkTests(unittest.TestCase):
    def test_only_complete_frameworks_reach_the_build_product(self):
        source = (SCRIPTS / "prepare-mac-decoder.sh").read_text()
        self.assertIn('dest="$stage/VLCKit.framework"', source)
        self.assertNotIn('dest="$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH/VLCKit.framework"', source)
        self.assertLess(source.index("codesign "), source.index("replace_mac_framework.py"))

    @unittest.skipUnless(sys.platform == "darwin", "Requires macOS renamex_np")
    def test_decoder_is_exchanged_without_merging_or_losing_its_predecessor(self):
        install = runpy.run_path(str(SCRIPTS / "replace_mac_framework.py"))["install"]
        with tempfile.TemporaryDirectory(prefix="dock été ") as temp:
            root = Path(temp)
            final = root / "VLCKit.framework"
            for name in ("old", "new"):
                candidate = root / name / final.name
                binary = candidate / "Versions/A/VLCKit"
                binary.parent.mkdir(parents=True)
                binary.write_text(name)
                with self.assertRaises(ValueError):
                    install(candidate, final)
                if name == "new":
                    self.assertEqual((final / "Versions/A/VLCKit").read_text(), "old")
                (candidate / "Resources").mkdir()
                (candidate / "Resources/COPYING.txt").write_text("fixture")
                (candidate / name).touch()
                install(candidate, final)
                self.assertEqual((final / "Versions/A/VLCKit").read_text(), name)
            self.assertFalse((final / "old").exists())
            self.assertTrue((candidate / "old").exists())
            other = root / "other"
            other.symlink_to(final)
            with self.assertRaises(ValueError):
                install(candidate, other)
            self.assertTrue(other.is_symlink())

    @unittest.skipUnless(sys.platform == "darwin", "Requires macOS renamex_np")
    def test_xcode_creates_empty_output_parents_before_the_decoder_phase(self):
        install = runpy.run_path(str(SCRIPTS / "replace_mac_framework.py"))["install"]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source, target = root / "incoming", root / "VLCKit.framework"
            (source / "Versions/A").mkdir(parents=True)
            (source / "Versions/A/VLCKit").write_text("new")
            (source / "Resources").mkdir()
            (source / "Resources/COPYING.txt").write_text("notice")
            leaf = target / "Versions/A"
            leaf.mkdir(parents=True)
            for directory in (target, leaf.parent, leaf):
                extra = directory / "unknown"
                extra.write_text("keep")
                with self.assertRaises(ValueError):
                    install(source, target)
                self.assertEqual(extra.read_text(), "keep")
                extra.unlink()
            leaf.rmdir()
            empty = root / "outside"
            empty.mkdir()
            leaf.symlink_to(empty)
            with self.assertRaises(ValueError):
                install(source, target)
            leaf.unlink()
            leaf.mkdir()
            install(source, target)
            self.assertEqual((leaf / "VLCKit").read_text(), "new")
