#!/usr/bin/env python3
"""Exercise the production tvOS app with a saved M3U in an isolated simulator bundle."""
import argparse
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = "com.m4d135.FluxIPTV.TVHomeStartup"
SOURCE = "194F06D4-C0DE-4444-BFFF-FC05BB7BC771"


def seed(data):
    playlist = data / "Library/Application Support/FluxIPTV/playlists" / f"{SOURCE}.m3u"
    playlist.parent.mkdir(parents=True, exist_ok=True)
    playlist.write_text(
        '#EXTM3U\n#EXTINF:-1 group-title="TV",Chaîne locale QA\nhttp://127.0.0.1:9/live/qa/1.ts\n'
        '#EXTINF:-1 group-title="Films",Film local QA\nhttp://127.0.0.1:9/movie/qa/1.mp4\n',
        encoding="utf-8",
    )
    # Repeat an existing URL so the production parser has real local work
    # without creating a million catalogue cards. Its own deduplication
    # leaves precisely one channel and one film. No provider is contacted.
    duplicate = (b'#EXTINF:-1 tvg-name="QA" group-title="Films" tvg-logo="http://127.0.0.1:9/logo.png",QA\n'
                 b'http://127.0.0.1:9/movie/qa/1.mp4\n')
    with playlist.open("ab") as output:
        block = duplicate * 10_000
        for _ in range(150):
            output.write(block)
    prefs = data / "Library/Preferences" / f"{BUNDLE}.plist"
    prefs.parent.mkdir(parents=True, exist_ok=True)
    prefs.write_bytes(plistlib.dumps({
        "fluxiptv.dock.theme.spaces.v1": "home=artDeco",
        "fluxiptv.appearance.cinemaTheme": "artDeco",
        "fluxiptv.appearance.tvTheme": "artDeco",
        "fluxiptv.savedSources.v1": json.dumps([{"id": SOURCE, "name": "Source locale QA", "kind": "m3uFile"}]).encode(),
        "fluxiptv.catalogBrowsing.v1": json.dumps({
            "version": 1, "lastSourceID": SOURCE, "contexts": {}, "preferredKinds": {SOURCE: "movie"},
        }).encode(),
    }))


def test(simulator, result, scratch):
    # Only the disposable project gets a UI-test target and dedicated bundle ID.
    repo = scratch / "repo"
    for folder in ("FluxIPTVMac", "Sources", "FluxIPTV-AppleTV.xcodeproj"):
        shutil.copytree(ROOT / folder, repo / folder)
    for relative in (Path("Tests/Native/TVHomeStartupTests.swift"), Path("web/Localizable.xcstrings")):
        (repo / relative.parent).mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / relative, repo / relative)
    subprocess.run([sys.executable, ROOT / "scripts/add-tvos-remote-test-target.py",
                    "--smoke-repository", repo, "--app-bundle-id", BUNDLE, "--production-startup"], check=True)

    simctl = ["xcrun", "simctl"]
    subprocess.run([*simctl, "bootstatus", simulator, "-b"], check=True)
    derived = scratch / "DerivedData"
    build = ["xcodebuild", "-project", repo / "FluxIPTV-AppleTV.xcodeproj", "-scheme", "FluxIPTVTVRemoteNavigation",
             "-destination", f"platform=tvOS Simulator,id={simulator}", "-derivedDataPath", derived,
             "-parallel-testing-enabled", "NO", "CODE_SIGNING_ALLOWED=NO", "ONLY_ACTIVE_ARCH=YES"]
    packages = ROOT / "build/tvOS/SourcePackages"
    if (packages / "workspace-state.json").is_file():
        build.extend(["-clonedSourcePackagesDirPath", packages, "-disableAutomaticPackageResolution"])
    subprocess.run([*build, "build-for-testing"], check=True)
    installed = subprocess.run([*simctl, "get_app_container", simulator, BUNDLE, "app"], capture_output=True)
    if installed.returncode == 0:
        subprocess.run([*simctl, "uninstall", simulator, BUNDLE], check=True)
    app = derived / "Build/Products/Debug-appletvsimulator/FluxIPTVTV.app"
    subprocess.run([*simctl, "install", simulator, app], check=True)
    try:
        path = subprocess.check_output([*simctl, "get_app_container", simulator, BUNDLE, "data"], text=True).strip()
        seed(Path(path))
        subprocess.run([*build, "-resultBundlePath", result, "test-without-building"], check=True)
    finally:
        subprocess.run([*simctl, "uninstall", simulator, BUNDLE], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("simulator", help="UUID of a tvOS simulator from xcrun simctl list devices")
    parser.add_argument("result", type=Path, help="new .xcresult path for the report and screenshots")
    args = parser.parse_args()
    result = args.result.resolve()
    if result.exists():
        parser.error(f"Result bundle already exists: {result}")
    result.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="flux-tv-home-") as directory:
        test(args.simulator, result, Path(directory))
