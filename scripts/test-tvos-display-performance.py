#!/usr/bin/env python3
"""Measure a Release build in full graphic quality on an explicitly selected, paired Apple TV,
or on a tvOS simulator (--simulator) when no device is at hand; the figures of a simulator
only compare with those of the same simulator (P6, mission 0.9.64)."""
import argparse
import atexit
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
APP = "com.m4d135.FluxIPTV.PacingQualification"
TESTS = "com.m4d135.FluxIPTV.PacingRemoteTests"
PHASES = ("rest", "grid", "detail", "video", "return", "settled")
DETAIL_PHASES = ("detail-cold", "detail-warm", "detail-next", "detail-previous", "detail-repeat", "detail-settled")
INPUTS = ("FluxIPTVMac", "Sources", "FluxIPTV-AppleTV.xcodeproj", "web", "vendor/YouTubeKit")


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


def simctl(*arguments):
    return subprocess.check_output(["xcrun", "simctl", *arguments], text=True)


def pick_runtime(args):
    runtimes = json.loads(simctl("list", "runtimes", "-j"))["runtimes"]
    available = [entry for entry in runtimes if "tvOS" in entry["identifier"] and entry.get("isAvailable")]
    if args.runtime:
        chosen = [entry for entry in available if entry["identifier"] == args.runtime]
        if not chosen:
            raise SystemExit(f"No installed tvOS runtime named {args.runtime}")
        return chosen[0]
    if not available:
        raise SystemExit("No tvOS simulator runtime is installed")
    return sorted(available, key=lambda entry: entry["identifier"])[-1]


def runtime_label(key):
    runtimes = json.loads(simctl("list", "runtimes", "-j"))["runtimes"]
    for entry in runtimes:
        if entry["identifier"] == key:
            return entry.get("version") or entry["identifier"]
    return key


def wait_until_booted(udid, timeout=300):
    deadline = time.time() + timeout
    while time.time() < deadline:
        devices = json.loads(simctl("list", "devices", "-j"))["devices"]
        for entries in devices.values():
            for device in entries:
                if device["udid"] == udid and device["state"] == "Booted":
                    return
        time.sleep(2)
    raise SystemExit(f"The simulator {udid} did not boot within {timeout} seconds")


def simulator_target(args):
    """The UDID of the simulator the bench runs on, created and booted when new."""
    devices = json.loads(simctl("list", "devices", "-j"))["devices"]
    for key, entries in devices.items():
        for device in entries:
            if device["udid"] == args.sim_device or device["name"] == args.sim_device:
                if device["state"] != "Booted":
                    simctl("boot", device["udid"])
                    wait_until_booted(device["udid"])
                return device["udid"], runtime_label(key)
    runtime = pick_runtime(args)
    types = json.loads(simctl("list", "devicetypes", "-j"))["devicetypes"]
    matching = [entry for entry in types if args.sim_device in (entry["name"], entry["identifier"])]
    if not matching:
        raise SystemExit(f"No simulator device type named {args.sim_device}")
    udid = simctl("create", args.sim_device, matching[0]["identifier"], runtime["identifier"]).strip()
    simctl("boot", udid)
    wait_until_booted(udid)
    return udid, runtime["identifier"]


