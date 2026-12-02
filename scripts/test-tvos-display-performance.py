#!/usr/bin/env python3
"""Measure a Release build in full graphic quality on an explicitly selected, paired Apple TV."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
APP = "com.m4d135.FluxIPTV.PacingQualification"
TESTS = "com.m4d135.FluxIPTV.PacingRemoteTests"
PHASES = ("rest", "grid", "detail", "video", "return", "settled")
INPUTS = ("FluxIPTVMac", "Sources", "FluxIPTV-AppleTV.xcodeproj", "web")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def apple_device(device, *args):
    return ["xcrun", "devicectl", "device", *args, "--device", device, "--quiet", "--timeout", "60"]


def installed(device, bundle):
    report = subprocess.check_output(apple_device(device, "info", "apps", "--include-default-apps",
                                                  "--bundle-id", bundle, "--json-output", "-"))
    result = json.loads(report)["result"]
    if result["matchingBundleIdentifier"] != bundle:
        raise ValueError(f"Unexpected bundle inventory for {bundle}")
    return bool(result["apps"])


def prepare(args, tree):
    for name in (*INPUTS, "docs"):
        shutil.copytree(args.sources / name, tree / name, ignore=shutil.ignore_patterns("xcuserdata", ".DS_Store"))
    native = ROOT / "Tests/Native"
    tests = tree / "Tests/Native/TVRemoteNavigationTests.swift"
    tests.parent.mkdir(parents=True)
    tests.write_text((native / tests.name).read_text().replace("com.m4d135.FluxIPTV.TVCatalogUISmoke", APP))
    fixture = (native / "TVCatalogUISmoke.swift").read_text().replace("com.m4d135.FluxIPTV.TVCatalogUISmoke", APP)
    (tree / "FluxIPTVMac/FluxIPTVApp.swift").write_text(fixture + "\n" + (native / "TVDisplayPerformance.swift").read_text())
    shutil.copyfile(native / "Fixtures/trailer.mp4", tree / "FluxIPTVMac/BackdropsTV/Backdrops/fixture-trailer.mp4")
    project_helper = importlib.util.spec_from_file_location("remote_target", ROOT / "scripts/add-tvos-remote-test-target.py")
    remote_target = importlib.util.module_from_spec(project_helper)
    project_helper.loader.exec_module(remote_target)
    remote_target.configure(tree, APP, TESTS)
    plist = tree / "FluxIPTVMac/Info-tvOS.plist"
    info = plistlib.loads(plist.read_bytes())
    info["CFBundleDisplayName"] = "FLUX QA Fluidité"
    plist.write_bytes(plistlib.dumps(info))
    inputs = [p for name in INPUTS for p in (tree / name).rglob("*") if p.is_file()]
    inputs += [tests]
    manifest = "".join(f"{digest(p)}  {p.relative_to(tree)}\n" for p in sorted(inputs))
    (args.output / "inputs.sha256").write_text(manifest)


def run(args, temp):
    tree = temp / "fixture"
    prepare(args, tree)
    derived = temp / "derived"
    command = ["xcodebuild", "-project", str(tree / "FluxIPTV-AppleTV.xcodeproj"), "-scheme", "FluxIPTVTVRemoteNavigation",
               "-configuration", "Release", "-destination", f"platform=tvOS,id={args.device}", "-derivedDataPath", str(derived),
               "-parallel-testing-enabled", "NO", "-allowProvisioningUpdates", f"DEVELOPMENT_TEAM={args.team}",
               "SWIFT_OPTIMIZATION_LEVEL=-O", "SWIFT_ACTIVE_COMPILATION_CONDITIONS=FLUX_CATALOG_UI_TESTING FLUX_DISPLAY_PERFORMANCE",
               "COMPILER_INDEX_STORE_ENABLE=NO", "-onlyUsePackageVersionsFromResolvedFile"]
    if args.packages:
        command += ["-clonedSourcePackagesDirPath", str(args.packages)]
    with (args.output / "build.log").open("w") as log:
        subprocess.run(command + ["build-for-testing"], stdout=log, stderr=subprocess.STDOUT, check=True)
    binary = derived / "Build/Products/Release-appletvos/FluxIPTVTV.app/FluxIPTVTV"
    if args.stacks:
        # The symbols of this exact build, kept beside the samples that need them.
        shutil.copytree(derived / "Build/Products/Release-appletvos/FluxIPTVTV.app.dSYM", args.output / "FluxIPTVTV.app.dSYM")
    details = json.loads(subprocess.check_output(apple_device(args.device, "info", "details", "--json-output", "-")))["result"]
    report = {"configuration": "Release -O arm64", "inputsSHA256": digest(args.output / "inputs.sha256"),
              "binarySHA256": digest(binary), "binaryUUID": subprocess.check_output(["dwarfdump", "--uuid", str(binary)], text=True).split()[1],
              "productType": details["hardwareProperties"]["productType"], "systemVersion": details["deviceProperties"]["osVersionNumber"],
              "xcode": subprocess.check_output(["xcodebuild", "-version"], text=True).splitlines(), "samples": []}
    bundles = (APP, TESTS + ".xctrunner")
    for bundle in bundles:
        if installed(args.device, bundle):
            raise SystemExit(f"The qualification bundle already exists on the device: {bundle}")
    try:
        # With --stacks, the app samples the stack of its main thread while its display
        # callbacks are overdue: a diagnostic pass, named afterwards by
        # scripts/name-tvos-display-stacks.py. Its figures are not those of a plain pass.
        environment = dict(os.environ, TEST_RUNNER_FLUX_UI_PERFORMANCE_STACKS="1") if args.stacks else None
        for index in range(1, args.samples + 1):
            sample = args.output / f"sample-{index}"
            sample.mkdir()
            with (sample / "test.log").open("w") as log:
                subprocess.run(command + ["-only-testing:FluxIPTVTVRemoteNavigationTests/TVRemoteNavigationTests/testDisplayPacingAtMaximumQuality",
                                          "-resultBundlePath", str(sample / "pacing.xcresult"), "test-without-building"],
                               stdout=log, stderr=subprocess.STDOUT, check=True, env=environment)
            if args.stacks:
                subprocess.run(apple_device(args.device, "copy", "from", "--domain-type", "appDataContainer",
                                           "--domain-identifier", APP, "--source", "Library/Caches/pacing-images.json",
                                           "--destination", str(sample / "pacing-images.json")), check=True)
            data = {}
            for phase in PHASES:
                name = f"pacing-{phase}.json"
                subprocess.run(apple_device(args.device, "copy", "from", "--domain-type", "appDataContainer",
                                           "--domain-identifier", APP, "--source", "Library/Caches/" + name,
                                           "--destination", str(sample / name)), check=True)
                entry = json.loads((sample / name).read_text())
                if entry["phase"] != phase or entry["intervals"] <= 0 or (phase == "video" and entry.get("playerSeconds", 0) <= 0):
                    raise ValueError(f"Invalid phase result: {name}")
                data[phase] = entry
            # The sampled stacks stay in each phase file; the summary keeps the figures.
            report["samples"].append({phase: {key: value for key, value in entry.items() if key != "stacks"}
                                      for phase, entry in data.items()})
            (args.output / "pacing.json").write_text(json.dumps(report, indent=2) + "\n")
    finally:
        for bundle in bundles:
            if installed(args.device, bundle):
                subprocess.run(apple_device(args.device, "uninstall", "app", bundle), check=True)
            if installed(args.device, bundle):
                raise RuntimeError(f"Qualification bundle remains installed: {bundle}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", required=True, help="Paired tvOS device UDID accepted by Xcode and devicectl")
    parser.add_argument("--team", required=True, help="Apple development signing team")
    parser.add_argument("--output", type=Path, required=True, help="New directory for results and logs")
    parser.add_argument("--sources", type=Path, default=ROOT, help="Production tree to compare using this copy of the test")
    parser.add_argument("--packages", type=Path, help="Optional Xcode package checkout/cache directory")
    parser.add_argument("--samples", type=int, default=3, help="Repeated launches of the same freshly built app")
    parser.add_argument("--stacks", action="store_true",
                        help="Diagnostic pass: sample the main thread's stack during pauses, and keep the dSYM")
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")
    args.output = args.output.resolve()
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="tv-pacing-", dir=args.output) as temp:
        run(args, Path(temp))


if __name__ == "__main__":
    main()
