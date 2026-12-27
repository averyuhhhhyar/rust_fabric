import hashlib
import os
import sys
import unittest
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import jitwatch
import run


class ReleaseTests(unittest.TestCase):
    def test_diagnostic_cache_is_shared_outside_the_build_directory(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            with patch.dict(os.environ, {"XDG_CACHE_HOME": folder}, clear=True):
                self.assertEqual(jitwatch.default_cache(), root / "rust-fabric/diagnostics/jitwatch")
                os.environ["RUST_FABRIC_HOME"] = str(root / "custom")
                self.assertEqual(jitwatch.default_cache(), root / "custom/diagnostics/jitwatch")

    def test_fixed_release_urls_only(self):
        for host in jitwatch.ASSETS:
            url, size, digest = jitwatch.asset(host)
            self.assertTrue(url.startswith("https://github.com/chriswhocodes/jitwatch/releases/download/"))
            self.assertNotIn("..", url)
            self.assertTrue(url.endswith(".jar"))
            self.assertGreater(size, 0)
            self.assertEqual(64, len(digest))
        for invalid in ("macos-x86_64", "../", "linux-x86_64/../../bad"):
            with self.assertRaises(ValueError):
                jitwatch.asset(invalid)

    def test_truncated_long_and_modified_downloads(self):
        expected = hashlib.sha256(b"valid").hexdigest()
        for contents in (b"vali", b"valid?", b"other"):
            with self.assertRaises(ValueError):
                jitwatch.download(BytesIO(contents), BytesIO(), 5, expected)
        sink = BytesIO()
        jitwatch.download(BytesIO(b"valid"), sink, 5, expected)
        self.assertEqual(b"valid", sink.getvalue())

    def test_parser_report_distinguishes_incomplete_captures(self):
        with TemporaryDirectory() as folder:
            log, tsv = Path(folder) / "run.log", Path(folder) / "run.tsv"
            tsv.write_text("method\nfixture\n")
            log.write_text("incomplete\n")
            with self.assertRaisesRegex(ValueError, "completion record"):
                jitwatch.parse_status(log, tsv)
            log.write_text("<fragment>\n1 completed compilations under foo., 3 parser warnings\n")
            status = jitwatch.parse_status(log, tsv)
            self.assertTrue(status["fragment"])
            self.assertEqual(status["warnings"], 3)
            tsv.write_text("method\n")
            with self.assertRaisesRegex(ValueError, "compilation count"):
                jitwatch.parse_status(log, tsv)

    def test_offline_cache(self):
        digest = hashlib.sha256(b"valid").hexdigest()
        with TemporaryDirectory() as d, patch.object(jitwatch, "asset", return_value=("url", 5, digest)):
            root = Path(d)
            jar = root / f"{digest}.jar"
            for data in (None, b"wrong", b"valid?"):
                if data:
                    jar.write_bytes(data)
                with self.assertRaises(ValueError):
                    jitwatch.acquire(root, "test", True)
            jar.write_bytes(b"valid")
            self.assertEqual(jar, jitwatch.acquire(root, "test", True))

    @staticmethod
    def bundle(data):
        source = BytesIO(data)
        source.geturl = lambda: "https://github.com/test"
        return source

    def test_failed_fetch_releases_lock_and_offline_never_downloads(self):
        digest = hashlib.sha256(b"valid").hexdigest()
        with TemporaryDirectory() as d, patch.object(jitwatch, "asset", return_value=("url", 5, digest)), \
                patch.object(jitwatch, "urlopen", side_effect=[self.bundle(b"other"), self.bundle(b"valid")]) as get:
            root = Path(d)
            jar = root / f"{digest}.jar"
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                jitwatch.acquire(root, "test", False)
            self.assertFalse(jar.exists())
            self.assertFalse(list(root.glob("get-*")))
            with self.assertRaisesRegex(ValueError, "offline|missing"):
                jitwatch.acquire(root, "test", True)
            self.assertEqual(1, get.call_count)
            self.assertEqual(jar, jitwatch.acquire(root, "test", False))
            self.assertEqual(jar, jitwatch.acquire(root, "test", True))
            self.assertEqual(b"valid", jar.read_bytes())
            self.assertEqual(2, get.call_count)

    @unittest.skipUnless(sys.platform == "linux", "Linux advisory locks")
    def test_concurrent_misses_share_the_download(self):
        import fcntl
        from concurrent.futures import ThreadPoolExecutor
        from threading import Event

        started, waiting = Event(), Event()
        original = fcntl.flock

        def observe(file, operation):
            if operation == fcntl.LOCK_EX and started.is_set():
                # Prove the second opener saw contention before allowing publication.
                with self.assertRaises(BlockingIOError):
                    original(file, operation | fcntl.LOCK_NB)
                waiting.set()
            original(file, operation)

        def fetch(url, timeout):
            if started.is_set():
                waiting.set()
                raise AssertionError("duplicate download")
            started.set()
            self.assertTrue(waiting.wait(5))
            return self.bundle(b"valid")

        digest = hashlib.sha256(b"valid").hexdigest()
        with TemporaryDirectory() as d, patch.object(jitwatch, "asset", return_value=("url", 5, digest)), \
                patch.object(jitwatch, "urlopen", side_effect=fetch) as get, \
                patch.object(fcntl, "flock", side_effect=observe), ThreadPoolExecutor(max_workers=2) as pool:
            root = Path(d)
            first = pool.submit(jitwatch.acquire, root, "test", False)
            self.assertTrue(started.wait(5))
            second = pool.submit(jitwatch.acquire, root, "test", False)
            self.assertEqual(first.result(5), second.result(5))
            self.assertEqual(b"valid", second.result().read_bytes())
            get.assert_called_once()

    def test_classpath_matches_the_original_capture(self):
        with TemporaryDirectory() as d:
            root = Path(d).resolve()
            classes = root / "classes"
            classes.mkdir()
            fixture = root / "fixture.jar"
            fixture.write_bytes(b"version1")
            cp = [str(classes), str(fixture)]
            receipt = {
                "mode": "jit",
                "classes_sha256": run.input_digest(classes),
                "sources_and_jars": {str(fixture): run.sha256(fixture)},
                "forks": [{"command": ["java", "-cp", os.pathsep.join(cp), "Type"]}],
            }
            self.assertEqual(cp, jitwatch.classpath(root, receipt))
            fixture.write_bytes(b"version2")
            with self.assertRaises(ValueError):
                jitwatch.classpath(root, receipt)
            fixture.write_bytes(b"version1")
            (classes / "A.class").write_bytes(b"v2")
            with self.assertRaises(ValueError):
                jitwatch.classpath(root, receipt)


if __name__ == "__main__":
    unittest.main()
