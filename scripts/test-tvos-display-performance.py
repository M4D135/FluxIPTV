#!/usr/bin/env python3
"""Measure a Release build in full graphic quality on an explicitly selected, paired Apple TV,
or on a tvOS simulator (--simulator) when no device is at hand; the figures of a simulator
only compare with those of the same simulator (P6, mission 0.9.64)."""
import argparse
from contextlib import ExitStack
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import plistlib
import re
import shutil
import signal
import subprocess
import tempfile
import time

from tvos_bounded import run as bounded
from tvos_fixture import copy_inputs


ROOT = Path(__file__).resolve().parents[1]
APP = "com.m4d135.FluxIPTV.PacingQualification"
TESTS = "com.m4d135.FluxIPTV.PacingRemoteTests"
PHASES = ("rest", "grid", "detail", "video", "return", "settled")
DETAIL_PHASES = ("detail-cold", "detail-warm", "detail-next", "detail-previous", "detail-repeat", "detail-settled")


def digest(path):
    checksum = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            checksum.update(chunk)
    return checksum.hexdigest()


def binary_identity(output):
    images = re.findall(r"^UUID:\s+([a-fA-F0-9-]{36})\s+\((\w+)\)", output, re.MULTILINE)
    if len(images) != 1:
        raise ValueError("Expected one architecture and UUID for the measured build")
    return images[0]


def apple_device(device, *args):
    return ["xcrun", "devicectl", "device", *args, "--device", device, "--quiet", "--timeout", "60"]


def installed(device, bundle):
    report = subprocess.check_output(apple_device(device, "info", "apps", "--include-default-apps",
                                                  "--bundle-id", bundle, "--json-output", "-"))
    result = json.loads(report)["result"]
    apps = result.get("apps")
    if (result.get("matchingBundleIdentifier") != bundle or not isinstance(apps, list)
            or any(not isinstance(app, dict) or app.get("bundleIdentifier") != bundle for app in apps)):
        raise ValueError(f"Unexpected bundle inventory for {bundle}")
    return bool(apps)


def simctl(*arguments):
    return subprocess.check_output(["xcrun", "simctl", *arguments], text=True, timeout=60)


def run_logged(seconds, command, path, environment):
    with path.open("w") as log:
        status = bounded(seconds, command, stdout=log, stderr=subprocess.STDOUT, env=environment)
    if status:
        raise SystemExit(status)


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
    return max(available, key=lambda entry: tuple(map(int, re.findall(r"\d+", entry.get("version") or entry["identifier"]))))


def runtime_label(key):
    runtimes = json.loads(simctl("list", "runtimes", "-j"))["runtimes"]
    for entry in runtimes:
        if entry["identifier"] == key:
            return entry.get("version") or entry["identifier"]
    return key


def wait_until_booted(udid, timeout=300):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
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
    requested = getattr(args, "runtime", None)
    matches = []
    for key, entries in devices.items():
        if ".tvOS-" not in key or (requested and key != requested):
            continue
        version = tuple(map(int, re.findall(r"\d+", key.split(".tvOS-")[-1])))
        for device in entries:
            if not device.get("isAvailable", True):
                continue
            exact = device["udid"] == args.sim_device
            if exact or device["name"] == args.sim_device:
                matches.append(((exact, version), key, device))
    if matches:
        matches.sort(key=lambda item: item[0], reverse=True)
        priority, key, device = matches[0]
        if len(matches) > 1 and priority == matches[1][0]:
            raise SystemExit("Multiple matching tvOS simulators. Select one by UDID.")
        if device["state"] != "Booted":
            simctl("boot", device["udid"])
            wait_until_booted(device["udid"])
        return device["udid"], runtime_label(key)
    runtime = pick_runtime(args)
    types = json.loads(simctl("list", "devicetypes", "-j"))["devicetypes"]
    matching = [entry for entry in types if args.sim_device in (entry["name"], entry["identifier"])
                and (entry.get("productFamily") == "Apple TV" or "Apple-TV" in entry["identifier"])]
    if not matching:
        raise SystemExit(f"No simulator device type named {args.sim_device}")
    udid = simctl("create", args.sim_device, matching[0]["identifier"], runtime["identifier"]).strip()
    if not re.fullmatch(r"[a-fA-F0-9]{8}(?:-[a-fA-F0-9]{4}){3}-[a-fA-F0-9]{12}", udid):
        raise SystemExit("Invalid simulator identifier returned by simctl")
    simctl("boot", udid)
    wait_until_booted(udid)
    return udid, runtime.get("version") or runtime["identifier"]


