import runpy
import unittest
from pathlib import Path


class PlaybackProjectTests(unittest.TestCase):
    def test_isolated_bench_only_links_the_decoder(self):
        helper = runpy.run_path(str(Path(__file__).resolve().parents[1] / "prepare-tvos-playback-smoke.py"))
        root = {"packageReferences": ["vlc", "yt"]}
        target = {"packageProductDependencies": ["vlc-product", "yt-product"], "buildPhases": ["frameworks"]}
        objects = {
            "vlc": {"isa": "XCRemoteSwiftPackageReference"},
            "yt": {"isa": "XCLocalSwiftPackageReference", "relativePath": "vendor/YouTubeKit"},
            "vlc-product": {"package": "vlc", "productName": "VLCKit"},
            "yt-product": {"package": "yt", "productName": "YouTubeKit"},
            "vlc-link": {"productRef": "vlc-product"},
            "yt-link": {"productRef": "yt-product"},
            "frameworks": {"isa": "PBXFrameworksBuildPhase", "files": ["vlc-link", "yt-link"]},
        }
        helper["omit_trailer_package"](objects, root, target)
        self.assertEqual(root["packageReferences"], ["vlc"])
        self.assertEqual(target["packageProductDependencies"], ["vlc-product"])
        self.assertEqual(objects["frameworks"]["files"], ["vlc-link"])
        self.assertEqual(set(objects), {"vlc", "vlc-product", "vlc-link", "frameworks"})
