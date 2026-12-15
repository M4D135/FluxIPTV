import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


TOOLS = Path(__file__).resolve().parents[1] / "web-tv"
OUTPUTS = ("tv-compat.js", "tv-compat.css")


class BundleTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(prefix="dock été ")
        self.addCleanup(work.cleanup)
        root = Path(work.name)
        self.web = root / "web"
        self.web.mkdir()
        self.tools = root / "scripts/web-tv"
        self.tools.mkdir(parents=True)
        for path in TOOLS.iterdir():
            if path.is_file():
                shutil.copyfile(path, self.tools / path.name)
        (self.tools / "node_modules").mkdir()
        for name in ("style.css", "start.mjs", *OUTPUTS):
            (self.web / name).write_text("previous")

    def build(self, failure=""):
        # Stand in for the two native compilers. Only the disposable tree has this file.
        (self.tools / "build.mjs").write_text("""
import { writeFileSync } from 'node:fs';
import { sourceStamp } from './sources.mjs';
const stamp = await sourceStamp();
writeFileSync(new URL('../../web/tv-compat.js', import.meta.url), stamp + ' js');
if (process.argv[2] === 'css') throw new Error('CSS failed');
writeFileSync(new URL('../../web/tv-compat.css', import.meta.url), stamp + ' css');
""")
        command = json.loads((self.tools / "package.json").read_text())["scripts"]["build"].split()
        return subprocess.run([*command, failure], cwd=self.tools, capture_output=True, text=True)

    def test_css_failure_cannot_publish_new_javascript(self):
        result = self.build("css")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("CSS failed", result.stderr)
        for name in OUTPUTS:
            self.assertEqual((self.web / name).read_text(), "previous")

    def test_blocked_css_destination_restores_previous_javascript(self):
        css = self.web / OUTPUTS[1]
        css.unlink()
        css.mkdir()
        for previous in (True, False):
            js = self.web / OUTPUTS[0]
            if not previous:
                js.unlink()
            result = self.build()
            self.assertNotEqual(result.returncode, 0)
            self.assertTrue(css.is_dir())
            self.assertEqual(js.exists(), previous)
            if previous:
                self.assertEqual(js.read_text(), "previous")
            self.assertFalse(list(self.tools.glob(".web-tv-*")))

    def test_both_resources_are_replaced_on_success(self):
        result = self.build()
        self.assertEqual(result.returncode, 0, result.stderr)
        js, css = [(self.web / name).read_text() for name in OUTPUTS]
        self.assertTrue(js.endswith(" js"))
        self.assertEqual(css, js[:-3] + " css")
