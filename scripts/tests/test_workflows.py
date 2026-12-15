from pathlib import Path
import re
import unittest


WORKFLOWS = Path(__file__).resolve().parents[2] / ".github/workflows"


class WorkflowTests(unittest.TestCase):
    def test_artifacts_have_distinct_names_on_retries(self):
        for workflow in WORKFLOWS.glob("*.yml"):
            steps = workflow.read_text().split("uses: actions/upload-artifact@")[1:]
            for step in steps:
                name = re.search(r"^\s+name: (.*)$", step, re.M)[1]
                with self.subTest(workflow=workflow.name, artifact=name):
                    self.assertIn("github.run_attempt", name)

    def test_graphics_jobs_check_their_sdk_before_building(self):
        for workflow, sdks in (("ci", "macosx appletvsimulator appletvos"),
                               ("catalog-visual", "macosx"), ("tvos-navigation-check", "appletvsimulator"),
                               ("tvos-store-decoder", "appletvos")):
            with self.subTest(workflow=workflow):
                source = (WORKFLOWS / f"{workflow}.yml").read_text()
                self.assertIn("bash scripts/check-apple-sdk.sh " + sdks, source)

    def test_sdk_check_rejects_old_missing_or_invalid_versions(self):
        import subprocess
        import tempfile
        script = WORKFLOWS.parents[1] / "scripts/check-apple-sdk.sh"
        with tempfile.TemporaryDirectory() as work:
            fake = Path(work) / "xcrun"
            fake.write_text('#!/bin/bash\n[[ $1 == --sdk && $3 == --show-sdk-version ]] || exit 2\n'
                            'if [[ $2 == macosx ]]; then echo 26.3; else echo "$FIXTURE"; fi\n')
            fake.chmod(0o755)
            for version, valid in (("26", True), ("26.1.1", True), ("25.9", False),
                                   ("26.bad", False), ("", False)):
                check = subprocess.run(["/bin/bash", script, "macosx", "appletvsimulator"],
                                       capture_output=True, env={"PATH": work, "FIXTURE": version})
                self.assertEqual(check.returncode == 0, valid, check.stderr)
