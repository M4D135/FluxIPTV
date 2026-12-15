import hashlib
import io
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch


LICENCES = runpy.run_path(str(Path(__file__).resolve().parents[1] / "android-decoder-licences.py"))


class ArchiveTests(unittest.TestCase):
    def test_shared_header_is_read_once_and_reported_for_each_object(self):
        verify = LICENCES["verify"]
        with tempfile.TemporaryDirectory() as temp:
            vlc = Path(temp)
            build = vlc / "build"
            # Match the absolute paths emitted by compiled_files, including
            # on macOS where /var is a link to /private/var.
            header = (vlc / "common.h").resolve()
            header.write_text("GNU General Public License")
            (build / "ndk").mkdir(parents=True)
            (build / "ndk/libvlcjni-modules.c").write_text("vlc_entry__test")
            archive = build / "modules/.libs/libtest_plugin.a"
            archive.parent.mkdir(parents=True)
            archive.write_bytes(b"!<arch>\n" + self.member("object.o/", b"bytes"))
            opened = []
            original = Path.open
            def counted(path, *args, **kwargs):
                if path == header:
                    opened.append(path)
                return original(path, *args, **kwargs)
            with patch.object(Path, "open", counted), patch.dict(
                    verify.__globals__, compiled_files=lambda _: {"object": [[header]]}):
                _, _, problems = verify(vlc, build)
            self.assertEqual(len(problems), 4)
            self.assertEqual(opened, [header])

    @staticmethod
    def member(name, data):
        return (f"{name:<16}{0:<12}{0:<6}{0:<6}{644:<8}{len(data):<10}`\n".encode()
                + data + (b"\n" if len(data) % 2 else b""))

    def test_truncated_archive_never_passes_the_audit(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "module.a"
            complete = b"!<arch>\n" + self.member("valid.o/", b"data")
            for data in (complete[:-1], complete + b"bad", complete + self.member("#1/20", b"x")):
                path.write_bytes(data)
                with self.assertRaises(ValueError):
                    LICENCES["archive_members"](path)

    def test_gnu_and_bsd_names_without_loading_object_bodies(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "module.a"
            path.write_bytes(b"!<arch>\n" + self.member("/", b"index") + self.member("//", b"gnu-long-name.o/\n")
                             + self.member("/0", b"abc") + self.member("#1/8", b"bsd.o\0\0\0data")
                             + self.member("short.o/", b"abc"))
            with patch.object(Path, "read_bytes", side_effect=AssertionError("whole archive read")):
                self.assertEqual(LICENCES["archive_members"](path), ["gnu-long-name.o", "bsd.o", "short.o"])


class DecoderTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.store = self.root / "archives locales"
        self.store.mkdir()
        self.dest = self.root / "sortie locale"
        self.lock = self.root / "ports/android/decoder.lock"
        self.lock.parent.mkdir(parents=True)
        self.script = self.root / "scripts/prepare-android-decoder.sh"
        self.script.parent.mkdir()
        shutil.copyfile(Path(__file__).resolve().parents[1] / self.script.name, self.script)
        (self.store / "libvlc-classes.jar").write_bytes(b"fixture")

    def archive(self, abi, missing=None, empty=None, symlink=None):
        files = {"ThirdPartyNotices.txt": b"fixture", "gpl-audit.txt": b"fixture"}
        receipt = [f"abi={abi}", "audit=passed"]
        receipt.extend(f"{name}=" + "a" * 40 for name in ("libvlcjni", "vlc", "patched_vlc"))
        for library in ("libvlc.so", "libvlcjni.so", "libc++_shared.so"):
            if library != missing:
                data = library.encode()
                files[f"jni/{abi}/{library}"] = data
                receipt.append(f"{library}_sha256={hashlib.sha256(data).hexdigest()}")
        files["source-receipt.txt"] = ("\n".join(receipt) + "\n").encode()
        with tarfile.open(self.store / f"android-decoder-{abi}.tar.gz", "w:gz") as archive:
            for name, data in files.items():
                member = tarfile.TarInfo(name)
                if name == empty:
                    data = b""
                if name == symlink:
                    member.type = tarfile.SYMTYPE
                    member.linkname = "source-receipt.txt"
                    data = b""
                member.size = len(data)
                archive.addfile(member, io.BytesIO(data))

    def prepare(self):
        # No source address: only the local, synthetic archives can be used.
        self.lock.write_text("".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                                     for p in sorted(self.store.iterdir())))
        return subprocess.run(["bash", self.script, self.store], capture_output=True, text=True,
                              env=dict(PATH=str(self.script.parent) + os.pathsep + os.environ["PATH"],
                                       HOME=str(self.root), TMPDIR=str(self.root),
                                       FLUX_ANDROID_DECODER=str(self.dest)))

    def test_missing_library_and_missing_digest_cannot_match(self):
        self.archive("arm64-v8a", missing="libvlcjni.so")
        self.archive("armeabi-v7a")
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertFalse(self.dest.exists())

    def test_incomplete_lock_cannot_remove_an_architecture(self):
        self.archive("arm64-v8a")
        self.assertNotEqual(self.prepare().returncode, 0)
        self.archive("armeabi-v7a")
        result = self.prepare()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(sorted(p.name for p in (self.dest / "jni").iterdir()), ["arm64-v8a", "armeabi-v7a"])

    def test_existing_unrelated_directory_is_untouched(self):
        self.archive("arm64-v8a")
        self.archive("armeabi-v7a")
        self.dest.mkdir()
        marker = self.dest / "other"
        marker.write_text("keep")
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(marker.read_text(), "keep")

    def test_previous_decoder_survives_failed_replacement(self):
        self.archive("arm64-v8a")
        self.archive("armeabi-v7a")
        self.assertEqual(self.prepare().returncode, 0)
        original = self.dest / "libvlc-classes.jar"
        original.write_bytes(b"old")
        self.archive("armeabi-v7a", missing="libvlc.so")
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(original.read_bytes(), b"old")
        self.archive("armeabi-v7a")
        move = self.script.parent / "mv"
        move.write_text('#!/bin/bash\ncase $1 in */out) exit 42 ;; esac\nexec /bin/mv "$@"\n')
        move.chmod(0o755)
        self.assertEqual(self.prepare().returncode, 42)
        self.assertEqual(original.read_bytes(), b"old")
        move.unlink()
        self.assertEqual(self.prepare().returncode, 0)
        self.assertEqual(original.read_bytes(), b"fixture")

    def test_notice_and_audit_must_survive_extraction(self):
        self.archive("arm64-v8a")
        for defect in (dict(empty="ThirdPartyNotices.txt"), dict(empty="gpl-audit.txt"),
                       dict(symlink="ThirdPartyNotices.txt")):
            with self.subTest(defect=defect):
                self.archive("armeabi-v7a", **defect)
                self.assertNotEqual(self.prepare().returncode, 0)
                self.assertFalse(self.dest.exists())


class AuditTests(unittest.TestCase):
    def test_native_audit_needs_the_contrib_configuration_and_explicit_ffmpeg_license(self):
        source = (Path(__file__).resolve().parents[1] / "build-android-decoder.sh").read_text()
        checks = source.split("# The contribs were configured", 1)[1].split("\n", 1)[1].split('    python3 "$licences"', 1)[0]
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            settings = root / "config.mak"
            for config, license_name, valid in (
                    (None, "LGPL version 2.1 or later", False), ("", "LGPL", False),
                    ("GPL := 1", "LGPL", False), ("  GPL := 1", "LGPL", False),
                    ("ARCH := arm", "unknown", False), ("ARCH := arm", "GPL version 3", False),
                    ("ARCH := arm", "LGPL version 2.1 or later", True)):
                with self.subTest(config=config, license=license_name):
                    if config is not None:
                        settings.write_text(config)
                    (root / "config.h").write_text(f'#define FFMPEG_LICENSE "{license_name}"\n')
                    result = subprocess.run(["bash", "-euc", checks + '[[ $audit == passed ]]'], capture_output=True,
                                            env=dict(PATH=os.environ["PATH"], contrib=work, gpl_contribs="test",
                                                     receipt=str(root / "receipt"), audit="passed"))
                    self.assertEqual(result.returncode == 0, valid, result.stderr)

    def test_dependency_lists_must_lead_to_actual_sources(self):
        with tempfile.TemporaryDirectory() as temp:
            vlc = Path(temp).resolve()
            build = vlc / "build"
            (build / "ndk").mkdir(parents=True)
            (build / "ndk/libvlcjni-modules.c").write_text("vlc_entry__test")
            archive = build / "modules/.libs/libtest_plugin.a"
            archive.parent.mkdir(parents=True)
            archive.write_bytes(b"!<arch>\n" + ArchiveTests.member("object.o/", b"bytes"))
            for part in ("modules", "src", "lib", "compat"):
                base = build / part
                (base / ".deps").mkdir(parents=True)
                (base / "Makefile").touch()
                (base / ".deps/object.Plo").write_text(f"object.lo: ../../{part}.c\n")
            _, _, problems = LICENCES["verify"](vlc, build)
            self.assertEqual(len(problems), 4, problems)
            for part in ("modules", "src", "lib", "compat"):
                (vlc / f"{part}.c").write_text("/* fixture */")
            self.assertEqual(LICENCES["verify"](vlc, build)[2], [])
            (vlc / "compat.c").unlink()
            self.assertIn("compat", LICENCES["verify"](vlc, build)[2][0])

    def test_empty_makefile_variable_does_not_consume_the_next_module(self):
        with tempfile.TemporaryDirectory() as temp:
            vlc = Path(temp)
            modules = vlc / "modules"
            modules.mkdir()
            (modules / "Makefile.am").write_text(
                "libfirst_plugin_la_SOURCES =\n"
                "libsecond_plugin_la_SOURCES = source.c\n"
                "libfirst_plugin_la_SOURCES += helper.c\n")
            (modules / "source.c").write_text("GNU General Public License")
            self.assertEqual(LICENCES["module_sources"](modules),
                             {"first": {"helper.c"}, "second": {"source.c"}})
            self.assertEqual(set(LICENCES["flagged_modules"](vlc)), {"second"})

    def test_java_filter_uses_class_paths_and_keeps_unrelated_classes(self):
        import sys
        import zipfile
        script = Path(__file__).resolve().parents[1] / "build-android-decoder.sh"
        filter_jar = script.read_text().split('libvlc-classes.jar" <<\'PY\'\n')[1].split("\nPY\n")[0]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            aar = root / "library.aar"
            listing = root / "sources"
            jar = root / "classes.jar"
            classes = io.BytesIO()
            excluded = "org/videolan/libvlc/RendererDiscoverer"
            with zipfile.ZipFile(classes, "w") as archive:
                for index in range(50):
                    archive.writestr(f"Other{index}.class", b"class")
                archive.writestr(excluded + ".class", b"class")
                archive.writestr(excluded + "$Listener.class", b"class")
                archive.writestr(excluded + "Other.class", b"class")
                archive.writestr("org/example/Filtered.class", b"class")
            with zipfile.ZipFile(aar, "w") as archive:
                archive.writestr("classes.jar", classes.getvalue())
            for listing_text in (excluded + ".java", "main/java/" + excluded + ".java", ""):
                listing.write_text(listing_text + "\nmain/java/org/example/Filtered.java\n")
                result = subprocess.run([sys.executable, "-c", filter_jar, aar, listing, jar], capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                with zipfile.ZipFile(jar) as archive:
                    self.assertNotIn("org/example/Filtered.class", archive.namelist())
                    self.assertNotIn(excluded + ".class", archive.namelist())
                    self.assertNotIn(excluded + "$Listener.class", archive.namelist())
                    self.assertIn(excluded + "Other.class", archive.namelist())
