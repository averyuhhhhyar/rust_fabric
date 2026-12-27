import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

import profiler


class Profiling(unittest.TestCase):
    def test_architecture_selection(self):
        self.assertEqual(profiler.agent_resource("Linux", "AMD64"), "linux-x64/libasyncProfiler.so")
        self.assertEqual(profiler.agent_resource("Linux", "aarch64"), "linux-arm64/libasyncProfiler.so")
        self.assertEqual(profiler.agent_resource("Darwin", "arm64"),
                         profiler.agent_resource("Darwin", "x86_64"))
        for os, arch in [("Windows", "AMD64"), ("Linux", "x86")]:
            with self.assertRaisesRegex(ValueError, "--profile jfr"):
                profiler.agent_resource(os, arch)

    @patch("platform.machine", return_value="x86_64")
    @patch("platform.system", return_value="Linux")
    def test_uses_exact_locked_image_and_releases_on_failure(self, *unused):
        with TemporaryDirectory() as temp:
            out = Path(temp)
            jar = out / "test.jar"
            lock = out / "lock.json"
            with zipfile.ZipFile(jar, "w") as z:
                z.writestr("macos/libasyncProfiler.so", b"different")
                z.writestr("linux-x64/libasyncProfiler.so", b"expected")
            pin = hashlib.sha256(jar.read_bytes()).hexdigest()
            lock.write_text(json.dumps({
                "groups": {"async-profiler": ["g:a:1"]},
                "artifacts": [{"coordinate": "g:a:1", "sha256": pin}]}))
            meta = {}
            with self.assertRaisesRegex(ValueError, "stop"):
                with profiler.native_agent(out, lock, jar, meta) as agent:
                    self.assertEqual(agent.read_bytes(), b"expected")
                    self.assertEqual(meta["agent"]["jar_sha256"], pin)
                    raise ValueError("stop")
            self.assertFalse(agent.exists())
            self.assertFalse(agent.parent.exists())
            jar.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "digest"):
                with profiler.native_agent(out, lock, jar, {}):
                    self.fail("corrupted archive accepted")

    def test_empty_or_wrong_event_recordings_fail(self):
        with TemporaryDirectory() as temp:
            prefix = Path(temp) / "fork-0"
            valid = lambda _: " jdk.ExecutionSample       253      2024\n"
            profiler.validate_jfr("async-cpu", prefix, "jfr", valid)
            with self.assertRaisesRegex(ValueError, "No async-alloc"):
                profiler.validate_jfr("async-alloc", prefix, "jfr", valid)
            with self.assertRaisesRegex(ValueError, "No async-cpu"):
                profiler.validate_jfr("async-cpu", prefix, "jfr", lambda _: "jdk.ExecutionSample 0 0")


if __name__ == "__main__":
    unittest.main()
