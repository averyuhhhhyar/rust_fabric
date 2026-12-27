"""Check source build receipts without launching Gradle or a game."""

import json
import tempfile
import unittest
import zipfile
from argparse import Namespace
from pathlib import Path
from unittest.mock import patch

from compare import compatible
from core_diff import verify_source_role
from run import REFERENCE, stage
from upstream import distribution as source


class SourceBuild(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.build = self.root / "build"
        self.build.mkdir()
        self.jar = self.build / source.ARTIFACT
        self.log = self.build / "build.log"
        self.log.write_text(f"> Task {source.TASK}\nBUILD SUCCESSFUL in 10s\n")
        self.archive()
        self.receipt = source.details(self.build)
        (self.build / source.RECEIPT).write_text(json.dumps(self.receipt))

    def archive(self, suffix=source.REVISION[:7], extra=None):
        metadata = {
            "id": "worldedit",
            "version": source.VERSION_PREFIX + suffix,
            "entrypoints": {"main": [source.ENTRY]},
        }
        with zipfile.ZipFile(self.jar, "w") as archive:
            archive.writestr("fabric.mod.json", json.dumps(metadata))
            for name in [
                source.ENTRY.replace(".", "/") + ".class",
                "com/sk89q/worldedit/WorldEdit.class",
                "worldedit-coremc.mixins.json",
                "META-INF/jars/worldeditcui-protocol-fabric-fixture.jar",
            ]:
                archive.writestr(name, b"fixture")
            if extra:
                archive.writestr(extra, b"fixture")

    def test_local_build_does_not_relax_release_checks(self):
        args = Namespace(source_build=self.build, jar=None, stock=None)
        _, sha, version = stage(args, self.root)
        self.assertEqual((sha, version), (self.receipt["jar"], self.receipt["version"]))
        with self.assertRaisesRegex(SystemExit, "Wrong SHA-512"):
            stage(Namespace(stock=self.jar, jar=None), self.root)

    def test_build_and_log_must_still_match(self):
        with self.jar.open("ab") as stream:
            stream.write(b"changed")
        with self.assertRaisesRegex(ValueError, "receipt"):
            source.verify(self.build)
        self.archive()
        self.log.write_text("BUILD SUCCESSFUL\n")
        with self.assertRaisesRegex(ValueError, "task"):
            source.verify(self.build)

    def test_wrong_revision_or_distribution_is_rejected(self):
        for suffix in ["", "113916", "1139169bad", source.REVISION + "0"]:
            self.archive(suffix)
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                source.details(self.build)
        for extra in ["META-INF/jarjar/neoforge.jar", "dev/rustfabric/Test.class"]:
            self.archive(extra=extra)
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                source.details(self.build)

    def test_explicit_comparison_checks_the_recorded_build_and_settings(self):
        env = {"versions": {"minecraft": "26.4.1"}}
        plan = {
            "jar": self.receipt["jar"],
            "version": self.receipt["version"],
            "source_revision": source.REVISION,
            "client_options": "normal",
        }
        original = (plan, env, [])
        release = ({"jar": REFERENCE, "client_options": "normal"}, env, [])
        compatible(original, release, source_build=self.build)
        with self.assertRaises(ValueError):
            compatible(original, release)
        for key in plan:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compatible(
                    ({**plan, key: "different"}, env, []),
                    release,
                    source_build=self.build,
                )
        with self.assertRaises(ValueError):
            compatible(release, original)

    def test_core_reference_requires_the_exact_passing_source_replay(self):
        report = {
            "source_receipt": source.digest(self.build / source.RECEIPT),
            "jar": self.receipt["jar"],
            "version": self.receipt["version"],
            "issues": [],
        }
        verify_source_role(report, self.build)
        with self.assertRaisesRegex(ValueError, "explicit source"):
            verify_source_role(report, None)
        for field in report:
            with (
                self.subTest(field=field),
                self.assertRaisesRegex(ValueError, "passing core replay"),
            ):
                verify_source_role({**report, field: "different"}, self.build)
        del report["source_receipt"]
        with self.assertRaisesRegex(ValueError, "passing core replay"):
            verify_source_role(report, self.build)
        verify_source_role(report, None)

    def test_changed_source_after_build_never_writes_receipt(self):
        destination = self.root / "result"
        with (
            patch.object(
                source, "checkout", side_effect=[self.build, ValueError("dirty")]
            ),
            patch("subprocess.run") as invocation,
            self.assertRaisesRegex(ValueError, "dirty"),
        ):
            source.build(self.build, destination, self.root, offline=True)
        command = invocation.call_args.args[0]
        self.assertIn("--offline", command)
        self.assertIn(source.TASK, command)
        self.assertFalse((destination / source.RECEIPT).exists())
