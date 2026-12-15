from contextlib import ExitStack, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import plistlib
import runpy
import sys
import unittest
from unittest.mock import patch
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[2]
GENERATOR = ROOT / "scripts/generate-xcodeproj.py"


def generate(*args, store=False):
    # Capture outputs in memory, including the ignored Store variant.
    outputs = {}
    def capture(path, value):
        outputs[str(path.relative_to(ROOT))] = value

    def fixture(path):
        if path.name == "Info.plist":
            return plistlib.dumps({"CFBundleName": "Fixture", "SUFeedURL": "fixture"})
        if path.name == "FluxIPTV.entitlements":
            return plistlib.dumps({"com.apple.security.app-sandbox": True,
                                   "com.apple.security.temporary-exception.mach-lookup.global-name": ["fixture"]})
        raise AssertionError(path)

    with ExitStack() as stack:
        stack.enter_context(patch.dict(os.environ, FLUX_APP_STORE="1" if store else "0"))
        stack.enter_context(patch.object(sys, "argv", [str(GENERATOR), *args]))
        stack.enter_context(patch.object(Path, "mkdir"))
        stack.enter_context(patch.object(Path, "unlink"))
        stack.enter_context(patch.object(Path, "write_text", capture))
        stack.enter_context(patch.object(Path, "write_bytes", capture))
        stack.enter_context(patch.object(Path, "read_bytes", fixture))
        stack.enter_context(redirect_stdout(StringIO()))
        runpy.run_path(str(GENERATOR))
    return outputs


class ProjectTests(unittest.TestCase):
    def test_a_stray_file_cannot_stand_in_for_the_required_bridging_header(self):
        original = Path.glob
        def listing(path, pattern):
            if path.name == "Compatibility":
                return [path / "LegacyKeychainInteraction.c", path / "Other.h"]
            return original(path, pattern)
        with patch.object(Path, "glob", listing), self.assertRaises(SystemExit):
            generate(store=True)

    def test_both_committed_projects_include_all_generated_files(self):
        outputs = generate()
        self.assertEqual({name.split("/")[0] for name in outputs},
                         {"FluxIPTV.xcodeproj", "FluxIPTV-AppleTV.xcodeproj"})
        for name, value in outputs.items():
            with self.subTest(path=name):
                self.assertEqual((ROOT / name).read_text(), value)

    def test_store_targets_and_resources(self):
        output = generate(store=True)
        self.assertEqual(generate("--mac-tv-only", store=True), output)
        project = "FluxIPTV-AppStore.xcodeproj"
        pbx = output[f"{project}/project.pbxproj"]
        release = json.loads((ROOT / "web/version.json").read_text())
        self.assertEqual(pbx.count("isa = PBXNativeTarget;"), 2)
        for setting in (f'MARKETING_VERSION = {release["version"]};',
                        f'CURRENT_PROJECT_VERSION = {release["build"]};', 'FLUX_APP_STORE";'):
            self.assertEqual(pbx.count(setting), 4, setting)
        for excluded in ("iphone", "Sparkle", "YouTubeKit", "SwiftPackageReference"):
            self.assertNotIn(excluded, pbx)
        self.assertIn("build/AppStoreDecoder/VLCKit.xcframework", pbx)
        self.assertIn("Embed tvOS decoder", pbx)
        self.assertIn(f"INFOPLIST_FILE = {project}/Info-Mac.plist;", pbx)
        self.assertIn(f"CODE_SIGN_ENTITLEMENTS = {project}/Mac.entitlements;", pbx)
        self.assertEqual(plistlib.loads(output[f"{project}/Info-Mac.plist"]), {"CFBundleName": "Fixture"})
        self.assertEqual(plistlib.loads(output[f"{project}/Mac.entitlements"]),
                         {"com.apple.security.app-sandbox": True})
        for name in ("FluxIPTV", "FluxIPTVTV"):
            scheme = ElementTree.fromstring(output[f"{project}/xcshareddata/xcschemes/{name}.xcscheme"])
            for ref in scheme.findall(".//BuildableReference"):
                self.assertEqual(ref.get("ReferencedContainer"), f"container:{project}")
                self.assertEqual(ref.get("BlueprintName"), name)
                self.assertIn(ref.get("BlueprintIdentifier") + " /* target", pbx)