def simulator_container(udid, bundle):
    result = subprocess.run(["xcrun", "simctl", "get_app_container", udid, bundle, "data"],
                            capture_output=True, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def prepare(args, tree):
    for name in (*INPUTS, "docs"):
        if name == "vendor/YouTubeKit" and not (args.sources / name).is_dir():
            if "vendor/YouTubeKit" not in (args.sources / "FluxIPTV-AppleTV.xcodeproj/project.pbxproj").read_text():
                continue
        shutil.copytree(args.sources / name, tree / name, ignore=shutil.ignore_patterns("xcuserdata", ".DS_Store"))
    native = ROOT / "Tests/Native"
    tests = tree / "Tests/Native/TVRemoteNavigationTests.swift"
    tests.parent.mkdir(parents=True)
    tests.write_text((native / tests.name).read_text().replace("com.m4d135.FluxIPTV.TVCatalogUISmoke", APP))
    if args.force_machine:
        # The disposable copy plays the paths of a machine older than the one
        # the run stands for (P6, mission 0.9.64). The name travels to the app
        # in its launch environment instead of through an environment a
        # simulator run may not carry, and the two readers of the model in
        # this copy answer to it; the production tree is never touched.
        tests.write_text(tests.read_text().replace(
            'ProcessInfo.processInfo.environment["FLUX_FORCE_MACHINE"]',
            f'("{args.force_machine}" as String?)', 1))
        graphics = tree / "FluxIPTVMac/Graphics.swift"
        text = graphics.read_text()
        anchor = "    static let machine: String = {\n"
        if text.count(anchor) != 1:
            raise SystemExit("The production Graphics.swift no longer has its single machine reader")
        graphics.write_text(text.replace(anchor, anchor + """        #if FLUX_DISPLAY_PERFORMANCE
        if let forced = ProcessInfo.processInfo.environment["FLUX_FORCE_MACHINE"], !forced.isEmpty {
            return forced
        }
        #endif
""", 1))
        glass = tree / "FluxIPTVMac/GlassStyle.swift"
        text = glass.read_text()
        anchor = """        let model = machine.hasPrefix("AppleTV") ? machine
            : ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? machine
"""
        if text.count(anchor) != 1:
            raise SystemExit("The production GlassStyle.swift no longer has its single model reader")
        glass.write_text(text.replace(anchor, """        let forced = ProcessInfo.processInfo.environment["FLUX_FORCE_MACHINE"]
        let named = forced.flatMap { $0.isEmpty ? nil : $0 }
        let model = named ?? (machine.hasPrefix("AppleTV") ? machine
            : ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? machine)
""", 1))
    fixture_sources = native
    if args.detail_openings and (args.sources / "Tests/Native/TVCatalogUISmoke.swift").is_file():
        # The app-side fixtures call library APIs from their own revision. The same XCUI runner
        # drives both products. Older fixtures need the names of the additional timing phases.
        fixture_sources = args.sources / "Tests/Native"
    fixture = (fixture_sources / "TVCatalogUISmoke.swift").read_text().replace("com.m4d135.FluxIPTV.TVCatalogUISmoke", APP)
    if args.detail_openings and '"detail-cold"' not in fixture:
        existing = 'let phases = ["rest", "grid", "detail", "video", "return", "settled"]'
        if fixture.count(existing) != 1:
            raise SystemExit("Cannot find the display phase observer in the selected fixture")
        fixture = fixture.replace(existing, 'let phases = ["rest", "grid", "detail", "video", "return", "settled",\n'
                                  '                      "detail-cold", "detail-warm", "detail-next", "detail-previous", "detail-repeat", "detail-settled"]')
    (tree / "FluxIPTVMac/FluxIPTVApp.swift").write_text(fixture + "\n" + (fixture_sources / "TVDisplayPerformance.swift").read_text())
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
    if args.simulator:
        udid, system = simulator_target(args)
        destination = f"platform=tvOS Simulator,id={udid}"
        products = derived / "Build/Products/Release-appletvsimulator"
        details = {"productType": f"Simulator: {args.sim_device}", "systemVersion": system}

        def already_installed(bundle):
            return simulator_container(udid, bundle) is not None

        def remove(bundle):
            subprocess.run(["xcrun", "simctl", "uninstall", udid, bundle], check=True)

        def copy_from_app(name, destination_path):
            container = simulator_container(udid, APP)
            if container is None:
                raise ValueError(f"The app under test left no container for {name}")
            shutil.copyfile(Path(container) / "Library/Caches" / name, destination_path)
    else:
        destination = f"platform=tvOS,id={args.device}"
        products = derived / "Build/Products/Release-appletvos"
        device = json.loads(subprocess.check_output(apple_device(args.device, "info", "details", "--json-output", "-")))["result"]
        details = {"productType": device["hardwareProperties"]["productType"],
                   "systemVersion": device["deviceProperties"]["osVersionNumber"]}

        def already_installed(bundle):
            return installed(args.device, bundle)

        def remove(bundle):
            subprocess.run(apple_device(args.device, "uninstall", "app", bundle), check=True)

        def copy_from_app(name, destination_path):
            subprocess.run(apple_device(args.device, "copy", "from", "--domain-type", "appDataContainer",
                                        "--domain-identifier", APP, "--source", "Library/Caches/" + name,
                                        "--destination", str(destination_path)), check=True)
    environment = dict(os.environ)
    if args.force_machine:
        environment["FLUX_FORCE_MACHINE"] = args.force_machine
    # The P8 switches (mission 0.9.64, 11/12 — the two pauses of the Apple TV
    # HD of David): the bench poses them as TEST_RUNNER_FLUX_P8_*, the test
    # carries every FLUX_P8_* to the app without a rebuild, and the phase
    # files say which were lit. The bare name travels beside the prefixed one,
    # so the test finds it whichever way the runner receives it.
    for name, value in list(environment.items()):
        if name.startswith("TEST_RUNNER_FLUX_P8_"):
            environment[name.removeprefix("TEST_RUNNER_")] = value
    if args.liste:
        # The test runner receives it without the prefix (P6, mission 0.9.64):
        # the test carries it to the app, and the fixture loads the great list.
        # The list travels as an absolute address of a staged copy, outside the
        # guarded folders of the home: the app under test reads it from there.
        # It holds the addresses of an account: it does not stay there after the run.
        staged = Path(tempfile.gettempdir()) / ("flux-p6-liste-" + args.output.resolve().name)
        atexit.register(shutil.rmtree, staged, ignore_errors=True)
        shutil.copytree(args.liste.resolve(), staged, dirs_exist_ok=True)
        environment["TEST_RUNNER_FLUX_PERF_LISTE"] = str(staged)
    command = ["xcodebuild", "-project", str(tree / "FluxIPTV-AppleTV.xcodeproj"), "-scheme", "FluxIPTVTVRemoteNavigation",
               "-configuration", "Release", "-destination", destination, "-derivedDataPath", str(derived),
               "-parallel-testing-enabled", "NO",
               "SWIFT_OPTIMIZATION_LEVEL=-O", "SWIFT_ACTIVE_COMPILATION_CONDITIONS=FLUX_CATALOG_UI_TESTING FLUX_DISPLAY_PERFORMANCE",
               "COMPILER_INDEX_STORE_ENABLE=NO", "-onlyUsePackageVersionsFromResolvedFile"]
    if not args.simulator:
        command += ["-allowProvisioningUpdates", f"DEVELOPMENT_TEAM={args.team}"]
    if args.packages:
        command += ["-clonedSourcePackagesDirPath", str(args.packages)]
    with (args.output / "build.log").open("w") as log:
        subprocess.run(command + ["build-for-testing"], stdout=log, stderr=subprocess.STDOUT, check=True, env=environment)
    if args.keep_products:
        # Keep the application and its matched XCTest runner for alternating runs without a rebuild.
        shutil.copytree(derived / "Build/Products", args.output / "Products", symlinks=True)
    binary = products / "FluxIPTVTV.app/FluxIPTVTV"
    if args.stacks:
        # The symbols of this exact build, kept beside the samples that need them.
        shutil.copytree(products / "FluxIPTVTV.app.dSYM", args.output / "FluxIPTVTV.app.dSYM")
    report = {"configuration": "Release -O arm64", "inputsSHA256": digest(args.output / "inputs.sha256"),
              "binarySHA256": digest(binary), "binaryUUID": subprocess.check_output(["dwarfdump", "--uuid", str(binary)], text=True).split()[1],
              "productType": details["productType"], "systemVersion": details["systemVersion"],
              "xcode": subprocess.check_output(["xcodebuild", "-version"], text=True).splitlines(), "samples": []}
    if args.force_machine:
        report["forcedMachine"] = args.force_machine
    if args.liste:
        report["liste"] = str(args.liste)
    lit_p8 = {name: value for name, value in environment.items() if name.startswith("FLUX_P8_")}
    if lit_p8:
        report["p8Switches"] = dict(sorted(lit_p8.items()))
    bundles = (APP, TESTS + ".xctrunner")
    for bundle in bundles:
        if already_installed(bundle):
            raise SystemExit(f"The qualification bundle already exists on the device: {bundle}")
    try:
        # With --stacks, the app samples the stack of its main thread while its display
        # callbacks are overdue: a diagnostic pass, named afterwards by
        # scripts/name-tvos-display-stacks.py. Its figures are not those of a plain pass.
        if args.stacks:
            environment["TEST_RUNNER_FLUX_UI_PERFORMANCE_STACKS"] = "1"
        for index in range(1, args.samples + 1):
            sample = args.output / f"sample-{index}"
            sample.mkdir()
            test = "testRepeatedFilmDetailOpenings" if args.detail_openings else "testDisplayPacingAtMaximumQuality"
            with (sample / "test.log").open("w") as log:
                subprocess.run(command + [f"-only-testing:FluxIPTVTVRemoteNavigationTests/TVRemoteNavigationTests/{test}",
                                          "-resultBundlePath", str(sample / "pacing.xcresult"), "test-without-building"],
                               stdout=log, stderr=subprocess.STDOUT, check=True, env=environment)
            if args.stacks:
                copy_from_app("pacing-images.json", sample / "pacing-images.json")
            data = {}
            for phase in (DETAIL_PHASES if args.detail_openings else PHASES):
                name = f"pacing-{phase}.json"
                copy_from_app(name, sample / name)
                entry = json.loads((sample / name).read_text())
                if entry["phase"] != phase or entry["intervals"] <= 0 or (phase == "video" and entry.get("playerSeconds", 0) <= 0):
                    raise ValueError(f"Invalid phase result: {name}")
                if args.detail_openings and phase != "detail-settled":
                    for line in (sample / "test.log").read_text().splitlines():
                        if line.startswith("TV_DETAIL_OPEN " + phase + " "):
                            box, action = map(float, line.split()[2:4])
                            entry["visibleTitleXCTestMS"] = box
                            entry["usableActionXCTestMS"] = action
                            break
                    else:
                        raise ValueError(f"No remote-to-fiche measurements for {phase}")
                data[phase] = entry
            # The sampled stacks stay in each phase file; the summary keeps the figures.
            report["samples"].append({phase: {key: value for key, value in entry.items() if key != "stacks"}
                                      for phase, entry in data.items()})
            (args.output / "pacing.json").write_text(json.dumps(report, indent=2) + "\n")
    finally:
        for bundle in bundles:
            if already_installed(bundle):
                remove(bundle)
            if already_installed(bundle):
                raise RuntimeError(f"Qualification bundle remains installed: {bundle}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", help="Paired tvOS device UDID accepted by Xcode and devicectl")
    parser.add_argument("--simulator", action="store_true",
                        help="Run on a tvOS simulator instead of a paired device; its figures only compare with the same simulator")
    parser.add_argument("--sim-device", default="Apple TV 4K (4th generation) (at 1080p)",
                        help="Name or UDID of the simulator to run on, created and booted when new (P6, mission 0.9.64)")
    parser.add_argument("--runtime", help="tvOS runtime identifier for a simulator this run creates (default: the newest installed)")
    parser.add_argument("--force-machine", metavar="MODEL",
                        help="Model identifier the app under test believes it runs on, forwarded by the test (for example AppleTV5,3)")
    parser.add_argument("--liste", type=Path,
                        help="Directory of the great list of P1 (generer_liste.py): the fixture loads its films, for a run at the scale of David (P6, mission 0.9.64)")
    parser.add_argument("--team", help="Apple development signing team, required with --device")
    parser.add_argument("--output", type=Path, required=True, help="New directory for results and logs")
    parser.add_argument("--sources", type=Path, default=ROOT, help="Production tree to compare using this copy of the test")
    parser.add_argument("--packages", type=Path, help="Optional Xcode package checkout/cache directory")
    parser.add_argument("--samples", type=int, default=3, help="Repeated launches of the same freshly built app")
    parser.add_argument("--keep-products", action="store_true", help="Retain Products and its xctestrun file for test-without-building")
    parser.add_argument("--detail-openings", action="store_true", help="Compare cold, warm and alternating fiches using the remote")
    parser.add_argument("--stacks", action="store_true",
                        help="Diagnostic pass: sample the main thread's stack during pauses, and keep the dSYM")
    args = parser.parse_args()
    if bool(args.device) == bool(args.simulator):
        parser.error("Give exactly one of --device or --simulator")
    if args.device and not args.team:
        parser.error("--team is required with --device")
    if args.samples < 1:
        parser.error("--samples must be positive")
    args.output = args.output.resolve()
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="tv-pacing-", dir=args.output) as temp:
        run(args, Path(temp))


if __name__ == "__main__":
    main()
