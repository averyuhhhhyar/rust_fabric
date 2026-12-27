import os
import unittest
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from caller_replay import check_rejection, launch
from candidate_checks import (
    BRIDGE,
    EXPORTS,
    MARKERS,
    OWNERS,
    check_native_failure,
    compiler_annotations,
    validate,
)
from run import digest


class CandidateTests(unittest.TestCase):
    def test_missing_owner_or_trace_is_an_incomplete_check(self):
        self.assertEqual(len(OWNERS), 7)
        self.assertEqual(len(EXPORTS), 4)
        for name, owner in OWNERS.items():
            required = {owner}
            if name in EXPORTS:
                required.add(BRIDGE)
                required.update(
                    "dev.rustfabric.worldedit." + tag for tag in EXPORTS[name]
                )
            lines = "\n".join(MARKERS.get(name, []))
            self.assertEqual(validate(name, required, lines), MARKERS.get(name, []))
            for missing in required:
                with self.assertRaises(ValueError):
                    validate(name, required - {missing}, lines)
            with self.assertRaises(ValueError):
                validate(name, required, lines + "\nWARNING in native method: JNI")
            if lines:
                with self.assertRaises(ValueError):
                    validate(name, required, "\n".join(lines.splitlines()[:-1]))

    def test_compiler_annotations_reject_substitution_and_ambiguity(self):
        with TemporaryDirectory() as root:
            base = Path(root)
            runtime = base / "worldedit-core/test/runtime.txt"
            runtime.parent.mkdir(parents=True)
            jar = base / "error_prone_annotations-2.52.0.jar"
            jar.write_bytes(b"foreign")
            pin = "24822b246a2da324006fc5a1c940b1d2cf9cd716e530155c39fea695d5ab01c4"
            inputs = {"dependencies": [[jar.name, pin]]}
            runtime.write_text(str(jar))
            with self.assertRaisesRegex(ValueError, "pinned compiler"):
                compiler_annotations(base, inputs)
            with patch("candidate_checks.digest", return_value=pin):
                self.assertEqual(compiler_annotations(base, inputs), jar)
                for entries in ([], [jar, jar], [jar.name]):
                    runtime.write_text(os.pathsep.join(map(str, entries)))
                    with self.assertRaisesRegex(ValueError, "pinned compiler"):
                        compiler_annotations(base, inputs)

    def test_only_the_expected_rejection_counts(self):
        main = "dev.rustfabric.worldedit.replay.ActorChecks"
        marker = Path("blocked/worldedit")
        export = "dev.rustfabric.worldedit.DirectionValues"
        trace = "\n".join(
            [
                'Exception in thread "main" java.lang.LinkageError: Cannot load worldedit for host',
                f"  at {BRIDGE}.load(Bridge.java:2)",
                f"  at {export}.facing(DirectionValues.java:3)",
                f"  at {main}.main(ActorChecks.java:4)",
                f"Caused by: java.nio.file.FileAlreadyExistsException: {marker}",
                f"  at {BRIDGE}$Library.extract(Bridge.java:1)",
            ]
        )
        check_rejection(main, export, 1, trace, marker)
        for missing in (export, main, "LinkageError", str(marker)):
            with self.assertRaises(ValueError):
                check_rejection(
                    main, export, 1, trace.replace(missing, "unrelated"), marker
                )
        with self.assertRaises(ValueError):
            check_rejection(main, export, 0, trace, marker)

    def test_failed_event_registration_requires_both_errors(self):
        main = "dev.rustfabric.worldedit.replay.SessionChecks"
        export = "dev.rustfabric.worldedit.PlatformSelection"
        marker = Path("blocked/worldedit")
        trace = "\n".join(
            [
                "java.lang.reflect.InvocationTargetException",
                "  at com.sk89q.worldedit.util.eventbus.EventBus.post(Unknown Source)",
                f"  at {main}.main(Unknown Source)",
                "Caused by: java.lang.LinkageError: Cannot load worldedit for host",
                f"  at {BRIDGE}.load(Unknown Source)",
                f"  at {export}.select(Unknown Source)",
                "  at com.sk89q.worldedit.extension.platform.PlatformManager.handlePlatformsRegistered(Unknown Source)",
                f"Caused by: java.nio.file.FileAlreadyExistsException: {marker}",
                f"  at {BRIDGE}$Library.extract(Unknown Source)",
                'Exception in thread "main" com.sk89q.worldedit.extension.platform.NoCapablePlatformException: No platform was found supporting CONFIGURATION',
                "  at com.sk89q.worldedit.session.SessionManager.get(Unknown Source)",
            ]
        )
        check_native_failure(main, export, 1, trace, marker)
        for missing in (
            "select",
            "EventBus.post",
            "LinkageError",
            "NoCapablePlatformException",
        ):
            with self.assertRaises(ValueError):
                check_native_failure(
                    main, export, 1, trace.replace(missing, "wrong"), marker
                )

    def test_candidate_launch_fresh_cache_and_jar_guard(self):
        with (
            TemporaryDirectory() as directory,
            patch("caller_replay.subprocess.run") as command,
        ):
            root = Path(directory)
            jar = root / "candidate.jar"
            with zipfile.ZipFile(jar, "w") as z:
                z.writestr("input", b"input")
            artifact = (jar, digest(jar, "sha512"), set())
            output = root / "probe"
            classes = root / "compiled"
            cache = root / "blocked"
            launch(
                root,
                output,
                classes,
                [],
                artifact,
                "NativeNbtChecks",
                cache,
                blocked=True,
            )
            self.assertTrue((cache / "worldedit").is_file())
            invocation = command.call_args.args[0]
            self.assertIn("-ea", invocation)
            self.assertIn("-Xcheck:jni", invocation)
            self.assertEqual(invocation[-1], "NativeNbtChecks")
            with zipfile.ZipFile(jar, "w") as z:
                z.writestr("input", b"changed")
            with self.assertRaisesRegex(ValueError, "Artifact changed"):
                launch(
                    root,
                    root / "retry",
                    classes,
                    [],
                    artifact,
                    "NativeNbtChecks",
                    root / "normal",
                )
