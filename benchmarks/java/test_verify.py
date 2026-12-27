import json
import os
import subprocess
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import run


class Verify(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.jar = self.root / "dependency.jar"
        self.jar.write_bytes(b"test")
        self.jdk = self.root / "jdk"
        self.child = self.enterContext(patch.object(run.subprocess, "run"))
        self.doctor = self.enterContext(patch.object(run, "output", side_effect=self.resolve))
        for target in (run.timed, run.report.write, run.diagnostics):
            self.enterContext(patch.object(sys.modules[target.__module__], target.__name__,
                                           side_effect=AssertionError("Timing path entered")))

    def resolve(self, cmd):
        self.assertEqual(cmd[:3], ["cargo", "fabric", "doctor"])
        self.assertEqual(cmd[-1], "--offline")
        if "--print" in cmd:
            self.assertIn("java-home", cmd)
            return str(self.jdk)
        self.assertIn(str(run.LOCK), cmd)
        return str(self.jar)

    def verify(self, suite, marker, *extra, mutate=False, missing=False):
        out = self.root / suite

        def respond(cmd, *, stdout, check, env, **kwargs):
            self.assertTrue(check)
            self.assertNotIn("JAVA_TOOL_OPTIONS", env)
            self.assertNotIn("CLASSPATH", env)
            self.assertIn(str(self.jar), cmd[cmd.index("-cp") + 1].split(os.pathsep))
            if cmd[0] == str(self.jdk / "bin/javac"):
                self.assertIn("-proc:none", cmd)
                if not missing:
                    directory = out / "classes/rustfabric/bench"
                    directory.mkdir(parents=True)
                    (directory / (Path(cmd[-1]).stem + ".class")).write_bytes(b"bytes")
            else:
                self.assertEqual(cmd[0], str(self.jdk / "bin/java"))
                self.assertIn("-Dbench.seconds=0", cmd)
                self.assertEqual(cmd[-1], "verify")
                if mutate:
                    (out / "classes/rustfabric/bench/Buffers.class").write_bytes(b"changed")
                print(marker, file=stdout)

        self.child.side_effect = respond
        argv = ["run.py", "verify", suite, "--out", str(out), "--offline", *extra]
        with (
            patch.object(sys, "argv", argv),
            redirect_stdout(StringIO()),
            redirect_stderr(StringIO()),
            patch.dict(os.environ, {"JAVA_TOOL_OPTIONS": "accidental", "CLASSPATH": "implicit"}),
        ):
            run.main()
        return json.loads((out / "verified.json").read_text())

    def test_fixed_suites(self):
        for suite, name, group, count in [
                ("buffers", "Buffers", "memory", 96), ("queues", "Queues", "queues", 41),
                ("adapters", "AdapterGeneration", "bytecode", 12)]:
            with self.subTest(suite=suite):
                result = self.verify(suite, f"RF_CHECK {name} {count}")
                self.assertEqual(result["checks"], count)
                self.assertEqual(result["verify"][-2], "rustfabric.bench." + name)
                self.assertIn(group, self.doctor.call_args.args[0])
                self.assertFalse((self.root / suite / "summary.json").exists())

    def command_inputs(self):
        import release

        library = self.root / "local.bin"
        library.write_bytes(b"test")
        library.with_suffix(".txt").write_text(
            f"rf5 revision lock interop-fixture 1 {release.host()} api {run.sha256(library)}")
        return library

    def test_command_catalog(self):
        source = ('pub(super) const COMMANDS: &[Spec] = &[\n'
                  '    command!(["z", "y"], "", "", target),\n'
                  '    group!(\n        ["a"], "", "", group\n    ),\n];')
        self.assertEqual(run.command_roots(source), ["a", "y", "z"])
        for bad in (source.replace("group!", "dynamic!"), source[:-2], source + source):
            with self.assertRaises(ValueError):
                run.command_roots(bad)

    def test_command_image_and_publication(self):
        library = self.command_inputs()
        source = run.ROOT / "examples/worldedit/src/command/catalog.rs"
        count = len(run.command_roots(source.read_text(encoding="utf-8")))
        result = self.verify("commands", f"RF_CHECK Commands {count}", "--library", str(library))
        self.assertIn("-Xcheck:jni", result["verify"])
        for path in [source, library, library.with_suffix(".txt"), self.root / "commands/literals.txt"]:
            self.assertEqual(result["inputs"][str(path)], run.sha256(path))

    def test_command_image_mismatch(self):
        library = self.command_inputs()
        library.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.verify("commands", "", "--library", str(library))
        self.doctor.assert_not_called()
        self.child.assert_not_called()

    def test_command_duplicate(self):
        source = self.root / "catalog.txt"
        source.write_text("/one\n/one\n")
        with self.assertRaises(ValueError):
            self.verify("commands", "", "--library", str(self.command_inputs()), "--catalog", str(source))
        self.child.assert_not_called()

    def test_command_jni_warning(self):
        source = self.root / "catalog.txt"
        source.write_text("/one\n")
        with self.assertRaises(ValueError):
            self.verify("commands", "WARNING in native method\nRF_CHECK Commands 1",
                        "--library", str(self.command_inputs()), "--catalog", str(source))
        self.assertFalse((self.root / "commands/verified.json").exists())

    def test_invalid_mode_before_resolution(self):
        with self.assertRaises(SystemExit):
            self.verify("buffers", "", "--profile", "gc")
        self.doctor.assert_not_called()
        self.child.assert_not_called()

    def test_no_success_receipt_after_failure(self):
        for suite, output in [("buffers", "RF_CHECK Buffers 96\nLEAK: ByteBuf"),
                              ("queues", "RF_CHECK Queues 40"),
                              ("adapters", "RF_CHECK AdapterGeneration 12\nRF_BENCH {}")]:
            with self.assertRaises(ValueError):
                self.verify(suite, output)
            self.assertFalse((self.root / suite / "verified.json").exists())

    def test_missing_main_cannot_fall_back_to_dependency(self):
        with self.assertRaisesRegex(ValueError, "Missing compiled"):
            self.verify("buffers", "RF_CHECK Buffers 96", missing=True)
        self.assertEqual(self.child.call_count, 1)

    def test_changed_class(self):
        with self.assertRaisesRegex(ValueError, "inputs changed"):
            self.verify("buffers", "RF_CHECK Buffers 96", mutate=True)

    def test_missing_dependency(self):
        self.doctor.side_effect = subprocess.CalledProcessError(1, ["cargo", "fabric", "doctor"])
        with self.assertRaises(subprocess.CalledProcessError):
            self.verify("buffers", "")
        self.child.assert_not_called()
