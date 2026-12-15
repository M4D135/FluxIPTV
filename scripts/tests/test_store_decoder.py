from pathlib import Path
import plistlib
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
AUDIT = runpy.run_path(str(SCRIPTS / "check-app-store-archive.py"))
UUID = "UUID: ABCDEF00-0000-0000-0000-000000000001 (arm64) /path with spaces/VLCKit"


class DecoderTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.framework = Path(temp.name) / "VLCKit.framework"
        self.framework.mkdir()
        self.manifest = Path(temp.name) / "reference"
        entry = {"NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategoryFileTimestamp",
                 "NSPrivacyAccessedAPITypeReasons": ["fixture"]}
        payload = plistlib.dumps({"NSPrivacyAccessedAPITypes": [entry]})
        self.manifest.write_bytes(payload)
        (self.framework / "PrivacyInfo.xcprivacy").write_bytes(payload)
        self.notices = self.framework / "ThirdPartyNotices.txt"
        self.notices.write_text("fixture")

    def verify(self, imports="_fstat$INODE64", identity=UUID):
        with patch.object(subprocess, "check_output", side_effect=[imports, identity]):
            AUDIT["verify_tvos_decoder"](self.framework, self.manifest)

    def test_require_the_audited_architecture_and_imports(self):
        self.verify()
        for imports, identity in (("_fstat", ""), ("_fstat", UUID.replace("arm64", "x86_64")),
                                  ("", UUID), ("_statfs$INODE64", UUID)):
            with self.subTest(imports=imports, identity=identity), self.assertRaises(ValueError):
                self.verify(imports, identity)

    def test_app_must_contain_the_decoder_notices(self):
        self.notices.unlink()
        with self.assertRaises(ValueError):
            self.verify()
        self.notices.write_text("")
        with self.assertRaises(ValueError):
            self.verify()
