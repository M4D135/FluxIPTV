import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("update_files", ROOT / "deploy/web/update_files.py")
update_files = importlib.util.module_from_spec(spec)
spec.loader.exec_module(update_files)


class UpdateFilesTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(prefix="dock été ")
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.outputs = []
        for name in ("proof", "new", "summary", "feed"):
            folder = self.root / ("web" if name == "feed" else "packages")
            stage = folder / "stage"
            stage.mkdir(parents=True, exist_ok=True)
            source, target = stage / name, folder / name
            source.write_text("next")
            if name != "new":
                target.write_text("previous")
            self.outputs.append((source, target))

    def test_replace_all(self):
        update_files.install(self.outputs)
        for _, target in self.outputs:
            self.assertEqual(target.read_text(), "next")
        self.assertFalse(list(self.root.rglob(".*")))

    def test_two_preparations_cannot_interleave_replacements(self):
        import fcntl
        import os
        for directory in ("packages", "web"):
            handle = os.open(self.root / directory, os.O_RDONLY)
            try:
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                with self.assertRaises(BlockingIOError):
                    update_files.install(self.outputs)
                for source, target in self.outputs:
                    self.assertTrue(source.exists())
                    self.assertEqual(target.exists(), target.name != "new")
            finally:
                os.close(handle)
        update_files.install(self.outputs)

    def test_termination_between_renames_does_not_split_the_set(self):
        import signal
        import subprocess
        import sys
        script = """
import os, signal, sys
from pathlib import Path
import update_files
replace = Path.replace
def cancel(source, target):
    replace(source, target)
    if source.name == 'proof':
        os.kill(os.getpid(), signal.SIGTERM)
Path.replace = cancel
update_files.install([(Path(name), Path(name).parent.parent / Path(name).name) for name in sys.argv[1:]])
"""
        result = subprocess.run([sys.executable, "-c", script, *(s for s, _ in self.outputs)],
                                cwd=ROOT / "deploy/web", capture_output=True, timeout=10)
        self.assertEqual(result.returncode, -signal.SIGTERM, result.stderr)
        self.assertEqual([target.read_text() if target.exists() else None for _, target in self.outputs],
                         ["next"] * len(self.outputs))
        self.assertFalse(list(self.root.rglob(".*")))

    def test_failed_feed_restores_existing_checksums_and_removes_new_ones(self):
        replace = Path.replace

        def fail_feed(source, target):
            if source == self.outputs[-1][0]:
                raise OSError("feed blocked")
            return replace(source, target)

        with patch.object(Path, "replace", fail_feed), self.assertRaisesRegex(OSError, "feed blocked"):
            update_files.install(self.outputs)
        for _, target in self.outputs:
            if target.name == "new":
                self.assertFalse(target.exists())
            else:
                self.assertEqual(target.read_text(), "previous")
        self.assertFalse(list(self.root.rglob(".*")))

    def test_failed_restore_preserves_backup_and_continues_rollback(self):
        replace = Path.replace

        def fail_twice(source, target):
            if source.name == "feed" or source.name.startswith(".summary."):
                raise OSError("blocked")
            return replace(source, target)

        with patch.object(Path, "replace", fail_twice), self.assertRaises(OSError):
            update_files.install(self.outputs)
        self.assertEqual((self.root / "packages/proof").read_text(), "previous")
        self.assertFalse((self.root / "packages/new").exists())
        self.assertEqual(next((self.root / "packages").glob(".summary.*")).read_text(), "previous")


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.archive = Path(work.name) / "fixture.zip"

    def write(self, executable=b"example executable", decoder=b"example decoder",
              executable_mode=0o100755, decoder_mode=0o100755):
        import plistlib
        import zipfile
        with zipfile.ZipFile(self.archive, "w") as archive:
            root = "FluxIPTV.app/Contents/"
            archive.writestr(root + "Info.plist", plistlib.dumps({"CFBundleExecutable": "FluxIPTV"}))
            for name, content, mode in (("MacOS/FluxIPTV", executable, executable_mode),
                                        ("Frameworks/VLCKit.framework/Versions/A/VLCKit", decoder, decoder_mode)):
                if content is not None:
                    item = zipfile.ZipInfo(root + name)
                    item.create_system = 3
                    item.external_attr = mode << 16
                    archive.writestr(item, content)

    def test_binary_links_and_a_non_executable_application_are_not_installable(self):
        for inputs in (dict(executable_mode=0o100644), dict(executable_mode=0o120777),
                       dict(decoder_mode=0o120777), dict(decoder_mode=0o40755)):
            with self.subTest(**inputs):
                self.write(**inputs)
                with self.assertRaises(ValueError):
                    update_files.mac_metadata(self.archive)

    def test_incomplete_or_corrupt_archive_never_reaches_signing(self):
        for inputs in (dict(executable=None), dict(decoder=b""), dict(decoder=None)):
            self.write(**inputs)
            with self.assertRaises(ValueError):
                update_files.mac_metadata(self.archive)
        self.write()
        self.assertEqual(update_files.mac_metadata(self.archive)["CFBundleExecutable"], "FluxIPTV")
        original = self.archive.read_bytes()
        self.archive.write_bytes(original.replace(b"example executable", b"damaged executable"))
        with self.assertRaises(ValueError):
            update_files.mac_metadata(self.archive)
