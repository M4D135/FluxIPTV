#!/usr/bin/env python3
"""Exercise the production smart-folder panel with XCUIRemote in a disposable copy."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import uuid

from tvos_fixture import check_private_outputs

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("copy", type=Path, help="disposable copy of the complete checkout without .git")
parser.add_argument("simulator", type=uuid.UUID)
parser.add_argument("output", type=Path)
parser.add_argument("package_cache", type=Path)
args = parser.parse_args()
copy = args.copy.resolve()
out = args.output.resolve()
if (copy / ".git").exists() or copy == Path(__file__).resolve().parents[1]:
    parser.error("Provide a disposable checkout copy.")
tests = copy / "Tests/Native"
app = copy / "FluxIPTVMac/FluxIPTVApp.swift"
remote = tests / "TVRemoteNavigationTests.swift"
check_private_outputs(copy, [app, remote])
out.mkdir(parents=True, exist_ok=True)
# The standard fixture supplies native frame probes also referenced by production views
# under FLUX_CATALOG_UI_TESTING. Only the focused test application gets an entry point.
standard = (tests / "TVCatalogUISmoke.swift").read_text()
standard = standard.replace("@main @MainActor private struct TVCatalogUISmoke:", "@MainActor private struct CatalogueFixtureApp:")
parts = [standard, (tests / "TVDisplayPerformance.swift").read_text(), (tests / "SmartFolderRemoteSmokeApp.swift").read_text()]
app.write_text("\n".join(parts))
shutil.copyfile(tests / "SmartFolderRemoteNavigationTests.swift", remote)
subprocess.run([sys.executable, str(Path(__file__).with_name("add-tvos-remote-test-target.py")),
                "--smoke-repository", str(copy), "--app-bundle-id", "com.m4d135.FluxIPTV.TVCatalogUISmoke"], check=True)
command = ["xcodebuild", "-project", str(copy / "FluxIPTV-AppleTV.xcodeproj"),
           "-scheme", "FluxIPTVTVRemoteNavigation", "-configuration", "Debug", "-destination",
           f"platform=tvOS Simulator,id={args.simulator}", "-derivedDataPath", str(out / "derived"),
           "-clonedSourcePackagesDirPath", str(args.package_cache.resolve()), "-disableAutomaticPackageResolution",
           "-parallel-testing-enabled", "NO", "-resultBundlePath", str(out / "smart.xcresult"),
           "SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING", "CODE_SIGNING_ALLOWED=NO",
           "ONLY_ACTIVE_ARCH=YES", "-only-testing:FluxIPTVTVRemoteNavigationTests/TVRemoteNavigationTests/testCreateReopenAndUpdateSmartFolder", "test"]
os.execvp(command[0], command)
