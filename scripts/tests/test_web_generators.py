import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


class LanguageTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(prefix="dock été ")
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.scripts = self.root / "scripts"
        self.scripts.mkdir()
        self.bundle = self.root / "web/langues/en.json"
        self.bundle.parent.mkdir(parents=True)
        self.bundle.write_text("previous")
        self.catalog = self.root / "web/Localizable.xcstrings"
        self.generator = self.scripts / "web-langues.py"
        shutil.copyfile(ROOT / "scripts/web-langues.py", self.generator)

    def test_bad_catalog_keeps_the_last_translations(self):
        for strings in ({}, {"x": {}}, {"x": {"localizations": {"../outside": {"stringUnit": {"value": "a"}}}}}):
            self.catalog.write_text(json.dumps({"strings": strings}))
            result = subprocess.run([sys.executable, self.generator], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(self.bundle.read_text(), "previous")
            self.assertFalse((self.root / "web/outside.json").exists())

    def test_current_catalog_regenerates_identically(self):
        shutil.copyfile(ROOT / "web/Localizable.xcstrings", self.catalog)
        result = subprocess.run([sys.executable, self.generator], capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.bundle.read_bytes(), (ROOT / "web/langues/en.json").read_bytes())

    def test_lost_or_mistyped_substitutions_keep_previous_translations(self):
        key = "%@ contient %lld films"
        for text, valid in (("No arguments", False), ("%@ has %@ films", False),
                            ("%1$@ %1$lld", False), ("%2$lld films in %1$@", True)):
            units = {lang: {"stringUnit": {"value": value}} for lang, value in (("fr", key), ("en", text))}
            self.catalog.write_text(json.dumps({"strings": {key: {"localizations": units}}}))
            result = subprocess.run([sys.executable, self.generator], capture_output=True)
            self.assertEqual(result.returncode == 0, valid, text)
            if valid:
                self.assertEqual(json.loads(self.bundle.read_text()), {key: text})
            else:
                self.assertEqual(self.bundle.read_text(), "previous")

    def test_duplicate_keys_cannot_silently_replace_a_translation(self):
        entry = json.dumps({"localizations": {code: {"stringUnit": {"value": code}} for code in ("fr", "en")}})
        self.catalog.write_text('{"strings":{"key": {}, "key":' + entry + '}}')
        result = subprocess.run([sys.executable, self.generator], capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.bundle.read_text(), "previous")

    def test_locale_helper_gets_a_filesystem_path(self):
        helper = self.scripts / "swift"
        helper.write_text('#!/bin/sh\ntest -f "$1" || exit 42\nwhile read -r code; do printf "%s\\t%s\\n" "$code" "$code"; done\n')
        helper.chmod(0o755)
        for name in ("web-locaux.mjs", "web-locaux-noms.swift"):
            shutil.copyfile(ROOT / "scripts" / name, self.scripts / name)
        result = subprocess.run(["node", self.scripts / "web-locaux.mjs"], capture_output=True,
                                env=dict(PATH=str(self.scripts) + os.pathsep + os.environ["PATH"]))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(b"export const countryDisplay", result.stdout)