def simulator_apps(udid):
    # A failed get_app_container does not distinguish absence from a simulator error.
    inventory = simctl("listapps", udid)
    if not inventory.strip():
        raise ValueError("Missing simulator inventory")
    apps = plistlib.loads(subprocess.check_output(
        ["/usr/bin/plutil", "-convert", "xml1", "-o", "-", "-"], input=inventory.encode()))
    if not isinstance(apps, dict):
        raise ValueError("Invalid simulator inventory")
    return apps


def lock_destination(identifier, cleanup):
    import fcntl
    # The qualification bundle IDs are shared across worktrees and output folders.
    key = hashlib.sha256(identifier.lower().encode()).hexdigest()
    path = Path(tempfile.gettempdir()) / f"flux-pacing-{key}.lock"
    handle = cleanup.enter_context(path.open("a"))
    try:
        fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        raise SystemExit("Another qualification is running on this destination")


def register_cleanup(installed, remove, cleanup):
    def uninstall(bundle):
        if installed(bundle):
            remove(bundle)
        if installed(bundle):
            raise RuntimeError(f"Qualification bundle remains installed: {bundle}")

    for bundle in (TESTS + ".xctrunner", APP):
        cleanup.callback(uninstall, bundle)


def force_machine(tree, tests, machine):
    # The disposable runner forwards the requested model even when XCTest drops its environment.
    selector = 'ProcessInfo.processInfo.environment["FLUX_FORCE_MACHINE"]'
    source = tests.read_text()
    if source.count(selector) != 1:
        raise SystemExit("Cannot find the model override in the remote runner")
    tests.write_text(source.replace(selector, f'({json.dumps(machine)} as String?)', 1))

    # Older revisions read the model in Graphics, newer ones in the shared core.
    reader = tree / "FluxIPTVMac/Graphics.swift"
    text = reader.read_text()
    anchor = "    static let machine: String = {\n"
    if anchor not in text:
        reader = tree / "Sources/FluxIPTVCore/DeviceQuality.swift"
        text = reader.read_text()
        anchor = "    public static let machine: String = {\n"
    if text.count(anchor) != 1:
        raise SystemExit(f"Cannot identify a unique machine reader in {reader.name}")
    reader.write_text(text.replace(anchor, anchor + """        #if FLUX_DISPLAY_PERFORMANCE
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


def prepare(args, tree):
    copy_inputs(args.sources, tree)
    native = ROOT / "Tests/Native"
    tests = tree / "Tests/Native/TVRemoteNavigationTests.swift"
    tests.parent.mkdir(parents=True)
    tests.write_text((native / tests.name).read_text().replace("com.m4d135.FluxIPTV.TVCatalogUISmoke", APP))
    if args.force_machine:
        force_machine(tree, tests, args.force_machine)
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
    inputs = [p for p in tree.rglob("*") if p.is_file()]
    manifest = "".join(f"{digest(p)}  {p.relative_to(tree)}\n" for p in sorted(inputs))
    (args.output / "inputs.sha256").write_text(manifest)


def stage_list(source, cleanup):
    private = Path(cleanup.enter_context(tempfile.TemporaryDirectory(prefix="flux-p6-liste-")))
    # TVCatalogUISmoke only reads the films and their categories.
    for name in ("vod-streams.json", "vod-categories.json"):
        shutil.copyfile(source / name, private / name)
    return private


def runner_environment(args, staged):
    environment = dict(os.environ)
    # These three controls belong to this invocation, even after a manual replay.
    for name in ("FLUX_FORCE_MACHINE", "FLUX_PERF_LISTE", "FLUX_UI_PERFORMANCE_STACKS"):
        environment.pop(name, None)
        environment.pop("TEST_RUNNER_" + name, None)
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
    for name, value in list(environment.items()):
        if name.startswith("FLUX_P8_"):
            environment["TEST_RUNNER_" + name] = value
    if staged:
        # The test runner receives it without the prefix (P6, mission 0.9.64):
        # the test carries it to the app, and the fixture loads the great list.
        # The list travels as an absolute address of a staged copy, outside the
        # guarded folders of the home: the app under test reads it from there.
        # It holds the addresses of an account: it does not stay there after the run.
        environment["TEST_RUNNER_FLUX_PERF_LISTE"] = str(staged)
    return environment


def validate_phase(entry, phase, machine, switches, stacks):
    if (entry.get("phase") != phase or type(entry.get("intervals")) is not int or entry["intervals"] <= 0
            or (machine and entry.get("machine") != machine) or entry.get("p8Switches", {}) != switches
            or (stacks and not isinstance(entry.get("stacks"), list))
            or (not stacks and "stacks" in entry)):
        raise ValueError(f"Invalid phase result or measurement settings: {phase}")
    if phase == "video":
        seconds = entry.get("playerSeconds")
        if type(seconds) not in (int, float) or not math.isfinite(seconds) or seconds <= 0:
            raise ValueError("No playback in video phase")


def detail_timings(path):
    phases = DETAIL_PHASES[:-1]  # No remote press during detail-settled.
    timings = {}
    with path.open(errors="replace") as log:
        for line in log:
            if not line.startswith("TV_DETAIL_OPEN "):
                continue
            _, phase, title, action = line.split()
            visible, usable = float(title), float(action)
            if phase not in phases or phase in timings or not 0 <= visible <= usable < math.inf:
                raise ValueError(f"Invalid remote-to-fiche measurements for {phase}")
            timings[phase] = (visible, usable)
    if len(timings) != len(phases):
        raise ValueError(f"Missing remote-to-fiche measurements: {sorted(set(phases) - timings.keys())}")
    return timings


def run(args, temp, cleanup):
    staged = stage_list(args.liste, cleanup) if args.liste else None
    tree = temp / "fixture"
    prepare(args, tree)
    derived = temp / "derived"
    if args.simulator:
        udid, system = simulator_target(args)
        destination = f"platform=tvOS Simulator,id={udid}"
        products = derived / "Build/Products/Release-appletvsimulator"
        details = {"productType": f"Simulator: {args.sim_device}", "systemVersion": system}

        def already_installed(bundle):
            return bundle in simulator_apps(udid)

        def remove(bundle):
            simctl("uninstall", udid, bundle)

        def copy_from_app(name, destination_path):
            shutil.copyfile(cache / name, destination_path)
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
    lock_destination(udid if args.simulator else args.device, cleanup)
    environment = runner_environment(args, staged)
    command = ["xcodebuild", "-project", str(tree / "FluxIPTV-AppleTV.xcodeproj"), "-scheme", "FluxIPTVTVRemoteNavigation",
               "-configuration", "Release", "-destination", destination, "-derivedDataPath", str(derived),
               "-parallel-testing-enabled", "NO", "ONLY_ACTIVE_ARCH=YES",
               "SWIFT_OPTIMIZATION_LEVEL=-O", "SWIFT_ACTIVE_COMPILATION_CONDITIONS=FLUX_CATALOG_UI_TESTING FLUX_DISPLAY_PERFORMANCE",
               "COMPILER_INDEX_STORE_ENABLE=NO", "-onlyUsePackageVersionsFromResolvedFile"]
    if not args.simulator:
        command += ["-allowProvisioningUpdates", f"DEVELOPMENT_TEAM={args.team}"]
    if args.packages:
        command += ["-clonedSourcePackagesDirPath", str(args.packages)]
    run_logged(3600, command + ["build-for-testing"], args.output / "build.log", environment)
    if args.keep_products:
        # Keep the application and its matched XCTest runner for alternating runs without a rebuild.
        shutil.copytree(derived / "Build/Products", args.output / "Products", symlinks=True)
    binary = products / "FluxIPTVTV.app/FluxIPTVTV"
    if args.stacks:
        # The symbols of this exact build, kept beside the samples that need them.
        shutil.copytree(products / "FluxIPTVTV.app.dSYM", args.output / "FluxIPTVTV.app.dSYM")
    identifier, arch = binary_identity(subprocess.check_output(["dwarfdump", "--uuid", str(binary)], text=True))
    report = {"configuration": f"Release -O {arch}", "inputsSHA256": digest(args.output / "inputs.sha256"),
              "binarySHA256": digest(binary), "binaryUUID": identifier,
              "productType": details["productType"], "systemVersion": details["systemVersion"],
              "xcode": subprocess.check_output(["xcodebuild", "-version"], text=True, timeout=60).splitlines(), "samples": []}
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
    register_cleanup(already_installed, remove, cleanup)
    # With --stacks, the app samples the stack of its main thread while its display
    # callbacks are overdue: a diagnostic pass, named afterwards by
    # scripts/name-tvos-display-stacks.py. Its figures are not those of a plain pass.
    if args.stacks:
        environment["TEST_RUNNER_FLUX_UI_PERFORMANCE_STACKS"] = "1"
    for index in range(1, args.samples + 1):
        sample = args.output / f"sample-{index}"
        sample.mkdir()
        test = "testRepeatedFilmDetailOpenings" if args.detail_openings else "testDisplayPacingAtMaximumQuality"
        run_logged(1200, command + [f"-only-testing:FluxIPTVTVRemoteNavigationTests/TVRemoteNavigationTests/{test}",
                                    "-resultBundlePath", str(sample / "pacing.xcresult"), "test-without-building"],
                   sample / "test.log", environment)
        if args.simulator:
            container = Path(simctl("get_app_container", udid, APP, "data").strip())
            if not container.is_absolute():
                raise ValueError("Missing simulator data container")
            cache = container / "Library/Caches"
        if args.stacks:
            copy_from_app("pacing-images.json", sample / "pacing-images.json")
        timings = detail_timings(sample / "test.log") if args.detail_openings else {}
        data = {}
        for phase in (DETAIL_PHASES if args.detail_openings else PHASES):
            name = f"pacing-{phase}.json"
            copy_from_app(name, sample / name)
            entry = json.loads((sample / name).read_text())
            validate_phase(entry, phase, args.force_machine, lit_p8, args.stacks)
            if phase in timings:
                entry["visibleTitleXCTestMS"], entry["usableActionXCTestMS"] = timings[phase]
            data[phase] = entry
        # The sampled stacks stay in each phase file; the summary keeps the figures.
        report["samples"].append({phase: {key: value for key, value in entry.items() if key != "stacks"}
                                  for phase, entry in data.items()})
        (args.output / "pacing.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", help="Paired tvOS device UDID accepted by Xcode and devicectl")
    parser.add_argument("--simulator", action="store_true",
                        help="Run on a tvOS simulator instead of a paired device; its figures only compare with the same simulator")
    parser.add_argument("--sim-device", default="Apple TV 4K (4th generation) (at 1080p)",
                        help="Name or UDID of the simulator to run on, created and booted when new (P6, mission 0.9.64)")
    parser.add_argument("--runtime", help="tvOS runtime identifier for an existing or new simulator (default: newest match)")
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
    if args.device and args.liste:
        parser.error("--liste needs --simulator to read the staged folder on the Mac")
    if args.stacks and (args.simulator or args.detail_openings):
        parser.error("--stacks needs the standard display pacing test on a physical Apple TV")
    if args.samples < 1:
        parser.error("--samples must be positive")
    args.output = args.output.resolve()
    args.output.mkdir(parents=True)

    def interrupt(signum, frame):
        raise SystemExit(128 + signum)

    # Unwind the temporary list, bundles and destination lock on CI cancellation.
    with ExitStack() as cleanup:
        for sig in (signal.SIGTERM, signal.SIGHUP):
            previous = signal.signal(sig, interrupt)
            cleanup.callback(signal.signal, sig, previous)
        temp = cleanup.enter_context(tempfile.TemporaryDirectory(prefix="tv-pacing-", dir=args.output))
        run(args, Path(temp), cleanup)


if __name__ == "__main__":
    main()
