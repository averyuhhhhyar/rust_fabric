import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

import release


@patch.object(release, "host", return_value="linux-x86_64")
class Receipts(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.jar = Path(folder.name) / "test.jar"
        with zipfile.ZipFile(self.jar, "w") as z:
            z.writestr("natives/linux-x86_64/libtest.so", b"bytes")
        self.meta = {
            "jar_sha256": release.sha256(self.jar),
            "compilation": {"profile": "release", "native_cpu": False},
            "build": {"profile": None, "args": [], "debuginfo": False},
            "selection": {"api": "26.4.1"}, "platforms": ["linux-x86_64"],
        }

    def check(self, **updates):
        self.jar.with_suffix(".bindings.json").write_text(json.dumps(self.meta | updates))
        return release.check(self.jar)

    def test_matched_pair(self, unused):
        first = self.check()
        self.assertEqual(first["filters"], {})
        other = self.check()
        release.require_same_native(first, other)
        for key in ("natives", "selection", "compilation"):
            self.assertIn(key, first)
            with self.assertRaisesRegex(ValueError, key):
                release.require_same_native(first, other | {key: {}})

    def test_filter_mismatch(self, unused):
        first = self.check(filters={"38": ["enter"]})
        self.assertEqual(first["filters"], {"38": ["enter"]})
        with self.assertRaisesRegex(ValueError, "filters"):
            release.require_same_native(first, self.check())

    def test_rejects_incomplete_or_development_builds(self, unused):
        for value in [None, {}, {"profile": "release"}, {"profile": "dev", "native_cpu": False},
                      {"profile": "release", "native_cpu": True}]:
            with self.assertRaisesRegex(ValueError, "portable release"):
                self.check(compilation=value)
        for updates in [{"args": ["-Copt-level=0"]}, {"debuginfo": True}, {"profile": "dev"}]:
            with self.assertRaisesRegex(ValueError, "overrides"):
                self.check(build=self.meta["build"] | updates)

    def test_host_optimization_requires_explicit_consent(self, unused):
        self.check()
        with self.assertRaisesRegex(ValueError, "host CPU release"):
            release.check(self.jar, native_cpu=True)
        self.meta["compilation"]["native_cpu"] = True
        with self.assertRaisesRegex(ValueError, "portable release"):
            self.check()
        receipt = release.check(self.jar, native_cpu=True)
        self.assertTrue(receipt["compilation"]["native_cpu"])

    def test_rejects_stale_or_cross_target_receipts(self, host):
        with self.assertRaisesRegex(ValueError, "receipt"):
            self.check(jar_sha256="wrong")
        with self.assertRaisesRegex(ValueError, "platforms"):
            self.check(platforms=["linux-x86_64", "macos-aarch64"])
        host.return_value = "macos-aarch64"
        with self.assertRaisesRegex(ValueError, "platforms"):
            self.check()


if __name__ == "__main__":
    unittest.main()
