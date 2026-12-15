from contextlib import ExitStack, redirect_stderr, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import plistlib
import re
import runpy
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
    PACING = runpy.run_path(str(SCRIPTS / "test-tvos-display-performance.py"))


class FixtureTests(unittest.TestCase):
    def test_remote_project_and_scheme_are_configured_in_memory(self):
        from xml.etree import ElementTree
        with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
            configure = runpy.run_path(str(SCRIPTS / "add-tvos-remote-test-target.py"))["configure"]
        project = SCRIPTS.parent / "FluxIPTV-AppleTV.xcodeproj"
        pbx = (project / "project.pbxproj").read_text()
        scheme = ElementTree.parse(project / "xcshareddata/xcschemes/FluxIPTVTV.xcscheme")
        with tempfile.TemporaryDirectory() as work, patch.object(Path, "is_file", return_value=True), \
                patch.object(Path, "read_text", side_effect=["@main @MainActor private struct TVCatalogUISmoke", pbx]), \
                patch.object(ElementTree, "parse", return_value=scheme), patch.object(Path, "write_text") as save, \
                patch.object(ElementTree.ElementTree, "write") as save_scheme:
            configure(Path(work), "org.example.fixture")
            self.assertIn("org.example.fixture", save.call_args.args[0])
            self.assertEqual(save_scheme.call_args.args[0].name, "FluxIPTVTVRemoteNavigation.xcscheme")
            self.assertEqual(len(scheme.findall("TestAction/Testables/TestableReference")), 1)

    def test_disposable_checkout_must_not_share_writable_files(self):
        private = runpy.run_path(str(SCRIPTS / "tvos_fixture.py"))["check_private_outputs"]
        with tempfile.TemporaryDirectory() as work:
            root = Path(work).resolve()
            checkout = root / "copy"
            checkout.mkdir()
            original = root / "original"
            original.write_text("unchanged")
            output = checkout / "file"
            private(checkout, [output])
            output.write_text("copy")
            private(checkout, [output])
            output.unlink()
            os.link(original, output)
            with self.assertRaises(ValueError):
                private(checkout, [output])
            output.unlink()
            output.symlink_to(original)
            with self.assertRaises(ValueError):
                private(checkout, [output])
            (checkout / "parent").symlink_to(root)
            with self.assertRaises(ValueError):
                private(checkout, [checkout / "parent/missing"])
            self.assertEqual(original.read_text(), "unchanged")

    def test_bounded_commands_preserve_failures_and_stop_on_cancellation(self):
        helper = [sys.executable, SCRIPTS / "tvos_bounded.py"]
        for seconds, code, status in (("4", "exit(37)", 37), ("0.1", "import time; time.sleep(3)", 124)):
            result = subprocess.run([*helper, seconds, sys.executable, "-c", code], capture_output=True, timeout=9)
            self.assertEqual(result.returncode, status, result.stderr)
        child = """
import signal, sys, time
def stop(*args):
    print("stopped", flush=True)
    sys.exit(0)
signal.signal(signal.SIGTERM, stop)
print("ready", flush=True)
time.sleep(6)
"""
        with subprocess.Popen([*helper, "4", sys.executable, "-c", child], text=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
            self.assertEqual(process.stdout.readline().strip(), "ready")
            process.terminate()
            output, error = process.communicate(timeout=9)
            self.assertEqual(process.returncode, 143, error)
            self.assertEqual(output.strip(), "stopped")

    def test_only_new_valid_simulators_reach_cleanup(self):
        identifier = "ABCDEF00-0000-0000-0000-000000000001"
        for name in ("catalog-ui", "stack", "first-start"):
            source = (SCRIPTS / f"test-tvos-{name}.sh").read_text()
            variable = "simulator" if name == "first-start" else "simulator_id"
            lines = source.splitlines()
            start = next(i for i, line in enumerate(lines) if "simctl create " in line)
            end = next(i for i in range(start + 1, len(lines)) if not lines[i] or lines[i].startswith("printf "))
            # Only evaluate the assignment and its validation, with synthetic output and status.
            assign = lines[start].split("=", 1)[0] + '="$(printf %s "$1"; exit "$2")"'
            check = "\n".join(["set -e", variable + "=", f"trap 'echo \"${variable}\"' EXIT",
                               assign, *lines[start + 1:end]])
            for value, status, expected in ((identifier, 0, identifier), ("booted", 0, ""), ("f" * 36, 0, ""),
                                            (identifier, 1, "")):
                with self.subTest(script=name, value=value, status=status):
                    result = subprocess.run(["bash", "-c", check, "fixture", value, str(status)],
                                            text=True, capture_output=True)
                    self.assertEqual(result.stdout.strip(), expected)
                    self.assertEqual(result.returncode == 0, bool(expected))

    def test_only_project_resources_and_local_packages_are_copied(self):
        copy_inputs = PACING["copy_inputs"]
        project = (SCRIPTS.parent / "FluxIPTV-AppleTV.xcodeproj/project.pbxproj").read_text()
        resources = set(re.findall(r"path = \.\./([^;]+);", project))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for name in (*resources, "web/unused", "docs/unused", "vendor/YouTubeKit/Package.swift",
                         "vendor/YouTubeKit/.build/unused", "Sources/file", "FluxIPTVMac/file"):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture")
            # Use a plain fixture folder in place of an Xcode project.
            with patch.dict(copy_inputs.__globals__, PROJECT="model"):
                (root / "model").mkdir()
                (root / "model/project.pbxproj").write_text(project)
                target = root / "copy"
                copy_inputs(root, target)
            files = {str(f.relative_to(target)) for f in target.rglob("*") if f.is_file()}
            self.assertEqual(files, resources | {"model/project.pbxproj", "vendor/YouTubeKit/Package.swift",
                                                 "Sources/file", "FluxIPTVMac/file"})


class FirstStartTests(unittest.TestCase):
    def test_requires_profile_data_in_the_preferences(self):
        source = (SCRIPTS / "test-tvos-first-start.sh").read_text()
        reader = source.split('python3 - "$library"', 1)[1].split("\n", 1)[1].split("\nPY\n", 1)[0]
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "library.plist"
            for value, valid in ((b"", False), ("other", False), (b"packed fixture", True)):
                path.write_bytes(plistlib.dumps({"dockiptv.library/profiles.json": value}, fmt=plistlib.FMT_BINARY))
                result = subprocess.run([sys.executable, "-c", reader, path], capture_output=True)
                self.assertEqual(result.returncode == 0, valid, result.stderr)

    def test_runtime_without_embedded_device_types(self):
        source = (SCRIPTS / "test-tvos-first-start.sh").read_text()
        reader = source.split('python3 - "$work/simulators.json"', 1)[1].split("\n", 1)[1].split("\nPY\n", 1)[0]
        inventory = {"runtimes": [{"identifier": "test.tvOS-26", "isAvailable": True}],
                     "devicetypes": [{"identifier": "test.Apple-TV-4K", "productFamily": "Apple TV"}]}
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "inventory.json"
            path.write_text(json.dumps(inventory))
            selected = subprocess.check_output([sys.executable, "-c", reader, path], text=True)
            self.assertEqual(selected.splitlines(), ["test.tvOS-26", "test.Apple-TV-4K"])


class StackTests(unittest.TestCase):
    def test_stack_guide_and_full_home_have_the_same_movie_as_the_capture_fixture(self):
        source = (SCRIPTS / "test-tvos-stack.sh").read_text()
        setup = source[source.index('cat "$repo_root/Tests/Native/TVCatalogUISmoke.swift"'):source.index('created=')]
        with tempfile.TemporaryDirectory(prefix="dock été ") as temp:
            target = Path(temp) / "FluxIPTVMac/BackdropsTV/Backdrops/fixture-trailer.mp4"
            target.parent.mkdir(parents=True)
            subprocess.run(["bash", "-euc", setup], check=True,
                           env=dict(PATH=os.environ["PATH"], repo_root=str(SCRIPTS.parent), repository=temp))
            self.assertEqual(target.read_bytes(), (SCRIPTS.parent / "Tests/Native/Fixtures/trailer.mp4").read_bytes())

    def test_partial_capture_runs_preserve_unrelated_restoration_evidence(self):
        source = (SCRIPTS / "test-tvos-catalog-ui.sh").read_text()
        # Exercise only the selection and initialization of the output paths.
        block = source[source.index("capture_paths=()"):source.index('  mkdir -p "$scenario_root"')]
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "live-restored.png"
            for flows, captures, keep in (("fixture", "", True), ("", "home", True),
                                          ("", "theme-neon:live-restored", True), ("", "live-restored:1", False)):
                with self.subTest(flows=flows, captures=captures):
                    path.write_text("previous")
                    subprocess.run(["bash", "-ec", block + "done"], check=True, capture_output=True,
                                   env=dict(PATH=os.environ["PATH"], capture_root=work, selected_flows=flows,
                                            selected_captures=captures))
                    self.assertEqual(path.exists(), keep)
            end = source.split('  if [[ "$scenario_failed" -ne 0 ]]; then', 1)[1].split("\ndone\n", 1)[0]
            finish = 'if [[ "$scenario_failed" -ne 0 ]]; then' + end
            log = Path(work) / "live-restored-stderr.log"
            for folder, expected in (("repeats/one", "repeats/one"), ("themes/neon", "repeats/one")):
                root = Path(work) / folder
                root.mkdir(parents=True)
                (root / path.name).write_text(folder)
                (root / "live-restored-ready.json").write_text("{}")
                log.write_text("stale")
                subprocess.run(["bash", "-ec", finish], check=True, capture_output=True,
                               env=dict(PATH=os.environ["PATH"], capture_root=work, scenario_root=str(root),
                                        scenario_failed="0", scenario="live-restored", filename=path.name))
                self.assertEqual(log.exists(), folder.startswith("themes/"))
                self.assertEqual(path.read_text(), expected)

    def test_stack_measurement_bounds_the_build_and_simulator_commands(self):
        source = (SCRIPTS / "test-tvos-stack.sh").read_text().split("simulator_id=\"\"", 1)[1]
        for line in source.replace("\\\n", " ").splitlines():
            if "xcrun simctl " in line or "xcodebuild " in line:
                with self.subTest(command=line):
                    self.assertRegex(line, r"bounded [1-9]\d* (?:env .* )?(xcrun simctl|xcodebuild) ")

    def test_capture_and_flow_selections_cannot_skip_both_suites(self):
        script = SCRIPTS / "test-tvos-catalog-ui.sh"
        checks = script.read_text().split('if [[ "$(uname -s)"', 1)[0]
        flow = "testFilmFicheHoldsTheRemoteAndGivesItBack"
        for flows, captures, valid in (("", "", True), (flow, "", True), ("", "folds-column+live:live", True),
                                       (flow, "all", False), ("testMissing", "", False), (" ", "", False),
                                       ("", "  ", False), ("", "../home", False)):
            with self.subTest(flows=flows, captures=captures):
                result = subprocess.run(["bash", "-c", checks, script], capture_output=True,
                                        env=dict(PATH=os.environ["PATH"], FLUX_TVOS_FLOWS=flows,
                                                 FLUX_TVOS_CAPTURES=captures))
                self.assertEqual(result.returncode == 0, valid, result.stderr)

    def test_conditional_flows_cannot_pass_by_skipping_every_test(self):
        script = SCRIPTS / "test-tvos-catalog-ui.sh"
        checks = script.read_text().split('if [[ "$(uname -s)"', 1)[0]
        measure = "testMeasureTheHomeScreenAtRest"
        normal = "testFilmFicheHoldsTheRemoteAndGivesItBack"
        for flows, enabled, valid in (
                ("testRepeatedFilmDetailOpenings testDisplayPacingAtMaximumQuality", "", False),
                ("testWalkTheInstalledApplicationAndCaptureIt", "", False),
                (measure, "", False), (measure, "1", True),
                (normal + " " + measure, "", True), (normal + " " + normal, "", False)):
            with self.subTest(flows=flows, enabled=enabled):
                result = subprocess.run(["bash", "-c", checks, script], capture_output=True,
                                        env=dict(PATH=os.environ["PATH"], FLUX_TVOS_FLOWS=flows,
                                                 TEST_RUNNER_FLUX_UI_MEASURE=enabled))
                self.assertEqual(result.returncode == 0, valid, result.stderr)

    def test_only_a_complete_watermark_from_the_requested_screen_passes(self):
        source = (SCRIPTS / "test-tvos-stack.sh").read_text()
        reader = source.split('cat > "$work/read.py"', 1)[1].split("\n", 1)[1].split("\nPY\n", 1)[0]
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "report.json"
            for scenario, peak, painted, valid in (("home", 512, 960, True), ("home", 513, 960, False),
                                                    ("movie", 40, 960, False), ("home", 400, 400, False),
                                                    ("home", 40, 0, False), ("home", -1, 960, False)):
                with self.subTest(scenario=scenario, peak=peak, painted=painted):
                    path.write_text(json.dumps(dict(status="ready", scenario=scenario, mainStackPeakKB=peak,
                                                    mainStackPaintedKB=painted)))
                    result = subprocess.run([sys.executable, "-c", reader, path, "home", "512"], capture_output=True)
                    self.assertEqual(result.returncode, 0 if valid else 1, result.stdout)
                    self.assertFalse(result.stderr)


class PacingTests(unittest.TestCase):
    def test_build_and_test_commands_restore_signal_handlers_and_keep_the_log(self):
        import signal
        launch = PACING["run_logged"]
        handlers = {sig: signal.getsignal(sig) for sig in (signal.SIGINT, signal.SIGHUP, signal.SIGTERM)}
        with tempfile.TemporaryDirectory() as temp:
            log = Path(temp) / "build log"
            for timeout, code, expected in ((8, "exit(37)", 37), (0.25, "import time; time.sleep(8)", 124)):
                with self.assertRaises(SystemExit) as result:
                    launch(timeout, [sys.executable, "-c", code], log, os.environ)
                self.assertEqual(result.exception.code, expected)
                for sig, previous in handlers.items():
                    self.assertIs(signal.getsignal(sig), previous)
            launch(8, [sys.executable, "-c", "import os,sys; print(os.environ['FIXTURE'], file=sys.stderr)"],
                   log, dict(os.environ, FIXTURE="witness"))
            self.assertEqual(log.read_text(), "witness\n")

    def test_inventory_and_boot_poll_have_a_deadline(self):
        with patch.object(subprocess, "check_output", return_value="fixture") as output:
            PACING["simctl"]("list", "devices")
            self.assertGreater(output.call_args.kwargs.get("timeout", 0), 0)

    def test_interruption_unwinds_the_private_copy_and_bundle_cleanup(self):
        stub = """
import runpy, signal, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
main = runpy.run_path(str(Path(sys.argv[1]) / 'test-tvos-display-performance.py'))['main']
def interrupt(args, temp, cleanup):
    private = main.__globals__['stage_list'](args.liste, cleanup)
    cleanup.callback((args.output / 'removed').touch)
    (args.output / 'location').write_text(str(private))
    signal.raise_signal(getattr(signal, signame))
main.__globals__['run'] = interrupt
signame = sys.argv[2]
sys.argv = ['fixture', '--simulator', '--liste', '.', '--output', signame]
main()
"""
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name in ("vod-streams.json", "vod-categories.json"):
                (root / name).write_text("[]")
            for name, status in (("SIGTERM", 143), ("SIGHUP", 129)):
                with self.subTest(signal=name):
                    result = subprocess.run([sys.executable, "-c", stub, SCRIPTS, name], cwd=root,
                                            env=dict(os.environ, TMPDIR=work), capture_output=True)
                    self.assertEqual(result.returncode, status, result.stderr)
                    self.assertFalse(Path((root / name / "location").read_text()).exists())
                    self.assertTrue((root / name / "removed").exists())
                    self.assertFalse(list((root / name).glob("tv-pacing-*")))

    def test_detail_log_is_streamed_once_and_has_five_ordered_pairs(self):
        readings = [f"TV_DETAIL_OPEN {phase} {i}.5 {i+1}" for i, phase in enumerate(PACING["DETAIL_PHASES"][:-1])]
        path = Path("test.log")
        with patch.object(Path, "open", return_value=StringIO("other\n" + "\n".join(readings))) as opened:
            values = PACING["detail_timings"](path)
            opened.assert_called_once()
            self.assertEqual(values["detail-cold"], (0.5, 1))
            self.assertEqual(values["detail-repeat"], (4.5, 5))
        for invalid in ("", "NaN 2", "1 inf", "-1 2", "4 3", "1", "1 2\n" + readings[0]):
            lines = [*readings[1:], "TV_DETAIL_OPEN detail-cold " + invalid] if invalid else readings[1:]
            with self.subTest(invalid=invalid), patch.object(Path, "open", return_value=StringIO("\n".join(lines))):
                with self.assertRaises(ValueError):
                    PACING["detail_timings"](path)

    def test_report_uses_the_measured_binary_architecture(self):
        identifier = "ABCDEF00-0000-0000-0000-000000000001"
        def line(arch):
            return f"UUID: {identifier} ({arch}) /fixture path/FluxIPTVTV\n"
        for arch in ("arm64", "x86_64"):
            self.assertEqual(PACING["binary_identity"](line(arch)), (identifier, arch))
        for ambiguous in ("", line("arm64") + line("x86_64")):
            with self.assertRaises(ValueError):
                PACING["binary_identity"](ambiguous)

    def test_unavailable_measurements_fail_before_setup(self):
        main = PACING["main"]
        device = ["--device", "fixture", "--team", "test"]
        for options in (["--simulator", "--stacks"], [*device, "--stacks", "--detail-openings"],
                        [*device, "--liste", "folder"]):
            with self.subTest(options=options), tempfile.TemporaryDirectory() as temp:
                path = Path(temp) / "output"
                with patch.object(sys, "argv", ["fixture", *options, "--output", str(path)]), \
                        patch.dict(main.__globals__, run=lambda *args: self.fail("unexpected setup")), \
                        redirect_stderr(StringIO()), self.assertRaises(SystemExit) as error:
                    main()
                self.assertEqual(error.exception.code, 2)
                self.assertFalse(path.exists())

    def test_select_latest_available_tv_runtime_numerically(self):
        runtimes = [dict(identifier="test.tvOS-" + v.replace(".", "-"), version=v, isAvailable=True)
                    for v in ("26.9", "26.10")]
        pick = PACING["pick_runtime"]
        with patch.dict(pick.__globals__, simctl=lambda *args: json.dumps(dict(runtimes=runtimes))):
            self.assertEqual(pick(SimpleNamespace(runtime=None)), runtimes[1])
            self.assertEqual(pick(SimpleNamespace(runtime=runtimes[0]["identifier"])), runtimes[0])

    def test_ignore_unavailable_and_non_tv_devices_sharing_a_name(self):
        def inventory(*args):
            if args == ("list", "devices", "-j"):
                return json.dumps({"devices": {
                    "other": [dict(udid="wrong", name="fixture", state="Booted")],
                    "test.tvOS-26": [dict(udid="old", name="fixture", state="Booted", isAvailable=False),
                                     dict(udid="tv", name="fixture", state="Booted", isAvailable=True)]}})
            self.assertEqual(args, ("list", "runtimes", "-j"))
            return '{"runtimes":[]}'
        target = PACING["simulator_target"]
        with patch.dict(target.__globals__, simctl=inventory):
            self.assertEqual(target(SimpleNamespace(sim_device="fixture")), ("tv", "test.tvOS-26"))

    def test_force_machine_reaches_both_device_readers(self):
        root = SCRIPTS.parent
        tests = root / "Tests/Native/TVRemoteNavigationTests.swift"
        core = root / "Sources/FluxIPTVCore/DeviceQuality.swift"
        graphics = root / "FluxIPTVMac/Graphics.swift"
        glass = root / "FluxIPTVMac/GlassStyle.swift"
        for legacy in (False, True):
            with self.subTest(legacy=legacy):
                originals = {p: p.read_text() for p in (tests, core, glass, graphics)}
                if legacy:
                    originals[graphics] = "    static let machine: String = {\n        return \"old\"\n    }()"
                changed = {}
                with patch.object(Path, "read_text", lambda p: originals[p]), \
                        patch.object(Path, "write_text", lambda p, text: changed.update({p: text})):
                    PACING["force_machine"](root, tests, "AppleTV5,3")
                reader = graphics if legacy else core
                self.assertEqual(set(changed), {reader, glass, tests})
                self.assertIn('("AppleTV5,3" as String?)', changed[tests])
                for path in (reader, glass):
                    self.assertIn('environment["FLUX_FORCE_MACHINE"]', changed[path])

    def test_missing_registers_do_not_hide_the_rest_of_a_pause(self):
        script = str(SCRIPTS / "name-tvos-display-stacks.py")
        with tempfile.TemporaryDirectory() as temp:
            sample = Path(temp)
            (sample / "pacing-images.json").write_text('[["/test", 100]]')
            (sample / "pacing-grid.json").write_text(
                '{"hitches":[[1,10,5]],"stacks":[[2,0,1],[3,0,1,112],[20,0,1]]}')
            output = StringIO()
            with patch("sys.argv", [script, temp, "--symbols", temp, "--phases", "grid"]), redirect_stdout(output):
                runpy.run_path(script, run_name="__main__")
            self.assertIn("1 without frames", output.getvalue())
            self.assertIn("test+0xc", output.getvalue())

    def test_two_runs_do_not_share_or_erase_each_others_list(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(tempfile, "tempdir", temp):
            source = Path(temp) / "liste fictive"
            source.mkdir()
            films = "vod-streams.json"
            (source / films).write_text("A")
            (source / "vod-categories.json").write_text("[]")
            (source / "series.json").write_text("unused")
            with ExitStack() as first:
                one = PACING["stage_list"](source, first)
                self.assertEqual(set(one.iterdir()), {one / films, one / "vod-categories.json"})
                (source / films).write_text("B")
                with ExitStack() as second:
                    two = PACING["stage_list"](source, second)
                    self.assertNotEqual(one, two)
                    self.assertEqual((two / films).read_text(), "B")
                self.assertFalse(two.exists())
                self.assertEqual((one / films).read_text(), "A")
            self.assertEqual(list(Path(temp).iterdir()), [source])

    def test_existing_device_must_match_requested_runtime_and_unambiguous_name(self):
        def inventory(*args):
            if args == ("list", "devices", "-j"):
                return json.dumps({"devices": {
                    "test.tvOS-17-0": [dict(udid="old", name="fixture", state="Booted")],
                    "test.tvOS-26-1": [dict(udid="new", name="fixture", state="Booted")]}})
            self.assertEqual(args, ("list", "runtimes", "-j"))
            return '{"runtimes":[]}'
        target = PACING["simulator_target"]
        with patch.dict(target.__globals__, simctl=inventory):
            args = SimpleNamespace(sim_device="fixture", runtime="test.tvOS-26-1")
            self.assertEqual(target(args), ("new", args.runtime))
            args.runtime = None
            self.assertEqual(target(args), ("new", "test.tvOS-26-1"))
            args.sim_device = "old"
            self.assertEqual(target(args), ("old", "test.tvOS-17-0"))

    def test_malformed_creation_result_is_never_booted(self):
        calls = []
        def inventory(*args):
            calls.append(args[0])
            return {"devices": '{"devices":{}}',
                    "runtimes": '{"runtimes":[{"identifier":"test.tvOS-26","isAvailable":true}]}',
                    "devicetypes": '{"devicetypes":[{"identifier":"test.Apple-TV","name":"fixture"}]}',
                    "fixture": "booted"}[args[1]]
        target = PACING["simulator_target"]
        with patch.dict(target.__globals__, simctl=inventory, wait_until_booted=lambda _: None):
            with self.assertRaises(SystemExit):
                target(SimpleNamespace(sim_device="fixture", runtime=None))
        self.assertNotIn("boot", calls)

    def test_ambiguous_simulator_name_requires_an_identifier(self):
        target = PACING["simulator_target"]
        devices = {"test.tvOS-26": [dict(udid=value, name="same", state="Booted") for value in ("A", "B")]}
        with patch.dict(target.__globals__, simctl=lambda *args: json.dumps(dict(devices=devices))):
            with self.assertRaisesRegex(SystemExit, "UDID"):
                target(SimpleNamespace(sim_device="same", runtime=None))

    def test_only_one_measurement_per_destination_until_both_bundles_are_removed(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(tempfile, "tempdir", temp):
            lock = PACING["lock_destination"]
            with ExitStack() as first, ExitStack() as second:
                lock("same", first)
                lock("other", second)
                with self.assertRaises(SystemExit):
                    lock("same", second)
            with ExitStack() as third:
                lock("same", third)

    def test_cleanup_attempts_both_bundles_after_an_uninstall_failure(self):
        removed = []
        def remove(bundle):
            removed.append(bundle)
            if bundle == PACING["APP"]:
                raise RuntimeError("uninstall failed")
        with self.assertRaisesRegex(RuntimeError, "uninstall failed"):
            with ExitStack() as teardown:
                PACING["register_cleanup"](lambda b: b not in removed, remove, teardown)
        self.assertCountEqual(removed, [PACING["APP"], PACING["TESTS"] + ".xctrunner"])

    def test_unknown_simulator_inventory_cannot_be_treated_as_an_empty_device(self):
        inventory = PACING["simulator_apps"]
        with patch.dict(inventory.__globals__, simctl=lambda *args: ""), self.assertRaises(ValueError):
            inventory("fixture")
        data = {PACING["APP"]: {"CFBundleIdentifier": PACING["APP"]}}
        with patch.dict(inventory.__globals__, simctl=lambda *args: "fixture"), \
                patch.object(subprocess, "check_output", return_value=plistlib.dumps(data)):
            self.assertIn(PACING["APP"], inventory("fixture"))

    def test_device_inventory_must_confirm_absence_before_installation(self):
        bundle = PACING["APP"]
        for apps, expected in (([], False), ([{"bundleIdentifier": bundle}], True), (None, None),
                               ({}, None), (False, None), ("", None), ([{}], None),
                               ([{"bundleIdentifier": "other"}], None)):
            reply = {"result": {"matchingBundleIdentifier": bundle, "apps": apps}}
            with self.subTest(apps=apps), patch.object(subprocess, "check_output", return_value=json.dumps(reply)):
                if expected is None:
                    with self.assertRaises(ValueError):
                        PACING["installed"]("device", bundle)
                else:
                    self.assertIs(PACING["installed"]("device", bundle), expected)

    def test_only_requested_model_list_and_stacks_reach_the_runner(self):
        names = ("FLUX_FORCE_MACHINE", "FLUX_PERF_LISTE", "FLUX_UI_PERFORMANCE_STACKS")
        stale = {prefix + name: "stale" for prefix in ("", "TEST_RUNNER_") for name in names}
        args = SimpleNamespace(force_machine=None, stacks=False)
        with patch.dict(os.environ, stale, clear=True):
            self.assertFalse(set(stale) & PACING["runner_environment"](args, None).keys())
            args.force_machine = "AppleTV5,3"
            env = PACING["runner_environment"](args, Path("/sample"))
            self.assertEqual(env["TEST_RUNNER_FLUX_PERF_LISTE"], "/sample")
            self.assertEqual(env["FLUX_FORCE_MACHINE"], "AppleTV5,3")

    def test_each_phase_must_confirm_the_reported_configuration(self):
        valid = dict(phase="video", intervals=18, playerSeconds=4, machine="AppleTV5,3",
                     p8Switches={"FLUX_P8_A": "1"}, stacks=[])
        validate = PACING["validate_phase"]
        validate(valid, "video", "AppleTV5,3", valid["p8Switches"], True)
        for changes in (dict(machine="other"), dict(p8Switches={}), dict(stacks=None),
                        dict(intervals=True), dict(playerSeconds=float("nan")), dict(phase="grid")):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                validate({**valid, **changes}, "video", "AppleTV5,3", valid["p8Switches"], True)
