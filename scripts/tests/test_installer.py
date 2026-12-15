from pathlib import Path
import subprocess
import tempfile
import unittest


INSTALLER = Path(__file__).resolve().parents[2] / "Installer Dock IPTV.command"


class InstallerTests(unittest.TestCase):
    def test_only_a_previous_dock_bundle_can_be_replaced(self):
        # Exercise only the destination check and backup on disposable files.
        source = INSTALLER.read_text()
        backup = source[source.index('if [[ -e "$DEST" || -L "$DEST" ]]; then'):source.index("SWAPPING=1")]
        with tempfile.TemporaryDirectory(prefix="dock été ") as temp:
            root = Path(temp)
            stage = root / "stage"
            stage.mkdir()
            dest = root / "FluxIPTV.app"
            previous = stage / "previous.app"

            def check(valid):
                result = subprocess.run(["bash", "-euc", """
DEST=$1 STAGE=$2
plutil() { cat "${@: -1}"; }
""" + backup, "fixture", dest, stage], capture_output=True)
                self.assertEqual(result.returncode == 0, valid, result.stderr)

            check(True)
            dest.write_text("keep")
            check(False)
            self.assertEqual(dest.read_text(), "keep")
            dest.unlink()
            dest.symlink_to(root / "absent")
            check(False)
            self.assertTrue(dest.is_symlink())
            dest.unlink()
            (dest / "Contents").mkdir(parents=True)
            check(False)
            info = dest / "Contents/Info.plist"
            info.write_text("org.example.other")
            check(False)
            self.assertFalse(previous.exists())
            info.write_text("com.m4d135.FluxIPTV")
            check(True)
            self.assertTrue((previous / "Contents/Info.plist").is_file())
